import Foundation

/// Convert Speech's seconds from the first audio buffer to SessionClock seconds.
/// The start of a character inside a multi-character token is an estimate.
public struct WordTiming {
    public let reference, end: Double
    public let text: String
    public let namedSide: String?

    public let estimated: Bool

    private static func clean(_ text: String) -> String {
        text.filter { !$0.isWhitespace && !$0.isPunctuation }
            .replacingOccurrences(of: "這", with: "这").replacingOccurrences(of: "個", with: "个")
            .replacingOccurrences(of: "邊", with: "边").replacingOccurrences(of: "圖", with: "图")
            .replacingOccurrences(of: "裡", with: "里")
    }

    private static func target(_ text: String) -> (index: Int, side: String?)? {
        let left = text.contains("左边") || text.contains("左图")
        let right = text.contains("右边") || text.contains("右图")
        guard !(left && right) else { return nil }
        let side: String? = left ? "左" : (right ? "右" : nil)
        let chars = Array(text)
        let hits = chars.indices.filter {
            $0 + 1 < chars.count && chars[$0] == "这" && "个是里张幅块儿".contains(chars[$0 + 1])
        }
        guard hits.count <= 1, let i = hits.first ?? side.flatMap({ chars.firstIndex(of: Character($0)) }) else {
            return nil
        }
        return (i, side)
    }

    public static func parse(_ segments: [(String, Double, Double)], origin: Double) -> Self? {
        guard origin.isFinite, origin >= 0 else { return nil }
        var text = ""
        var times: [Double?] = []
        var end = origin
        for (token, offset, duration) in segments {
            let letters = clean(token)
            guard !letters.isEmpty else { continue }
            let usable = offset.isFinite && duration.isFinite && duration > 0 && offset >= 0
            for (index, letter) in letters.enumerated() {
                text.append(letter)
                times.append(usable ? origin + offset + duration * Double(index) / Double(letters.count) : nil)
            }
            if usable { end = max(end, origin + offset + duration) }
        }
        guard let target = target(text), let reference = times[target.index], end.isFinite, end > reference else {
            return nil
        }
        return .init(reference: reference, end: end, text: text, namedSide: target.side, estimated: false)
    }

    /// Never backdate an embedded pronoun to the beginning of a long utterance.
    public static func resolve(
        _ parts: [(String, Double, Double)], text: String, origin: Double,
        voice: ClosedRange<Double>?
    ) -> Self? {
        if text.unicodeScalars.contains(where: { $0.isASCII && CharacterSet.letters.contains($0) })
            && !text.unicodeScalars.contains(where: { (0x4E00...0x9FFF).contains($0.value) })
        {
            return english(parts, text: text, origin: origin, voice: voice)
        }
        let phrase = clean(text)
        guard let ref = target(phrase) else { return nil }
        if let precise = parse(parts, origin: origin), precise.text == phrase {
            if let voice, let last = parts.last, last.2 <= 0, voice.upperBound > precise.end {
                return .init(
                    reference: precise.reference, end: voice.upperBound, text: phrase,
                    namedSide: ref.side, estimated: false)
            }
            return precise
        }
        guard ref.index == 0, let voice, voice.lowerBound >= origin,
            voice.upperBound.isFinite, voice.upperBound > voice.lowerBound
        else { return nil }
        return .init(
            reference: voice.lowerBound, end: voice.upperBound, text: phrase, namedSide: ref.side, estimated: true)
    }
}

/// One short, opt-in question. No history is shared between turns.
/// Store original images separately from the movable annotation.
public struct WordReview {
    public struct Frame {
        public let number: Int
        public let bytes: Data
        public let time: Double
        public let point: CGPoint?
        public let gazeTime: Double?
    }
    public struct Pair {
        public let word: Frame
        public let end: Frame?
        public let timing: WordTiming
    }
    public enum Missing: Error { case wordImage, endImage }
    private var frames: [(number: Int, time: Double, data: Data)] = []
    private var eyes = GazeHistory()
    private var serial = 0
    public init() {}

    public mutating func record(_ bytes: Data, at t: Double) {
        guard !bytes.isEmpty, t.isFinite, t >= 0, t > (frames.last?.time ?? -.infinity) else { return }
        serial += 1
        frames.append((serial, t, bytes))
        while frames.count > 120 || t - frames[0].time > 12 { frames.removeFirst() }
    }

    public mutating func observe(_ point: CGPoint?, at t: Double, received: Double) {
        eyes.observe(point, at: t, received: received)
    }

    public func focus(at time: Double) -> (point: CGPoint?, time: Double?) {
        eyes.focus(at: time)
    }

    private func frame(at time: Double) -> Frame? {
        let gaze = focus(at: time)
        guard let f = GazeHistory.frame(
            in: frames, captured: \.time, at: gaze.time ?? time, reference: time, maximumAge: 0.20
        ) else { return nil }
        return Frame(number: f.number, bytes: f.data, time: f.time, point: gaze.point, gazeTime: gaze.time)
    }

    public func match(_ timing: WordTiming, requireEnd: Bool = true) throws -> Pair {
        guard let word = frame(at: timing.reference) else { throw Missing.wordImage }
        let end = frame(at: timing.end)
        if requireEnd && end == nil { throw Missing.endImage }
        return Pair(word: word, end: end, timing: timing)
    }
}

/// Detect a broken microphone timebase instead of joining a shifted transcript.
/// Quiet only ends the recording. Word and sentence times come from Speech.
public struct AudioSpan {
    public enum Step { case record, finish, gap }
    public private(set) var origin: Double?
    private var next: Double?
    private var spoken = 0.0
    private var lastSound = 0.0
    private var firstSound: Double?
    public var voice: ClosedRange<Double>? {
        guard let firstSound, spoken >= 0.18, firstSound < lastSound else { return nil }
        return firstSound...lastSound
    }
    public init() {}
    public mutating func push(at t: Double, duration: Double, level: Double) -> Step {
        guard t.isFinite, t >= 0, duration.isFinite, duration > 0,
            abs(t - (next ?? t)) < 0.025
        else { return .gap }
        if origin == nil { origin = t }
        next = (next ?? t) + duration
        if level > 0.009 {
            if spoken < 0.18 && t - lastSound > 0.18 {
                firstSound = nil
                spoken = 0
            }
            if firstSound == nil { firstSound = t }
            spoken += duration
            lastSound = t + duration
        }
        return spoken >= 0.20 && t - lastSound >= 0.92 ? .finish : .record
    }
}

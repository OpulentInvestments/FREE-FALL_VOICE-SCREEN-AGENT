import Foundation

extension WordTiming {
    /// Match whole words independently of case, contractions and punctuation.
    /// Speech timestamps are relative to the first audio buffer, not callback time.
    static func english(
        _ segments: [(String, Double, Double)], text: String, origin: Double,
        voice: ClosedRange<Double>?
    ) -> Self? {
        guard origin.isFinite, origin >= 0 else { return nil }
        func tokens(_ s: String) -> [String] {
            s.lowercased().replacingOccurrences(of: "’", with: "").replacingOccurrences(of: "'", with: "")
                .split(whereSeparator: { !$0.isLetter && !$0.isNumber }).map(String.init)
        }
        let words = tokens(text)
        let sides = Set(words.filter { $0 == "right" || $0 == "left" })
        let refs = words.filter { ["this", "that", "here", "there"].contains($0) }
        guard sides.count <= 1, refs.count <= 1, let reference = refs.first ?? sides.first,
            let index = words.firstIndex(of: reference)
        else { return nil }
        var positions = [(time: Double, approximate: Bool)]()
        var end = origin
        for (phrase, offset, length) in segments {
            guard offset.isFinite, length.isFinite, offset >= 0, length > 0 else { continue }
            let parts = tokens(phrase)
            if parts.isEmpty { continue }
            for i in parts.indices where parts[i] == reference {
                positions.append((origin + offset + length * Double(i) / Double(parts.count), parts.count != 1))
            }
            end = max(end, origin + offset + length)
        }
        guard positions.count <= 1 else { return nil }
        if let stamp = positions.first, end.isFinite, stamp.time < end {
            if let voice, let last = segments.last, last.2 <= 0 { end = max(end, voice.upperBound) }
            return .init(
                reference: stamp.time, end: end, text: text, namedSide: sides.first, estimated: stamp.approximate)
        }
        // Only approximate short phrases. Do not guess inside longer speech.
        guard let voice, words.count <= 5, voice.lowerBound >= origin, voice.upperBound.isFinite,
            voice.upperBound > voice.lowerBound
        else { return nil }
        let estimated = voice.lowerBound + (voice.upperBound - voice.lowerBound) * Double(index) / Double(words.count)
        return .init(reference: estimated, end: voice.upperBound, text: text, namedSide: sides.first, estimated: true)
    }
}

import Foundation
import Testing

@testable import FreefallGaze
@testable import FreefallGazeCore

struct WordReviewTests {
    private let left = CGPoint(x: 0.22, y: 0.48)
    private let right = CGPoint(x: 0.8, y: 0.49)

    @Test func historicalImageSurvivesLateRecognitionAndNewLook() throws {
        var turn = WordReview()
        turn.record(Data([11]), at: 1.0)
        turn.record(Data([12]), at: 1.6)
        turn.record(Data([13]), at: 2.04)
        for t in [0.92, 0.99, 1.05] { turn.observe(left, at: t, received: t + 0.25) }
        for t in [1.88, 1.95, 2.04] { turn.observe(right, at: t, received: t + 0.12) }
        turn.observe(nil, at: 2.2, received: 2.3)
        let timing = try #require(
            WordTiming.parse([("我说", 0.0, 0.3), ("这", 0.6, 0.1), ("个", 0.7, 0.1), ("是什么意思", 0.8, 0.8)], origin: 0.5))
        let pair = try turn.match(timing)
        #expect(pair.word.bytes == Data([11]))
        #expect(pair.end?.bytes == Data([13]))
        #expect(pair.word.point == left)
        #expect(pair.end?.point == right)
        #expect(abs(pair.word.time - timing.reference + 0.10) < 0.001)
        #expect(pair.word.number == 1 && pair.end?.number == 3)
    }
}

extension WordReviewTests {
    @Test func aPageChangeAfterTheObservationDoesNotMoveTheMark() throws {
        var turn = WordReview()
        turn.record(Data([11]), at: 0.90)
        turn.record(Data([12]), at: 0.99)
        for s in [0.82, 0.89, 0.96] { turn.observe(left, at: s, received: s + 0.2) }
        let word = try #require(WordTiming.parse([("这个", 1, 1)], origin: 0))
        let matched = try turn.match(word, requireEnd: false)
        #expect(matched.word.bytes == Data([11]))
        #expect(matched.word.point == left)
    }

    @Test func rejectAmbiguousOrUntimedSpeech() throws {
        #expect(WordTiming.parse([("这个", 0, 0)], origin: 5) == nil)
        #expect(WordTiming.parse([("那个", 1, 1)], origin: 5) == nil)
        #expect(WordTiming.parse([("这个和这个", 0.2, 1)], origin: 0) == nil)
        #expect(WordTiming.parse([("左边右边", 0.2, 1)], origin: 0) == nil)
        let named = try #require(WordTiming.parse([("请看右边", 0.2, 0.8)], origin: 1))
        #expect(named.namedSide == "右")
        #expect(abs(named.reference - 1.6) < 0.001)
    }

    @Test func noFutureOrStaleFrameAndNoInventedGaze() throws {
        var t = WordReview()
        let w = try #require(WordTiming.parse([("这个", 1, 1)], origin: 0))
        t.record(Data([8]), at: 0.7)
        t.record(Data([9]), at: 1.01)
        #expect(throws: WordReview.Missing.wordImage) { try t.match(w) }
        t = WordReview()
        t.record(Data([10]), at: 0.98)
        #expect(throws: WordReview.Missing.endImage) { try t.match(w) }
        t.record(Data([11]), at: 1.91)
        for s in [0.8, 0.86, 0.92] { t.observe(left, at: s, received: s + 0.1) }
        t.observe(nil, at: 0.96, received: 1.0)
        let result = try t.match(w)
        #expect(result.word.point == nil && result.end?.point == nil)
        #expect(result.word.bytes == Data([10]))
        #expect(throws: WordReview.Missing.wordImage) { try WordReview().match(w) }
    }

    @Test func rejectMotionThenAcceptStableMeasurementsAndResetForNextCue() {
        var dot = StableDot(start: 0)
        for i in 0..<16 {
            let t = 0.07 * Double(i)
            var row = Array(repeating: 0.0, count: 105)
            row[102] = Double(i) * 0.12
            #expect(dot.add(row, captured: t, received: t + 0.1) == nil)
        }
        dot = StableDot(start: 2)
        let data = Array(repeating: 0.1, count: 105)
        for s in [2.1, 2.35, 2.52, 2.56, 2.63, 2.70] {
            #expect(dot.add(data, captured: s, received: s + 0.14) == nil)
        }
        #expect(dot.add(data, captured: 2.77, received: 2.89) == data)
    }

    @Test func saveOnlyTheFitAndUndoTrim() throws {
        let fit = try #require(GazeCalibration(samples: GazeCalibration.targets.map { [$0.x - 0.3, $0.y] }))
        let bytes = try JSONEncoder().encode(fit)
        let dict = try #require(JSONSerialization.jsonObject(with: bytes) as? [String: Any])
        #expect(Set(dict.keys) == ["wx", "wy", "bx", "by"])
        let loaded = try JSONDecoder().decode(GazeCalibration.self, from: bytes)
        #expect(loaded.predict([0.2, 0.3]) == fit.predict([0.2, 0.3]))
        let trim = try #require(GazeTrim(GazeTrim.targets.map { CGPoint(x: $0.x + 0.06, y: $0.y) }))
        let p = trim.apply(CGPoint(x: 0.56, y: 0.50))
        #expect(abs(p.x - 0.50) < 0.001)
        #expect(GazeTrim(Array(repeating: left, count: 5)) == nil)
    }
}

extension WordReviewTests {
    @Test func retryOnlyMissedTargets() {
        var round = DotRound(count: 9)
        for i in 0..<9 {
            #expect(round.current == i)
            round.finish(i == 2 ? nil : [Double(i)])
        }
        #expect(round.current == 2)
        #expect(round.completed == 8)
        round.finish([2.0])
        #expect(round.current == nil)
        #expect(round.samples == (0..<9).map { [Double($0)] })
    }

    @Test func audioAlignmentRequiresContinuousBuffersAndRealSpeech() {
        var span = AudioSpan()
        #expect(span.push(at: 2, duration: 0.1, level: 0.0) == .record)
        #expect(span.push(at: 2.1, duration: 0.1, level: 0.07) == .record)
        #expect(span.origin == 2)
        #expect(span.push(at: 2.7, duration: 0.1, level: 0.01) == .gap)
        span = AudioSpan()
        for i in 0..<16 {
            let state = span.push(at: Double(i) * 0.1, duration: 0.1, level: i < 5 ? 0.05 : 0)
            if i == 15 { #expect(state == .finish) }
        }
    }
}

extension WordReviewTests {
    @Test func nineCuesThenVoiceWithAChangedPage() throws {
        var round = DotRound(count: 9)
        for (i, point) in GazeCalibration.targets.enumerated() {
            let cue = Double(i) * 1.5
            var stable = StableDot(start: cue)
            var sample = Array(repeating: 0.0, count: 105)
            sample[0] = point.x
            sample[1] = point.y
            sample[50] = point.x
            sample[51] = point.y
            for delay in [0.56, 0.63, 0.70, 0.77] {
                if let row = stable.add(sample, captured: cue + delay, received: cue + delay + 0.22) {
                    round.finish(row)
                }
            }
        }
        #expect(round.completed == 9)
        let fit = try #require(GazeCalibration(samples: round.samples))
        var turn = WordReview()
        for (t, p) in [(17.1, left), (18.6, right)] {
            var row = Array(repeating: 0.0, count: 105)
            row[0] = p.x
            row[1] = p.y
            row[50] = p.x
            row[51] = p.y
            for s in [t - 0.14, t - 0.07, t] {
                turn.observe(fit.predict(row), at: s, received: s + 0.25)
            }
            turn.record(Data([UInt8(t)]), at: t)
        }
        let timing = try #require(WordTiming.parse([("我看这个", 0.3, 0.7), ("是什么意思", 1, 1.2)], origin: 16.48))
        #expect(abs(timing.reference - 17.13) < 0.001)
        #expect(abs(timing.end - 18.68) < 0.001)
        let pair = try turn.match(timing)
        let a = try #require(pair.word.point)
        let b = try #require(pair.end?.point)
        #expect(a.x < 0.4)
        #expect(b.x > 0.6)
        #expect(pair.word.bytes == Data([17]))
        #expect(pair.end?.bytes == Data([18]))
    }

    @Test func staleCameraAndBrokenAudioCannotSupplyAnEstimate() throws {
        var t = WordReview()
        for s in [0.8, 0.86, 0.92] { t.observe(left, at: s, received: s + 0.43) }
        t.record(Data([1]), at: 0.94)
        t.record(Data([2]), at: 1.98)
        let timing = try #require(WordTiming.parse([("这个", 1, 1)], origin: 0))
        #expect(try t.match(timing).word.point == nil)
        var audio = AudioSpan()
        #expect(audio.push(at: 0.8, duration: 0.1, level: 0.01) == .record)
        #expect(audio.push(at: 0.85, duration: 0.1, level: 0.01) == .gap)
    }
}

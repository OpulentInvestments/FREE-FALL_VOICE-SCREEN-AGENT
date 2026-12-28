import Foundation
import Testing

@testable import FreefallGaze
@testable import FreefallGazeCore

struct EnglishReferenceTests {
    @Test func englishThisIsTimedAtTheWordAndKeepsTheQuestion() throws {
        let t = try #require(
            WordTiming.resolve(
                [("What's", 0.2, 0.38), ("this", 0.72, 0.31)],
                text: "What’s this?", origin: 2, voice: 2.18...3.06))
        #expect(abs(t.reference - 2.72) < 0.001)
        #expect(t.text == "What’s this?" && !t.estimated)
        let longer = try #require(
            WordTiming.resolve(
                [("What", 0.2, 0.18), ("does", 0.45, 0.2), ("THIS", 0.79, 0.3), ("mean", 1.1, 0.4)],
                text: "What does this mean?", origin: 5, voice: nil))
        #expect(abs(longer.reference - 5.79) < 0.001)
        #expect(abs(longer.end - 6.5) < 0.001)
    }
    @Test func distinguishMultiwordSegmentsFromEstimatesAndAmbiguity() throws {
        let multi = try #require(
            WordTiming.resolve(
                [("What is this?", 0.15, 0.90)], text: "What is this?", origin: 0, voice: 0.15...1.1))
        #expect(multi.reference > 0.5 && multi.reference < 1.05 && multi.estimated)
        let simple = try #require(
            WordTiming.resolve([], text: "What's this?", origin: 1, voice: 1.3...2.1))
        #expect(simple.estimated && simple.reference > 1.3 && simple.reference < 2.1)
        for phrase in [
            "This or that?", "This and this", "thistle", "What is the weather?",
            "Which is better, left or right?",
        ] {
            #expect(
                WordTiming.resolve([(phrase, 0.2, 1.3)], text: phrase, origin: 0, voice: 0.2...1.5) == nil)
        }
        #expect(WordTiming.resolve([], text: "What is this?", origin: 2, voice: nil) == nil)
    }
    @Test func oneLookDoesNotRequireAnotherTargetOrAnEndFrame() throws {
        var turn = WordReview()
        turn.record(Data([83]), at: 8.325)
        for t in [8.21, 8.29, 8.37] {
            turn.observe(CGPoint(x: 0.76, y: 0.49), at: t, received: t + 0.13)
        }
        let timing = try #require(
            WordTiming.resolve([], text: "What's this?", origin: 2, voice: 7.975...8.875))
        let result = try turn.match(timing, requireEnd: false)
        let layout = ChartLayout(size: CGSize(width: 1280, height: 800))
        #expect(result.word.bytes == Data([83]))
        #expect(layout.chart(for: result.word.point) == layout.right)
        #expect(result.end == nil && timing.estimated)
    }

    @Test func laterGazeDoesNotMoveThis() throws {
        var t = WordReview()
        for (time, x) in [(1.0, 0.24), (1.6, 0.75), (2.3, 0.25)] {
            t.record(Data([UInt8(time * 10)]), at: time)
            for dt in [-0.12, -0.06, 0] {
                t.observe(CGPoint(x: x, y: 0.45), at: time + dt, received: time + dt + 0.12)
            }
        }
        let word = try #require(
            WordTiming.resolve(
                [("What does", 0.01, 0.56), ("this", 0.65, 0.25), ("mean?", 0.92, 0.45)],
                text: "What does this mean?",
                origin: 1, voice: nil))
        let result = try t.match(word)
        #expect(result.word.number == 2 && result.end?.number == 3)
        #expect(result.word.point?.x == 0.75)
    }
    @Test func englishAnswersAndNamedSide() throws {
        let t = try #require(
            WordTiming.resolve(
                [("the right chart", 0.0, 1.2)], text: "The right chart", origin: 1, voice: nil))
        #expect(t.namedSide == "right")
        let req = try ChartRequest.make(question: "What is this?", markedCrop: Data([1]))
        let body = try #require(req.httpBody)
        #expect(String(decoding: body, as: UTF8.self).contains("English"))
    }
}

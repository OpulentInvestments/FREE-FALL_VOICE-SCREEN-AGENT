import Foundation
import Testing

@testable import FreefallGaze
@testable import FreefallGazeCore

struct SpokenReferenceTests {
    @Test func commonMandarinAndOverlappingTokensRetainReference() throws {
        for phrase in ["这个是什么？", "這個是什麼", "这是啥", "这是什么", "這個是啥", "这里是什么"] {
            let result = try #require(WordTiming.parse([(phrase, 0.32, 1.6)], origin: 3))
            #expect(abs(result.reference - 3.32) < 0.001)
        }
        let exact = try #require(WordTiming.parse([("这个", 0.32, 0.5), ("是什么", 0.72, 0)], origin: 3))
        #expect(abs(exact.reference - 3.32) < 0.001)
    }
}

extension SpokenReferenceTests {
    @Test func fallbackRequiresAQuestionAndRealSpeech() throws {
        let phrase = [("这个是什么", 0.0, 0.0)]
        let timing = try #require(WordTiming.resolve(phrase, text: "这个是什么", origin: 1.0, voice: 1.5...2.6))
        #expect(timing.reference == 1.5 && timing.end == 2.6 && timing.estimated)
        #expect(WordTiming.resolve([], text: "这个是什么", origin: 1, voice: nil) == nil)
        #expect(WordTiming.resolve([], text: "我看这个", origin: 1, voice: 1.5...2.4) == nil)
        #expect(WordTiming.resolve([], text: "这个和这个", origin: 1, voice: 1.5...2.4) == nil)
        #expect(WordTiming.resolve([], text: "不要这样", origin: 1, voice: 1.5...2.4) == nil)
        let exact = try #require(WordTiming.resolve([("这个是什么", 0.4, 1)], text: "这个是什么", origin: 1, voice: 1.6...2.7))
        #expect(!exact.estimated && abs(exact.reference - 1.4) < 0.001)
    }

    @Test func noEstimationFromSilenceOrStartupNoise() throws {
        var span = AudioSpan()
        for i in 0..<8 { _ = span.push(at: 1 + Double(i) * 0.1, duration: 0.1, level: i == 0 ? 0.06 : 0.0) }
        #expect(span.voice == nil)
        for i in 8..<16 { _ = span.push(at: 1 + Double(i) * 0.1, duration: 0.1, level: 0.06) }
        let v = try #require(span.voice)
        #expect(abs(v.lowerBound - 1.8) < 0.001 && abs(v.upperBound - 2.6) < 0.001)
    }
}

extension SpokenReferenceTests {
    @Test func onlyOneChartCanLeaveTheDemo() throws {
        let layout = ChartLayout(size: CGSize(width: 1200, height: 800))
        #expect(layout.chart(for: CGPoint(x: 0.25, y: 0.5)) == layout.left)
        #expect(layout.chart(for: CGPoint(x: 0.75, y: 0.5)) == layout.right)
        #expect(layout.chart(for: CGPoint(x: 0.5, y: 0.5)) == nil)
        #expect(layout.chart(for: CGPoint(x: 0.75, y: 0.04)) == nil)
        #expect(layout.chart(for: nil) == nil)
        #expect(layout.left.maxX < 600 && layout.right.minX > 600)
        #expect(layout.left.minY >= 130)
    }

    @Test func offlinePayloadIsStatelessAndUsesOnlyTheMarkedCrop() throws {
        let bytes = Data([1, 2, 3, 4])
        let request = try ChartRequest.make(question: "这个是什么", markedCrop: bytes)
        #expect(request.url?.absoluteString == "https://api.deepseek.com/chat/completions")
        let body = try #require(request.httpBody)
        let d = try #require(JSONSerialization.jsonObject(with: body) as? [String: Any])
        #expect(d["model"] as? String == "deepseek-flash")
        let messages = try #require(d["messages"] as? [[String: Any]])
        #expect(messages.count == 2)
        let content = try #require(messages[1]["content"] as? [[String: Any]])
        #expect(content.count == 2 && content[0]["text"] as? String == "这个是什么")
        #expect((content[1]["image_url"] as? [String: String])?["url"] == "data:image/jpeg;base64,AQIDBA==")
        #expect(request.value(forHTTPHeaderField: "Authorization") == nil)
    }
}

extension SpokenReferenceTests {
    @Test func missingSentenceEndKeepsRealReference() throws {
        var t = WordReview()
        t.record(Data([8]), at: 1)
        for s in [0.87, 0.94, 1] { t.observe(CGPoint(x: 0.25, y: 0.51), at: s, received: s + 0.21) }
        let timing = try #require(WordTiming.parse([("这个是什么", 1.05, 1.22)], origin: 0))
        let pair = try t.match(timing, requireEnd: false)
        #expect(pair.word.bytes == Data([8]) && pair.end == nil)
        #expect(pair.word.point == t.focus(at: timing.reference).point)
    }
}

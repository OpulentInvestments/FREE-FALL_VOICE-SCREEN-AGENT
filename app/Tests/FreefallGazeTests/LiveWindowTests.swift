import AppKit
@testable import FreefallCore
import Testing

@testable import FreefallClient
@testable import FreefallGaze

struct LiveWindowTests {
    let display = DisplayGeometry(id: 7, x: 0, y: 0, widthPt: 1440, heightPt: 900, scale: 2)
    func sample(_ seq: UInt32, _ t: Double, red: Bool = true) -> CapturedFrame {
        let ctx = CGContext(
            data: nil, width: 960, height: 600, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        ctx.setFillColor(red: red ? 1 : 0, green: 0, blue: red ? 0 : 1, alpha: 1)
        ctx.fill(CGRect(x: 0, y: 0, width: 960, height: 600))
        let data = NSBitmapImageRep(cgImage: ctx.makeImage()!).representation(using: .jpeg, properties: [:])!
        return CapturedFrame(jpeg: data, seq: seq, ts: t + 0.06, width: 960, height: 600, display: display, captured: t)
    }

    @Test func aLateLookReferencesOnlyTheScreenThatExistedAtExposure() throws {
        var index = LiveGazeIndex(display: display)
        let first = index.record(sample(11, 1.00))
        let second = index.record(sample(12, 1.16, red: false))
        #expect(first && second)
        let point = CGPoint(x: 0.75, y: 0.5)
        _ = index.sample(point, at: 1.02, now: 1.27)
        _ = index.sample(point, at: 1.08, now: 1.33)
        let candidate = index.sample(point, at: 1.14, now: 1.39)
        let match = try #require(candidate)
        #expect(match.seq == 11 && match.x == 0.75)
        let lost = index.sample(nil, at: 1.18, now: 1.4)
        #expect(lost == nil)
    }

    @Test func inconsistentFramesCannotRefreshAnEarlierTarget() {
        for i in 0..<7 {
            var index = LiveGazeIndex(display: display)
            _ = index.record(sample(11, 1.0))
            var f = sample(12, 1.10)
            switch i {
            case 0: f.cropped = true
            case 1: f.windows = 1
            case 2: f.display.id = 8
            case 3: f.captured = nil
            case 4: f.seq = 10
            case 5: f.captured = 1.8
            default: f.jpeg = Data()
            }
            _ = index.record(f)
            for t in [1.10, 1.14, 1.19] {
                let result = index.sample(CGPoint(x: 0.2, y: 0.5), at: t, now: t + 0.10)
                #expect(result == nil)
            }
        }
    }
}

extension LiveWindowTests {
    @Test func wireCarriesRawAndSmoothedPositionsOnTheSameExposure() throws {
        var index = LiveGazeIndex(display: display)
        _ = index.record(sample(10, 2))
        for t in [2.01, 2.07] { _ = index.read(CGPoint(x: 0.5, y: 0.4), at: t, now: t + 0.10) }
        let at = 2.14
        let hit = index.read(CGPoint(x: 0.52, y: 0.42), at: at, now: at + 0.11)
        let obj = try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode(hit)) as? [String: Any])
        #expect(obj["raw_x"] as? Double == 0.52)
        #expect(obj["raw_y"] as? Double == 0.42)
        #expect(obj["x"] as? Double == 0.5)
        #expect(obj["at"] as? Double == at)
    }
}

extension LiveWindowTests {
    @Test @MainActor func detectTextGeometryWithoutLeakingStrings() throws {
        let image = NSImage(size: NSSize(width: 760, height: 440))
        image.lockFocus()
        NSColor.white.setFill()
        NSRect(x: 0, y: 0, width: 760, height: 440).fill()
        ("PLANT  WINDOW" as NSString).draw(at: NSPoint(x: 100, y: 150),
            withAttributes: [.font: NSFont.systemFont(ofSize: 44), .foregroundColor: NSColor.black])
        image.unlockFocus()
        let data = try #require(image.tiffRepresentation)
        let result = GazeElements.detect(data)
        let wire = String(decoding: try JSONEncoder().encode(result), as: UTF8.self)
        #expect(wire.contains("line") && wire.contains("word"))
        #expect(!wire.contains("WINDOW") && !wire.contains("PLANT"))
        #expect(GazeElements.detect(Data()).isEmpty)
    }
}

extension LiveWindowTests {
    @Test @MainActor func largeStandaloneWordHasACompleteBox() throws {
        let image = NSImage(size: NSSize(width: 582, height: 432))
        image.lockFocus()
        NSColor.white.setFill()
        NSRect(x: 0, y: 0, width: 582, height: 432).fill()
        let title = "harbor" as NSString
        let style: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: 54, weight: .bold),
                                                    .foregroundColor: NSColor.black]
        title.draw(at: NSPoint(x: 250, y: 95), withAttributes: style)
        let size = title.size(withAttributes: style)
        // Overlay across the descenders models a partially occluded large label.
        NSColor.cyan.setStroke()
        let ring = NSBezierPath(ovalIn: NSRect(x: 185, y: 110, width: 212, height: 212))
        ring.lineWidth = 4
        ring.stroke()
        image.unlockFocus()
        let data = try #require(image.tiffRepresentation)
        let words = GazeElements.detect(data).filter { $0.unit == "word" }
        let widths = words.map { $0.w * 582.0 }
        let expected = Double(size.width)
        #expect(widths.contains { $0 >= expected * 0.85 && $0 < expected * 1.2 })
    }
}

extension LiveWindowTests {
    @Test func refiningALabelNeverMergesTwoWords() {
        let label = CGRect(x: 0.2, y: 0.4, width: 0.2, height: 0.06)
        let first = CGRect(x: 0.20, y: 0.4, width: 0.08, height: 0.06)
        let second = CGRect(x: 0.32, y: 0.4, width: 0.08, height: 0.06)
        var fragment = [second]
        GazeElements.refine(label, in: &fragment)
        #expect(fragment == [label])
        var adjacent = [first, second]
        GazeElements.refine(label, in: &adjacent)
        #expect(adjacent == [first, second])
    }
}

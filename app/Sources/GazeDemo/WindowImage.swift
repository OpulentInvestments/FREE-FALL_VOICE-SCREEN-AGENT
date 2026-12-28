import AppKit
import FreefallGaze
import FreefallGazeCore
import SwiftUI

/// Read only our own view hierarchy. No desktop capture or system-wide
/// screen-recording entitlement. Store an unmarked image at each sample.
@MainActor
enum WindowImage {
    static func jpeg(_ view: NSView) -> Data? {
        let bounds = view.bounds
        guard bounds.width >= 200, bounds.height >= 100 else { return nil }
        view.layoutSubtreeIfNeeded()
        let w = min(1280, Int(bounds.width))
        let h = Int(bounds.height * Double(w) / bounds.width)
        guard
            let bitmap = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h,
                bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)
        else { return nil }
        bitmap.size = bounds.size
        view.cacheDisplay(in: bounds, to: bitmap)
        return bitmap.representation(using: .jpeg, properties: [.compressionFactor: 0.87])
    }
}

@MainActor
enum SampleReview {
    static func make() -> WordReview.Pair? {
        var turn = WordReview()
        for (i, t) in [1.0, 2.5].enumerated() {
            let view = NSHostingView(
                rootView: ReadingPage(
                    page: i, status: demoText("Offline example    ·    Scripted data", "离线样例    ·    预设数据")))
            view.frame = NSRect(x: 0, y: 0, width: 1100, height: 700)
            guard let original = WindowImage.jpeg(view) else { return nil }
            turn.record(original, at: t)
            for s in [t - 0.12, t - 0.06, t] {
                turn.observe(CGPoint(x: i == 0 ? 0.25 : 0.75, y: 0.5), at: s, received: s + 0.21)
            }
        }
        let timing =
            demoInMandarin
            ? WordTiming.parse([("这个", 0.55, 0.32), ("是什么意思", 0.87, 1.18)], origin: 0.5)
            : WordTiming.resolve(
                [("What does", 0.01, 0.49), ("this", 0.55, 0.32), ("mean?", 0.87, 1.18)], text: "What does this mean?",
                origin: 0.5, voice: nil)
        guard let timing
        else { return nil }
        return try? turn.match(timing)
    }
}

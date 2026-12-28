import Foundation

/// Eye exposure and speech use the same monotonic session clock. No camera,
/// screen bytes, speech recognizer, client credentials or provider dependency.
package struct GazeHistory {
    package static let maximumDelay = 0.42
    private var samples: [(time: Double, point: CGPoint?)] = []
    package init() {}

    package mutating func observe(_ point: CGPoint?, at t: Double, received: Double) {
        guard t.isFinite, t >= 0, t > (samples.last?.time ?? -.infinity) else { return }
        let valid = point.flatMap { p -> CGPoint? in
            guard (0...Self.maximumDelay).contains(received - t),
                (0..<1).contains(p.x), (0..<1).contains(p.y)
            else { return nil }
            return p
        }
        samples.append((t, valid))
        if samples.count > 360 { samples.removeFirst() }
    }

    package func focus(at time: Double) -> (point: CGPoint?, time: Double?) {
        // A blink *after* the reference must not destroy evidence at the word.
        // A missing observation *before* it breaks the run.
        let recent = samples.filter { $0.time <= time && time - $0.time <= 0.32 }.suffix(3)
        let points = recent.compactMap(\.point)
        var center: CGPoint?
        if points.count == 3, let last = recent.last, time - last.time <= 0.17 {
            let p = CGPoint(x: points.map(\.x).sorted()[1], y: points.map(\.y).sorted()[1])
            // A jump cannot stamp the old center onto a newer page. Wait for
            // a second sample near the new area before using that timestamp.
            func supports(_ v: CGPoint) -> Bool { hypot(v.x - p.x, v.y - p.y) <= 0.10 }
            if let newest = points.last, supports(newest), points.dropLast().contains(where: supports) {
                center = p
            }
        }
        return (center, center == nil ? nil : recent.last?.time)
    }

    /// Select the page visible at the observation, even if the transcript
    /// arrived after scrolling. The question bounds how old that page may be.
    package static func frame<T>(
        in frames: [T], captured: KeyPath<T, Double>, at gaze: Double,
        reference: Double, maximumAge: Double
    ) -> T? {
        guard gaze <= reference, let frame = frames.last(where: { $0[keyPath: captured] <= gaze }),
            reference - frame[keyPath: captured] <= maximumAge
        else { return nil }
        return frame
    }
}

import Foundation
import FreefallClient
import FreefallCore
import FreefallGazeCore

/// Only keep timing and frame numbers. Live's local service owns the
/// already masked pixels and is the only path that can send a crop.
private struct SharedGazeWindow {
    struct Frame {
        let seq: UInt32
        let time: Double
    }

    let display: DisplayGeometry
    private var frames: [Frame] = []
    private var eyes = GazeHistory()
    private(set) var mapping: Mapping?

    init(display: DisplayGeometry) {
        self.display = display
    }

    mutating func reset() {
        self = Self(display: display)
    }

    mutating func record(_ frame: CapturedFrame) -> Bool {
        guard frame.display == display, !frame.cropped, frame.windows == nil,
            frame.width > 0, frame.height > 0, !frame.jpeg.isEmpty,
            mapping == nil || mapping == frame.mapping else {
            reset()
            return false
        }
        // Same clock rule as screen_clock() on the local service.
        let time = frame.changedRect == [] ? frame.ts : frame.captured
        guard frames.last.map({ frame.seq > $0.seq }) ?? true else {
            reset()
            return false
        }
        guard let t = time, t.isFinite, frame.ts.isFinite, t >= 0, t <= frame.ts,
              t >= (frames.last?.time ?? 0) else {
            // A measurement may predate the session or the send time of a
            // heartbeat. Drop that run. The next valid frame can resume Live.
            reset()
            return true
        }
        mapping = frame.mapping
        frames.append(Frame(seq: frame.seq, time: t))
        if frames.count > 8 { frames.removeFirst() }
        return true
    }

    mutating func observe(_ point: CGPoint?, at time: Double, received: Double) {
        eyes.observe(point, at: time, received: received)
    }

    func focus(at time: Double) -> CGPoint? {
        let hit = eyes.focus(at: time)
        return hit.time == time ? hit.point : nil
    }

    func frame(at time: Double) -> Frame? {
        frames.last { $0.time <= time }
    }
}

/// Convert the matching exposure to a wire hint. Late eyes can only label
/// their original frame. Ordinary Live never constructs this adapter.
package struct LiveGazeIndex {
    private var window: SharedGazeWindow
    private var lastEye = -Double.infinity
    private var paired: LiveGazeHint?
    package var display: DisplayGeometry { window.display }

    package init(display: DisplayGeometry) {
        window = SharedGazeWindow(display: display)
    }

    package mutating func record(_ frame: CapturedFrame) -> Bool {
        let ok = window.record(frame)
        if window.mapping == nil { paired = nil }
        return ok
    }

    package mutating func sample(_ point: CGPoint?, at time: Double, now: Double) -> LiveGazeHint? {
        read(point, at: time, now: now).hint
    }

    package mutating func read(_ point: CGPoint?, at time: Double, now: Double) -> LiveGazeSample {
        guard time.isFinite, time > lastEye else { return .lost(at: time) }
        lastEye = time
        window.observe(point, at: time, received: now)
        guard let mapping = window.mapping, let focus = window.focus(at: time),
              let frame = window.frame(at: time), let point else {
            paired = nil
            return .lost(at: time)
        }
        let w = mapping.shotW, h = mapping.shotH
        if time - frame.time <= 0.22 {
            let hint = LiveGazeHint(seq: frame.seq, at: time, point: focus, width: w,
                                    height: h, historical: now - time > 0.18, raw: point)
            paired = hint
            return .matched(hint)
        }

        // A still focus can outlast the screenshot cadence. Do not stamp a new
        // location onto old pixels or advance the previous eye's timestamp.
        guard let old = paired, old.seq == frame.seq, time - old.at < 0.18 else {
            paired = nil
            return .lost(at: time)
        }
        func inside(_ p: CGPoint) -> Bool {
            let distance = hypot((p.x - old.x) * Double(w), (p.y - old.y) * Double(h))
            return distance <= old.radius * Double(min(w, h))
        }
        guard inside(focus), inside(point) else {
            paired = nil
            return .lost(at: time)
        }
        return .unpaired(at: time, previous: old)
    }
}

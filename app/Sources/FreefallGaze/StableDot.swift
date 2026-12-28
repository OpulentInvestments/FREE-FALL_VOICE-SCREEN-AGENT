import Foundation

private func median(_ values: [Double]) -> Double {
    values.sorted()[values.count / 2]
}

/// Same cue delay, eye/pose scales and robust drift check as the research trial.
public struct StableDot {
    private let start: Double
    private var rows: [(Double, [Double])] = []
    public private(set) var message = demoText("Look at the dot and sit comfortably.", "看向蓝点，保持自然坐姿")
    public init(start: Double) { self.start = start }

    public mutating func add(_ row: [Double]?, captured t: Double, received now: Double) -> [Double]? {
        guard t >= start + 0.55, t > (rows.last?.0 ?? -.infinity) else { return nil }
        guard (0...0.42).contains(now - t), let row, [8, 105].contains(row.count),
            row.allSatisfy(\.isFinite)
        else {
            rows.removeAll()
            message =
                now - t > 0.42
                ? demoText("Camera lag. Retrying…", "画面延迟，正在重试")
                : demoText("Keep both eyes visible and only one person in view.", "请让双眼和一张脸出现在镜头内")
            return nil
        }
        if let last = rows.last, t - last.0 > 0.175 || last.1.count != row.count { rows.removeAll() }
        rows.append((t, row))
        rows.removeAll { t - $0.0 > 0.58 }
        message = demoText("Hold for a moment.", "保持片刻")
        guard rows.count >= 4, t - rows[0].0 >= 0.18 else { return nil }
        let checks =
            row.count == 8
            ? [(0, 0.08), (1, 0.08)]
            : [(0, 0.58), (1, 0.7), (50, 0.58), (51, 0.7), (100, 0.09), (101, 0.09), (102, 0.052), (103, 0.052)]
        for (i, limit) in checks {
            let v = rows.map { $0.1[i] }
            let half = v.count / 2
            let middle = median(v)
            let shift = median(Array(v.prefix(half))) - median(Array(v.suffix(half)))
            guard median(v.map { abs($0 - middle) }) < limit, abs(shift) < limit * 1.5 else {
                message =
                    i >= 100
                    ? demoText("Head position changing. Hold for a moment.", "头部位置在变化，稍等一下")
                    : demoText("Eye readings changing. Hold for a moment.", "眼部读数在变化，稍等一下")
                return nil
            }
        }
        return row.indices.map { i in median(rows.map { $0.1[i] }) }
    }
}

/// A reversible post-fit adjustment. Only the four coefficients survive
/// calibration. All measurements are made using the original nine-point map.
public struct GazeTrim: Codable {
    public static let targets = [
        CGPoint(x: 0.5, y: 0.5), CGPoint(x: 0.21, y: 0.5), CGPoint(x: 0.79, y: 0.5),
        CGPoint(x: 0.5, y: 0.21), CGPoint(x: 0.5, y: 0.79),
    ]
    let sx, sy, cx, cy: Double
    var valid: Bool {
        (0.70...1.18).contains(sx) && (0.70...1.18).contains(sy)
            && (0.39...0.61).contains(cx) && (0.39...0.61).contains(cy)
    }

    public init?(_ measured: [CGPoint]) {
        guard measured.count == 5, measured.allSatisfy({ (0..<1).contains($0.x) && (0..<1).contains($0.y) }) else {
            return nil
        }
        let dx = measured[2].x - measured[1].x
        let dy = measured[4].y - measured[3].y
        guard dx > 0, dy > 0 else { return nil }
        // Estimate the neutral point from the center and two perpendicular
        // controls. A bad reading on one axis cannot rotate the other axis.
        cx = median([measured[0].x, measured[3].x, measured[4].x])
        cy = median([measured[0].y, measured[1].y, measured[2].y])
        sx = abs(dx - 0.58) < 0.018 ? 1 : 0.58 / dx
        sy = abs(dy - 0.58) < 0.018 ? 1 : 0.58 / dy
        guard valid else { return nil }
        for (p, goal) in zip(measured, Self.targets) {
            let fixed = apply(p)
            guard hypot(fixed.x - goal.x, fixed.y - goal.y) <= 0.10 else { return nil }
        }
    }

    public func apply(_ p: CGPoint) -> CGPoint {
        CGPoint(x: 0.5 + (p.x - cx) * sx, y: 0.5 + (p.y - cy) * sy)
    }

    var summary: String {
        String(format: demoText("Horizontal %.0f%% · Vertical %.0f%%", "横向 %.0f%% · 纵向 %.0f%%"), sx * 100, sy * 100)
    }
}

/// Keep successful cues, moving only an unsuccessful cue to the back.
public struct DotRound {
    private var order: [Int]
    private var readings: [[Double]?]
    public init(count: Int) {
        order = Array(0..<count)
        readings = Array(repeating: nil, count: count)
    }
    public var current: Int? { order.first }
    public var completed: Int { readings.count - order.count }
    public var samples: [[Double]] { readings.compactMap { $0 } }
    public mutating func finish(_ row: [Double]?) {
        guard let id = current else { return }
        order.removeFirst()
        if let row { readings[id] = row } else { order.append(id) }
    }
}

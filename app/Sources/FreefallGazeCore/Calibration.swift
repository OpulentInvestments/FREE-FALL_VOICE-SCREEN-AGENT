import Foundation

/// Collect one robust observation per dot. Discard the transition between
/// targets and restart the current dot if the detector loses either eye.
public struct GazeSampler {
    private var start: Double
    private var rows: [[Double]] = []
    private var last = -Double.infinity
    public private(set) var samples: [[Double]] = []
    public var index: Int { samples.count }
    public init(start: Double) { self.start = start }

    public mutating func add(_ features: [Double]?, at time: Double) -> Bool {
        guard index < GazeCalibration.targets.count, time.isFinite, time > last, time - start >= 0.75 else {
            return false
        }
        if time - last > 0.25 { rows.removeAll() }
        last = time
        guard let features, !features.isEmpty, features.allSatisfy(\.isFinite),
            features.count == (samples.first ?? rows.first ?? features).count
        else {
            rows.removeAll()
            return false
        }
        rows.append(features)
        guard rows.count == 5 else { return false }
        samples.append(features.indices.map { i in rows.map { $0[i] }.sorted()[2] })
        rows.removeAll()
        start = time
        return true
    }
}

/// Small dual ridge fit. Fold the nine observations into a linear readout
/// once so inference needs only two dot products. Only slopes and intercepts may be saved.
public struct GazeCalibration: Codable {
    public static let targets = [
        CGPoint(x: 0.5, y: 0.5), CGPoint(x: 0.1, y: 0.12), CGPoint(x: 0.9, y: 0.88),
        CGPoint(x: 0.9, y: 0.12), CGPoint(x: 0.1, y: 0.88), CGPoint(x: 0.5, y: 0.12),
        CGPoint(x: 0.5, y: 0.88), CGPoint(x: 0.1, y: 0.5), CGPoint(x: 0.9, y: 0.5),
    ]
    private let wx, wy: [Double]
    private let bx, by: Double

    private static func dot(_ a: [Double], _ b: [Double]) -> Double {
        zip(a, b).reduce(0) { $0 + $1.0 * $1.1 }
    }

    public init?(samples: [[Double]]) {
        self.init(samples: samples, targets: Self.targets)
    }

    // Hold out one observation at a time. In-sample residuals can be tiny
    // even when one label is wrong in a high-dimensional calibration.
    package static func suspect(in samples: [[Double]]) -> Int? {
        guard samples.count == targets.count else { return nil }
        var errors = [(index: Int, error: Double)]()
        for i in samples.indices {
            var train = samples
            let omitted = train.remove(at: i)
            var labels = targets
            let actual = labels.remove(at: i)
            guard let fit = GazeCalibration(samples: train, targets: labels),
                  let p = fit.project(omitted) else { continue }
            errors.append((i, hypot(p.x - actual.x, p.y - actual.y)))
        }
        guard errors.count >= 7 else { return nil }
        errors.sort { $0.error < $1.error }
        let worst = errors.last!
        let median = errors[errors.count / 2].error
        return worst.error > max(0.34, 2 * median + 0.06) ? worst.index : nil
    }

    private init?(samples: [[Double]], targets: [CGPoint]) {
        let n = targets.count
        guard samples.count == n, let first = samples.first, !first.isEmpty,
            samples.allSatisfy({ $0.count == first.count && $0.allSatisfy(\.isFinite) })
        else { return nil }
        let m = first.indices.map { i in samples.reduce(0.0) { $0 + $1[i] } / Double(n) }
        let centered = samples.map { zip($0, m).map(-) }
        let variance = centered.reduce(0.0) { $0 + Self.dot($1, $1) } / Double(n)
        guard variance.isFinite, variance > 1e-8 else { return nil }
        var a: [[Double]] = []
        let mx = targets.reduce(0.0) { $0 + $1.x } / Double(n)
        let my = targets.reduce(0.0) { $0 + $1.y } / Double(n)
        for (i, target) in targets.enumerated() {
            var row = centered.map { Self.dot(centered[i], $0) }
            row[i] += max(1e-6, variance * 0.075)
            row += [target.x - mx, target.y - my]
            a.append(row)
        }
        for k in 0..<n {
            let pivot = a[k][k]
            guard pivot.isFinite, pivot > 0 else { return nil }
            for j in k..<(n + 2) { a[k][j] /= pivot }
            for i in 0..<n where i != k {
                let factor = a[i][k]
                for j in k..<(n + 2) { a[i][j] -= factor * a[k][j] }
            }
        }
        func weights(_ col: Int) -> [Double] {
            first.indices.map { j in (0..<n).reduce(0.0) { $0 + centered[$1][j] * a[$1][col] } }
        }
        wx = weights(n)
        wy = weights(n + 1)
        bx = mx - Self.dot(m, wx)
        by = my - Self.dot(m, wy)
        // A fit that collapsed to one axis still has finite coefficients.
        // Check both spans before showing the user a stationary ring.
        for axis in [wx, wy] {
            let projected = centered.map { Self.dot($0, axis) }
            guard projected.allSatisfy(\.isFinite), let low = projected.min(), let high = projected.max(),
                high - low > 0.2
            else { return nil }
        }
    }

    private func project(_ features: [Double]) -> CGPoint? {
        guard !wx.isEmpty, features.count == wx.count, wx.count == wy.count else { return nil }
        let x = bx + Self.dot(features, wx)
        let y = by + Self.dot(features, wy)
        return x.isFinite && y.isFinite ? CGPoint(x: x, y: y) : nil
    }

    public func predict(_ features: [Double]) -> CGPoint? {
        guard let p = project(features), (0..<1).contains(p.x), (0..<1).contains(p.y) else { return nil }
        return p
    }
}

import Foundation
import FreefallGazeCore

/// Temporary, camera-independent calibration state. Only the completed fit
/// leaves this value. Green means an accepted sample, not measured accuracy.
package struct CalibrationRun {
    private var sampler: StableDot
    private var samples = [[Double]]()
    private var previous: (index: Int, row: [Double])?
    private let prior: GazeCalibration?
    private var nextAt: Double?
    private var retry: Int?
    private var repairs = 0
    private var cueStart: Double
    package private(set) var index = 0
    package private(set) var fit: GazeCalibration?
    package private(set) var failed = false
    package private(set) var status = "Look at the blue dot"
    package var green: Bool { nextAt != nil }

    package init(start: Double, prior: GazeCalibration? = nil) {
        sampler = StableDot(start: start)
        self.prior = prior
        cueStart = start
    }

    private func followed(_ row: [Double], now: Double) -> Bool {
        guard let old = previous, old.index != index else { return true }
        guard old.row.count == row.count else { return false }
        let targets = GazeCalibration.targets
        let from = targets[old.index], to = targets[index]
        // The old model is only a hint. In particular never trap a user who
        // is deliberately redoing a bad fit or changing posture.
        if let p = prior?.predict(row), let q = prior?.predict(old.row) {
            let travel = hypot(p.x - q.x, p.y - q.y)
            if travel > 0.10, hypot(p.x - to.x, p.y - to.y) < 0.25 { return true }
            if now - cueStart < 1.5 && hypot(p.x-from.x, p.y-from.y) < 0.18 { return false }
        }
        // Eye movement alone, excluding head pose and face size. Require
        // coherent motion on the axis of the cue, in either camera orientation.
        let horizontal = abs(to.x - from.x) >= abs(to.y - from.y)
        let i = horizontal ? 0 : 1
        let change = row[i] - old.row[i]
        if row.count == 8 { return abs(change) >= 0.025 }
        let right = row[50+i] - old.row[50+i]
        let center = (row[2+i] - old.row[2+i] + row[52+i] - old.row[52+i]) / 2
        let pupils = (change + right) / 2
        if abs(pupils) < 0.12 && abs(center) < 0.045 { return false }
        return change * right >= 0 || abs(center) > 0.08
    }

    package mutating func add(_ features: [Double]?, captured time: Double, received now: Double) {
        guard fit == nil, !failed else { return }
        if let until = nextAt {
            guard now >= until else { return }
            nextAt = nil
            if let retry {
                index = retry
                self.retry = nil
                status = "Check this point again"
            } else if samples.count == GazeCalibration.targets.count {
                fit = GazeCalibration(samples: samples)
                failed = fit == nil
                return
            } else {
                index = samples.count
                status = "Look at the next dot"
            }
            cueStart = now
            sampler = StableDot(start: now)
            return
        }
        guard let row = sampler.add(features, captured: time, received: now) else {
            status = sampler.message
            return
        }
        guard followed(row, now: now) else {
            status = "Move your eyes to the new dot"
            return
        }
        if index == samples.count { samples.append(row) } else { samples[index] = row }
        previous = (index, row)
        if samples.count == GazeCalibration.targets.count, let suspect = GazeCalibration.suspect(in: samples) {
            guard repairs < 3 else { failed = true; return }
            repairs += 1
            if suspect == index {
                sampler = StableDot(start: now)
                status = "Look at this point again"
                return
            }
            retry = suspect
        }
        nextAt = now + 0.15
        status = "Captured"
    }
}

import Foundation
import Testing
@testable import FreefallGazeCore
@testable import FreefallGaze

struct FocusContinuityTests {
    func eye(_ i: Int) -> [Double] {
        let p = GazeCalibration.targets[i]
        return [p.x, p.y, 0, 0, 0, 0, 0, 0]
    }

    @Test func stableAtLastDotCannotAdvance() {
        var run = CalibrationRun(start: 0)
        for i in 0...16 {
            let at = Double(i)*0.05
            run.add(eye(0), captured: at, received: at)
        }
        #expect(run.green)
        #expect(run.index == 0)
        for i in 17...55 {
            let at = Double(i)*0.05
            run.add(eye(0), captured: at, received: at)
        }
        #expect(run.index == 1)
        #expect(!run.green)
        for i in 56...77 {
            let at = Double(i)*0.05
            run.add(eye(1), captured: at, received: at)
        }
        #expect(run.index == 2 || run.green)
    }

    @Test func nineSignalsAndHeldOutCheckRejectAnOutlier() {
        let good = (0..<9).map(eye)
        #expect(GazeCalibration.suspect(in: good) == nil)
        var bad = good
        bad[4] = eye(1)
        #expect(GazeCalibration.suspect(in: bad) == 4)
        var run = CalibrationRun(start: 0)
        for i in 0..<400 {
            let time = Double(i) / 25
            run.add(eye(run.index), captured: time, received: time)
            if run.fit != nil { break }
        }
        #expect(run.fit != nil)
    }

    @Test func recognizerCanFlushATurnWithoutPausingLive() {
        var gate = SpeechEndpoint()
        func tick(_ active: Bool) -> Bool { gate.feed(voiced: active, duration: 0.04) }
        for _ in 0..<10 { #expect(!tick(false)) }
        for _ in 0..<5 { #expect(!tick(true)) }
        for _ in 0..<7 { #expect(!tick(false)) }
        #expect(tick(false))
        #expect(!tick(false))
    }
}

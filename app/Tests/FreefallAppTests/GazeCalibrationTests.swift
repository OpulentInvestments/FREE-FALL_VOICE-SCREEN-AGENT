import AppKit
import Foundation
import FreefallCore
import FreefallGaze
import Testing

@testable import FreefallApp
@testable import FreefallClient
@testable import FreefallGazeCore

@MainActor struct GazeCalibrationTests {
    private func fresh() -> AppState {
        let state = AppState(store: UserDefaults(suiteName: "ai.freefall.ask-tests." + UUID().uuidString)!, mic: OfflineGazeMic())
        state.keyIsSaved = { _ in false }
        state.readPermissions = { .init(screenRecording: true, accessibility: true, microphone: .notAsked) }
        state.provider = "Demo"
        state.draft = "这个是什么？"
        return state
    }

    @Test func historyReplayStaysADryRunWithAnIdleGazePreference() {
        let state = fresh()
        state.gazeLiveEnabled = true
        state.status = .connecting  // Queue only, never open a connection.
        state.ask("Replay this task", replay: true)
        #expect(state.pendingText.first?.replay == true)
        #expect(state.pendingText.first?.text == "Replay this task")
        #expect(state.gazeController.active == false)
    }

    @Test func stoppedSharingRequiresExplicitAction() {
        let state = fresh()
        state.gazeLiveEnabled = true
        state.provider = "DeepSeek"
        state.model = "deepseek-flash"
        state.keyIsSaved = { _ in true }
        state.consent = .init(accepted: Set(state.recipients(includeLive: true)))
        let ask = state.gazeController
        let session = ClientSession(config: SessionConfig())
        state.session = session
        state.status = .connected
        state.wire(session)
        state.autoStartBrain = true
        state.brainURL = "ws://127.0.0.1:8765/v1/session"
        state.tasks.removeAll()
        var reconnects = 0
        state.ensureBrain = { _, _ in reconnects += 1 }  // No socket, camera or model.
        state.stop()
        session.heldFrames(.noBounds, since: 0)
        state.shareBuiltInForGaze()
        #expect(reconnects == 0 && session.stopped && state.session === session)
        session.heldFrames(nil, since: 0)
        #expect(reconnects == 0)
        state.shareBuiltInForGaze()
        #expect(reconnects == (ask.builtIn == nil ? 0 : 1))
        #expect(!ask.active && !state.live && !state.listening && state.pendingText.isEmpty)
    }

    @Test func languageAndCalibrationSurviveAnUpgradeAndTurningGazeOff() throws {
        let state = fresh()
        let fit = try #require(GazeCalibration(samples: GazeCalibration.targets.map { [Double($0.x), Double($0.y)] }))
        let profile = GazeCalibrationController.Profile(size: .init(width: 600, height: 400), fit: fit, trim: nil)
        let data = try JSONEncoder().encode(profile)
        state.defaults.set(data, forKey: "GazeAsk.vision.v1")
        state.defaults.set(true, forKey: "GazeAsk.chinese")
        state.gazeLiveEnabled = true
        #expect(state.gazeController.chinese && state.gazeController.profile != nil)
        state.gazeLiveEnabled = false
        let fresh = AppState(store: state.defaults)
        #expect(!fresh.gazeLiveEnabled && !fresh.gazeController.active && fresh.gazeController.profile != nil)
        #expect(fresh.defaults.data(forKey: "GazeAsk.vision.v1") == data)
        fresh.gazeController.delete()
        #expect(AppState(store: fresh.defaults).gazeController.profile == nil)
    }

    @Test func firstRunOffersOnlyUsableCalibrationAndCopiesOnlyOnRequest() throws {
        let state = fresh()
        state.gazeLiveEnabled = true
        let calibration = state.gazeController
        calibration.readBuiltIn = { nil }
        #expect(state.gazeLiveBlock()?.contains("Open the built-in") == true)
        calibration.readBuiltIn = { DisplayGeometry(id: 7, x: 0, y: 0, widthPt: 800, heightPt: 480, scale: 2) }
        calibration.demoData = { nil }
        #expect(calibration.matchingDemo == nil)
        let fit = try #require(GazeCalibration(samples: GazeCalibration.targets.map { [Double($0.x), Double($0.y)] }))
        func demo(_ w: CGFloat) throws -> Data {
            try JSONEncoder().encode(GazeCalibrationController.Profile(size: CGSize(width: w, height: 480), fit: fit, trim: nil))
        }
        let wrong = try demo(960), right = try demo(800)
        calibration.demoData = { wrong }
        #expect(calibration.matchingDemo == nil)
        calibration.demoData = { right }
        #expect(calibration.matchingDemo != nil && calibration.profile == nil)
        #expect(state.defaults.data(forKey: "GazeAsk.vision.v1") == nil)
        state.gazeLiveStatus = "Calibrate first"
        calibration.importDemo()
        #expect(calibration.isCalibrated && calibration.matchingDemo == nil && state.gazeLiveStatus.isEmpty)
        #expect(!state.live && !calibration.active)
    }

    @Test func neitherCalibrationNorGazeLiveCanStartDuringTheOther() {
        let state = fresh()
        state.gazeLiveEnabled = true
        state.live = true
        state.gazeController.begin()
        #expect(!state.gazeController.active)
        state.live = false
        state.gazeRestart = UUID()
        state.gazeController.begin()
        state.ask("do not send")
        state.startListening()
        #expect(!state.gazeController.active && !state.listening && state.pendingText.isEmpty)
        state.setLive(false)
        #expect(!state.gazeStarting && !state.live)
    }
}

final class OfflineGazeMic: MicrophoneStreaming {
    var onChunk: ((Data) -> Void)?
    var onLevel: ((Double) -> Void)?
    var deviceID: UInt32?
    var opens = 0
    func start() throws { opens += 1 }
    func stop() {}
}

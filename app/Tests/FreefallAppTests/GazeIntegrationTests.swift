import Foundation
import FreefallClient
import FreefallCore
import Testing
@testable import FreefallApp

@MainActor struct GazeIntegrationTests {
    @Test func legacyAskCannotInterceptAnOrdinaryTaskOrConsentToLive() {
        for live in [false, true] {
            let store = UserDefaults(suiteName: "ai.freefall.integration." + UUID().uuidString)!
            store.set(true, forKey: "GazeAsk.enabled")
            store.set(live, forKey: "GazeLive.enabled")
            let host = AppState(store: store)
            host.keyIsSaved = { _ in false }
            host.status = .connecting // ordinary queue, never open a socket
            host.readPermissions = { .init(screenRecording: true, accessibility: true, microphone: .allowed) }
            host.ask("Ordinary test task")
            #expect(host.pendingText.first?.text == "Ordinary test task")
            #expect(host.gazeLiveEnabled == live && !host.gazeController.active)
            #expect(!host.live && !host.listening && !host.gazeLiveRunning)
        }
    }

    @Test func userCanDistinguishMissingTranscriptFromExpiredTiming() {
        let late = GazeReviewTurn.hint("transcript_pending", chinese: true)
        let stale = GazeReviewTurn.hint("speech_stale", chinese: true)
        #expect(late != stale)
    }

    @Test func cancellingDisclosureNeverLeavesLiveQueuedOrBlocksAsk() {
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.disclosure." + UUID().uuidString)!, mic: OfflineGazeMic())
        host.keyIsSaved = { _ in false }
        host.gazeLiveEnabled = true
        host.status = .connecting
        host.consent = .init(accepted: Set(host.recipients(includeLive: false)))
        host.wantsLive = true
        host.needsDisclosure = true
        host.setLive(false)
        #expect(!host.wantsLive && !host.gazeStarting && !host.needsDisclosure)
        #expect(!host.live && host.gazeLiveEnabled && !host.gazeController.active)
        #expect(host.shownRecipients == host.recipients(includeLive: false))
        host.ask("Continue the previous task")
        #expect(host.pendingText.count == 1)
    }
}

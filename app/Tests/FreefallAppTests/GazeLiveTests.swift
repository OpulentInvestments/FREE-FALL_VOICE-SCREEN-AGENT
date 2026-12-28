import ScreenCaptureKit
import AVFoundation
import AppKit
import FreefallCore
import FreefallGaze
import Testing
@testable import FreefallApp
@testable import FreefallClient

@MainActor struct GazeLiveTests {
    let display = DisplayGeometry(id: 1, x: 0, y: 0, widthPt: 800, heightPt: 480, scale: 2)
    func frame(_ seq: UInt32, _ time: Double) -> CapturedFrame {
        CapturedFrame(jpeg: Data([1]), seq: seq, ts: time, width: 800, height: 480, display: display, captured: time)
    }

    @Test func delayedEyesStayOnTheirOriginalFrame() throws {
        var stream = LiveGazeIndex(display: display)
        let first = stream.record(frame(1, 1))
        #expect(first)
        let second = stream.record(frame(2, 1.2))
        #expect(second)
        let p = CGPoint(x: 0.26, y: 0.6)
        _ = stream.sample(p, at: 1.01, now: 1.23)
        _ = stream.sample(p, at: 1.07, now: 1.29)
        let sample = stream.sample(p, at: 1.14, now: 1.36)
        let hint = try #require(sample)
        #expect(hint.seq == 1 && hint.historical && hint.x == p.x && hint.y == p.y)
        #expect(stream.sample(nil, at: 1.21, now: 1.37) == nil)
        #expect(stream.sample(p, at: 1.31, now: 1.80) == nil)
        var cropped = frame(3, 1.4)
        cropped.cropped = true
        let invalid = stream.record(cropped)
        #expect(!invalid)
        #expect(stream.sample(p, at: 1.41, now: 1.5) == nil)
    }

    @Test func aJumpCannotStampANewPageWithThePriorLook() {
        var index = LiveGazeIndex(display: display)
        _ = index.record(frame(1, 0.99))
        _ = index.record(frame(2, 1.10))
        let a = CGPoint(x: 0.2, y: 0.5)
        let b = CGPoint(x: 0.8, y: 0.5)
        _ = index.sample(a, at: 1, now: 1.13)
        _ = index.sample(a, at: 1.06, now: 1.19)
        let jump = index.sample(b, at: 1.12, now: 1.25)
        #expect(jump == nil)
        let stable = index.sample(b, at: 1.18, now: 1.31)
        #expect(stable?.seq == 2 && stable?.x == b.x)
    }

    @Test func aLateExposureAfterAHeartbeatStartsANewRunWithoutEndingLive() {
        var index = LiveGazeIndex(display: display)
        var heartbeat = frame(1, 1.20)
        heartbeat.changedRect = []
        heartbeat.captured = 1.0
        _ = index.record(heartbeat)
        let p = CGPoint(x: 0.4, y: 0.5)
        _ = index.sample(p, at: 1.21, now: 1.22)
        _ = index.sample(p, at: 1.23, now: 1.24)
        var delayed = frame(2, 1.25)
        delayed.captured = 1.18
        let stay = index.record(delayed)
        #expect(stay)
        let stale = index.sample(p, at: 1.26, now: 1.27)
        #expect(stale == nil)
        _ = index.record(frame(3, 1.3))
        _ = index.sample(p, at: 1.31, now: 1.32)
        _ = index.sample(p, at: 1.34, now: 1.35)
        let fresh = index.sample(p, at: 1.37, now: 1.38)
        #expect(fresh?.seq == 3)
    }

    @Test func preferenceIsSeparateFromCaptureAndOrdinaryLive() throws {
        let store = UserDefaults(suiteName: "ai.freefall.gazetest." + UUID().uuidString)!
        let state = AppState(store: store)
        #expect(!state.gazeLiveEnabled)
        state.gazeLiveEnabled = true
        let other = AppState(store: store)
        #expect(other.gazeLiveEnabled && !other.gazeController.active)
        #expect(!other.live && !other.gazeLiveRunning && other.session == nil)
        other.setLive(true)
        #expect(!other.live && !other.gazeLiveRunning && !other.listening)
        #expect(!other.gazeLiveStatus.isEmpty)
    }

    @Test func refusesLegacyOrWrongModelBeforeUsingSensors() throws {
        func reply(_ body: String) throws -> LiveState {
            try JSONDecoder().decode(LiveState.self, from: Data(body.utf8))
        }
        #expect(try !reply(#"{"on":true,"provider":"gemini-live:gemini-live-1"}"#).confirmedGaze)
        #expect(try !reply(#"{"on":true,"provider":"gemini-live:gemini-live-1","visual_gaze":true,"dual_gaze":true,"vision_model":"other"}"#).confirmedGaze)
        #expect(try reply(#"{"on":true,"provider":"gemini-live:gemini-live-1","visual_gaze":true,"dual_gaze":true,"vision_model":"deepseek-flash"}"#).confirmedGaze)
        let packet = try JSONEncoder().encode(LiveStart(provider: LiveProviders.appDefault, speak: true))
        #expect(!String(decoding: packet, as: UTF8.self).contains("gaze"))
    }

    @Test func wordTimesUseStreamSeconds() {
        #expect(ReferenceSpeech.reference([("这个", 2, 0.3)]) == 2)
        #expect(ReferenceSpeech.reference([("What's", 1.2, 0.2), ("this?", 1.6, 0.2)]) == 1.6)
        #expect(ReferenceSpeech.reference([("hello", 1, 0.2)]) == nil)
    }
}

extension GazeLiveTests {
    @Test func dualHandshakeUsesOneOwnedSessionAndStopsHintsOnExit() throws {
        var cfg = SessionConfig()
        cfg.captureEnabled = false  // No screen capture, microphone, camera or connection in this fixture.
        cfg.ownerToken = "fixture"
        cfg.mode = .guide
        cfg.gazeLive = true
        cfg.inputTap = false
        cfg.capture.requiredDisplayID = display.id
        let s = ClientSession(config: cfg)
        defer { s.close() }
        s.expectedBrainProof = String(repeating: "a", count: 64)
        var sent: [Envelope] = []
        s.connection.sentTap = { sent.append($0) }
        s.startLive(provider: LiveProviders.appDefault)
        #expect(sent.isEmpty)
        s.handle(Envelope(type: EventType.sessionCreated, ts: 0, data: [
            "session": "test", "owner_proof": .string(s.expectedBrainProof!), "gaze_live": true
        ]))
        #expect(s.supportsGazeLive)
        s.startLive(provider: LiveProviders.appDefault)
        let packet = try #require(sent.last)
        let request = try packet.payload(LiveStart.self)
        #expect(request.vision_model == "deepseek-flash" && request.dual_gaze == true && request.visual_gaze == true)
        #expect(!s.acceptsGaze)
        #expect(s.capabilities.contains("gaze.read_only") && !s.capabilities.contains("ax.query"))
        s.handle(Envelope(type: EventType.liveState, ts: 0.1, data: [
            "on": true, "provider": .string(LiveProviders.appDefault),
            "visual_gaze": true, "dual_gaze": true, "vision_model": "deepseek-flash"
        ]))
        #expect(s.acceptsGaze)
        let point = LiveGazeHint(seq: 2, at: 1, point: .init(x: 0.7, y: 0.3), width: 800, height: 480, historical: false)
        s.reportGaze(point, at: 1)
        #expect(sent.last?.type == "live.gaze")
        s.stopLive()
        s.reportGaze(point, at: 1)
        #expect(sent.last?.type == EventType.liveStop && !s.acceptsGaze)
    }

    @Test func cameraBeforeFirstTimedFrameCannotPoisonSession() {
        var stream = LiveGazeIndex(display: display)
        var first = frame(1, 0.01)
        first.captured = nil
        let ignored = stream.record(first)
        #expect(ignored)
        let accepted = stream.record(frame(2, 1.05))
        #expect(accepted)
        let p = CGPoint(x: 0.6, y: 0.5)
        _ = stream.sample(p, at: 1.06, now: 1.17)
        _ = stream.sample(p, at: 1.12, now: 1.24)
        let hit = stream.sample(p, at: 1.18, now: 1.30)
        #expect(hit?.seq == 2)
    }
}

extension GazeLiveTests {
    @Test func theBrainsOpeningListeningLabelKeepsGazeAliveUntilStop() throws {
        for stop in ["Paused", "Escape"] {
            let mic = OfflineGazeMic()
            let state = AppState(store: UserDefaults(suiteName: "ai.freefall.opening." + UUID().uuidString)!, mic: mic)
            state.keyIsSaved = { _ in true }
            state.provider = "DeepSeek"
            state.model = "deepseek-flash"
            state.speechModel = ""
            state.voiceLocal = false
            state.liveProvider = LiveProviders.appDefault
            state.captureMode = .screen
            state.gazeLiveEnabled = true
            state.live = true
            state.gazeLiveDisplay = display
            state.consent = .init(accepted: Set(state.recipients(includeLive: true)))
            var cfg = SessionConfig()
            state.voiceOn = true
            cfg.speakLive = state.liveVoice
            cfg.ownerToken = "fixture"
            cfg.captureMode = .screen
            cfg.captureEnabled = false
            cfg.blankFrames = false
            try #require(state.configureGaze(&cfg, requiredDisplay: display.id))
            let s = ClientSession(config: cfg)
            state.session = s
            state.status = .connecting
            state.wire(s)
            // Host has no display mapping. The voice path can start after the
            // owned handshake even if no screen or camera frame has arrived.
            if stop == "Paused" {
                state.gazeStream = GazeLive(state, session: s, display: display)
            }
            let proof = String(repeating: "a", count: 64)
            s.expectedBrainProof = proof
            var sent: [Envelope] = []
            s.connection.sentTap = { sent.append($0) }
            s.handle(Envelope(type: EventType.sessionCreated, ts: 0, data: [
                "session": "test", "owner_proof": .string(proof), "gaze_live": true, "voice_local": false
            ]))
            try #require(sent.contains { $0.type == EventType.liveStart })
            let listening = Envelope(type: EventType.labelUpdated, ts: 0.01, data: ["label": "Listening"])
            s.handle(listening)
            try #require(state.gazeLiveRunning && state.session === s && !s.closed)
            s.handle(Envelope(type: EventType.liveState, ts: 0.1, data: [
                "on": true, "provider": .string(LiveProviders.appDefault),
                "visual_gaze": true, "dual_gaze": true, "vision_model": "deepseek-flash"
            ]))
            s.handle(listening)
            #expect(s.acceptsGaze && state.live)
            #expect(state.gazeMicOpen == (stop == "Paused"))
            #expect(mic.opens == (stop == "Paused" ? 1 : 0))
            if stop == "Paused" {
                state.gazeLiveStatus = "Camera on · Read only"
                state.liveDetail = "Reading that area…"
                s.handle(Envelope(type: EventType.liveState, ts: 0.15, data: [
                    "on": true, "provider": .string(LiveProviders.appDefault),
                    "visual_gaze": true, "dual_gaze": true, "vision_model": "deepseek-flash"
                ]))
                #expect(mic.opens == 1)
                #expect(!s.speakLive && !s.capabilities.contains("voice.out"))
                #expect(state.gazeLiveStatus == "Camera on · Read only" && state.liveDetail == "Reading that area…")
                func stage(_ name: String) {
                    s.handle(Envelope(type: EventType.liveGazeStage, ts: 0.2, data: ["stage": .string(name)]))
                }
                stage("waiting")
                #expect(state.overlay.model.state == .thinking)
                stage("ready")
                s.handle(Envelope(type: EventType.liveGazeStage, ts: 0.2, data: [
                    "stage": .string("clarify"), "reason": .string("no_frame")
                ]))
                #expect(state.overlay.model.state == .listening)
                #expect(state.overlay.model.labelText == state.liveDetail)
                #expect(state.liveDetail?.isEmpty == false)
                s.handle(Envelope(type: EventType.liveGazeStage, ts: 0.3, data: [
                    "stage": .string("clarify"), "reason": .string("transcript_pending")
                ]))
                let message = state.overlay.model.labelText
                #expect(message.contains("确认") || message.contains("confirm"))
                #expect(!message.contains("听全") && !message.contains("missed"))
                stage("cancelled")
                #expect(state.overlay.model.labelText != message)
                s.speakLive = false
                stage("timeout")
                #expect(state.overlay.model.labelText == state.liveDetail)
                s.handle(Envelope(type: EventType.labelUpdated, ts: 1, data: ["label": "Paused"]))
            } else {
                s.userInput(.killAll)
            }
            #expect(!state.live && !state.gazeLiveRunning && state.session == nil && s.closed)
        }
    }

    @Test func onlyAnActiveTaskFromTheCurrentSessionBlocksGaze() {
        let state = AppState(store: UserDefaults(suiteName: "ai.freefall.history." + UUID().uuidString)!)
        state.gazeController.readBuiltIn = { [display] in display }
        state.brainSession = "new"
        state.tasks = [TaskRecord(id: "1", run: "old/1", title: "fixture", state: "active",
                                  started: Date(), mode: "background")]
        #expect(state.gazeLiveBlock()?.hasPrefix("Calibrate") == true)
        state.tasks[0].run = "new/1"
        #expect(state.gazeLiveBlock()?.hasPrefix("Finish") == true)
    }

    @Test func aLockImmediatelyEndsGazeWithoutAutoRestarting() {
        let state = AppState(store: UserDefaults(suiteName: "ai.freefall.lock-test." + UUID().uuidString)!)
        var cfg = SessionConfig()
        cfg.gazeLive = true
        cfg.captureEnabled = false
        cfg.capture.requiredDisplayID = display.id
        let s = ClientSession(config: cfg)
        state.session = s
        state.status = .connected
        state.gazeLiveDisplay = display
        state.live = true
        state.wire(s)
        s.screensAsleep = true
        #expect(!state.live && !state.gazeLiveRunning)
        #expect(state.session == nil && s.closed)
        s.screensWoke()
        #expect(state.session == nil && !state.live)
        s.close()
    }
}

extension GazeLiveTests {
    @Test func restoringPreferencesNeverRetargetsAnOrdinaryConnection() {
        let store = UserDefaults(suiteName: "ai.freefall.pref-test." + UUID().uuidString)!
        store.set(true, forKey: "GazeAsk.enabled")
        store.set(true, forKey: "GazeLive.enabled")
        let state = AppState(store: store)
        var cfg = SessionConfig()
        cfg.captureMode = .screen
        cfg.mode = .dryRun
        let ok = state.configureGaze(&cfg, requiredDisplay: nil)
        #expect(ok && cfg.capture.requiredDisplayID == nil)
        #expect(!cfg.gazeLive && cfg.mode == .dryRun)
        cfg.capture.requiredDisplayID = 99  // a host choice survives preference restoration
        let ordinary = state.configureGaze(&cfg, requiredDisplay: nil)
        #expect(ordinary && cfg.capture.requiredDisplayID == 99)
        let explicit = state.configureGaze(&cfg, requiredDisplay: display.id)
        #expect(explicit && cfg.capture.requiredDisplayID == display.id)
        state.gazeLiveDisplay = display
        cfg.ownerToken = "owner-fixture"
        let readOnly = state.configureGaze(&cfg, requiredDisplay: display.id)
        #expect(readOnly && cfg.gazeLive && cfg.mode == .guide && cfg.inputTap && !cfg.driveConsent)
    }
}

extension GazeLiveTests {
    @Test func reconnectingClearsObsoleteGazeConnectionAdvice() {
        let state = AppState(store: UserDefaults(suiteName: "ai.freefall.retry." + UUID().uuidString)!)
        state.gazeLiveEnabled = true
        state.gazeLiveStatus = AppState.gazeReconnectNote
        state.status = .connecting
        state.status = .connected
        #expect(state.gazeLiveStatus.isEmpty)

        // Reconnecting to the normal socket must not hide an actionable failure.
        state.gazeLiveStatus = "Camera unavailable."
        state.status = .connecting
        state.status = .connected
        #expect(state.gazeLiveStatus == "Camera unavailable.")
    }
}

extension GazeLiveTests {
    @Test(arguments: [SecureFieldMask.Hold.focusedUnknown, .webFieldUnknown, .webPageHidden, .webPageTooLarge])
    func uncertainMaskPausesEvidenceWithoutDroppingLive(_ reason: SecureFieldMask.Hold) async throws {
        let state = AppState(store: UserDefaults(suiteName: "ai.freefall.mask." + UUID().uuidString)!)
        state.gazeLiveEnabled = true
        var cfg = SessionConfig()
        cfg.mode = .guide
        cfg.gazeLive = true
        cfg.captureEnabled = false
        cfg.blankFrames = false
        cfg.ownerToken = "fixture"
        cfg.capture.requiredDisplayID = display.id
        let s = ClientSession(config: cfg)
        defer { s.close() }
        s.expectedBrainProof = String(repeating: "a", count: 64)
        var sent: [Envelope] = []
        s.connection.sentTap = { sent.append($0) }
        s.handle(Envelope(type: EventType.sessionCreated, ts: 0, data: [
            "session": "test", "owner_proof": .string(s.expectedBrainProof!), "gaze_live": true
        ]))
        s.startLive(provider: LiveProviders.appDefault)
        s.handle(Envelope(type: EventType.liveState, ts: 0, data: [
            "on": true, "provider": .string(LiveProviders.appDefault),
            "visual_gaze": true, "dual_gaze": true, "vision_model": "deepseek-flash"
        ]))
        try #require(s.acceptsGaze)
        state.session = s
        state.status = .connected
        state.gazeLiveDisplay = display
        state.live = true
        state.wire(s)
        // Signal an open transport without starting a socket or any device.
        let urlSession = URLSession(configuration: .ephemeral)
        defer { urlSession.invalidateAndCancel() }
        s.connection.urlSession(urlSession, webSocketTask: urlSession.webSocketTask(with: cfg.brainURL),
                                didOpenWithProtocol: nil)
        let capture = s.newCapturer()
        s.capturer = capture
        capture.holdReportAfter = 0
        capture.secureFields = { _ in .hold(reason) }
        let mask = capture.maskFields(.screen(front: nil))
        #expect(mask == nil)
        await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        try #require(state.live && state.session === s && !s.closed)
        #expect(s.captureHeld && !s.acceptsGaze && s.acceptsGazeVoice)
        #expect(state.gazeLiveStatus.contains("Voice only"))
        let before = s.connection.sentFrames
        s.sendAudio(Data([0, 0]), seq: 1)
        #expect(s.connection.sentFrames == before + 1)
        #expect(sent.last?.data["gaze_voice_only"] == .bool(true))
        let count = sent.count
        s.reportGaze(nil, at: s.clock.now())
        #expect(sent.count == count)
        #expect(sent.last?.type == EventType.clientState)
        #expect(try sent.last?.payload(ClientState.self).frames_held != nil)
        var stale = frame(2, 0)
        stale.captured = 0
        capture.onFrame(stale)
        await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        #expect(!s.acceptsGaze)
        capture.secureFields = { _ in .mask([]) }
        _ = capture.maskFields(.screen(front: nil))
        capture.onFrame(frame(3, s.clock.now()))
        await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        #expect(s.acceptsGaze && state.live)
        capture.secureFields = { _ in .hold(reason) }
        _ = capture.maskFields(.screen(front: nil))
        await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        #expect(s.gazeMaskPending && !s.acceptsGaze && s.acceptsGazeVoice)
        if reason == .webPageTooLarge {
            capture.secureFields = { _ in .hold(.noAccess) }
            _ = capture.maskFields(.screen(front: nil))
            await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        } else if reason == .webFieldUnknown {
            s.setScreenLocked(true)
        } else {
            s.userStoppedSharing(capture)
        }
        #expect(s.closed && !state.live && !s.acceptsGaze && !s.acceptsGazeVoice)
    }
}

extension GazeLiveTests {
    @Test func permissionsStayOnOrdinarySessionUntilGrantedAndStopWins() async throws {
        for outcome in ["grant", "cancel", "deny", "disconnect", "sleep"] {
            let state = AppState(store: UserDefaults(suiteName: "ai.freefall.access." + UUID().uuidString)!)
            let s = ClientSession(config: SessionConfig())
            defer { s.close() }
            state.gazeLiveEnabled = true
            state.session = s
            state.status = .connected
            state.wire(s)
            var started = false
            var prompts: [AVMediaType] = []
            state.prepareGazeDevices(status: { _ in .notDetermined }, request: { device in
                prompts.append(device)
                #expect(!state.live && state.session === s && !s.config.gazeLive)
                if outcome == "cancel" { state.setLive(false) }
                if outcome == "disconnect" { state.session = nil }
                if outcome == "sleep" { s.screensAsleep = true }
                return outcome != "deny"
            }, ready: { started = true })
            let task = try #require(state.gazeAccessTask)
            await task.value
            #expect(started == (outcome == "grant"))
            #expect(prompts == (outcome == "grant" ? [.video, .audio] : [.video]))
            #expect(state.gazeAccessTask == nil)
            if outcome == "deny" { #expect(state.gazeLiveStatus.contains("camera")) }
        }
    }

    @Test func retryWhileOfflineDoesNotHideTheFirstFailure() {
        let state = AppState(store: UserDefaults(suiteName: "ai.freefall.cause." + UUID().uuidString)!)
        state.gazeLiveEnabled = true
        state.gazeLiveStatus = "Screen sharing paused."
        state.setLive(true)
        #expect(state.gazeLiveStatus == "Screen sharing paused.")
    }
}

extension GazeLiveTests {
    @Test func privateFieldsAndLostPermissionStillEndTheSession() async throws {
        for reason in [SecureFieldMask.Hold.noBounds, .noAccess] {
            let state = AppState(store: UserDefaults(suiteName: "ai.freefall.hold." + UUID().uuidString)!)
            var cfg = SessionConfig()
            cfg.gazeLive = true
            cfg.captureEnabled = false
            let s = ClientSession(config: cfg)
            state.session = s
            state.status = .connected
            state.gazeLiveDisplay = display
            state.live = true
            state.wire(s)
            let capture = s.newCapturer()
            s.capturer = capture
            capture.holdReportAfter = 10
            capture.secureFields = { _ in .hold(reason) }
            _ = capture.maskFields(.screen(front: nil))
            await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
            await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
            #expect(!state.live && state.session == nil && s.closed)
            #expect(!state.gazeLiveStatus.isEmpty)
            s.close()
        }
    }
}


extension GazeLiveTests {
    @Test func ordinaryInputWhileReadingCannotCancelTheReadOnlyShare() {
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.pointer." + UUID().uuidString)!)
        var cfg = SessionConfig()
        cfg.gazeLive = true
        cfg.mode = .guide
        cfg.captureEnabled = false
        cfg.capture.requiredDisplayID = display.id
        let s = ClientSession(config: cfg)
        host.session = s
        host.status = .connected
        host.gazeLiveEnabled = true
        host.gazeLiveDisplay = display
        host.live = true
        host.wire(s)
        s.userInput(.interrupt)
        #expect(host.live && host.session === s && !s.closed)
        s.userInput(.killAll)
        #expect(!host.live && host.session == nil && host.gazeRetryDisplay == nil)
    }

    @Test func manualReconnectDiscardsOnlyObsoleteSharingWarnings() {
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.clear." + UUID().uuidString)!)
        host.gazeLiveEnabled = true
        host.gazeController.readBuiltIn = { [display] in display }
        var cfg = SessionConfig()
        cfg.captureEnabled = false
        let s = ClientSession(config: cfg)
        defer { s.close() }
        host.session = s
        host.status = .connected
        host.wire(s)
        host.gazeLiveStatus = "Live stopped. Check sharing and screen privacy before reconnecting."
        host.gazeStandbyFrame(s)
        #expect(!host.gazeLiveStatus.isEmpty)
        let socket = URLSession(configuration: .ephemeral)
        defer { socket.invalidateAndCancel() }
        s.connection.urlSession(socket, webSocketTask: socket.webSocketTask(with: cfg.brainURL), didOpenWithProtocol: nil)
        s.sendFrame(frame(1, s.clock.now()))
        #expect(host.gazeLiveStatus.isEmpty && !host.live)
        host.gazeLiveStatus = "Camera unavailable."
        s.sendFrame(frame(2, s.clock.now()))
        #expect(host.gazeLiveStatus == "Camera unavailable.")
    }
}

extension GazeLiveTests {
    @Test func homeOnlyRequestsMissingDesktopAccessAndNeverQueuesSensors() {
        let mic = OfflineGazeMic()
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.grants." + UUID().uuidString)!, mic: mic)
        var panes = [String]()
        host.openGazePermission = { panes.append($0) }
        host.gazeLiveEnabled = true
        host.gazeController.readBuiltIn = { [display] in display }
        host.captureMode = .screen
        host.speechModel = ""
        host.voiceLocal = false
        host.consent = .init(accepted: Set(host.recipients(includeLive: true)))
        host.readPermissions = { .init(screenRecording: false, accessibility: false, microphone: .notAsked) }
        host.setHomeLive(false)
        #expect(panes.isEmpty)
        host.setHomeLive(true)
        #expect(panes == ["Privacy_ScreenCapture"])
        host.readPermissions = { .init(screenRecording: true, accessibility: false, microphone: .notAsked) }
        host.setHomeLive(true)
        #expect(panes == ["Privacy_ScreenCapture", "Privacy_Accessibility"])
        #expect(!host.live && !host.gazeStarting && mic.opens == 0)
        host.readPermissions = { .init(screenRecording: true, accessibility: true, microphone: .notAsked) }
        var restored = [UInt32]()
        host.restoreGazeStandby = { id in restored.append(id); host.status = .connecting }
        host.gazeLiveStatus = AppState.gazeCaptureStoppedNote
        host.setHomeLive(true)
        #expect(panes.count == 2 && mic.opens == 0 && !host.live)
        #expect(restored == [display.id] && host.gazeRestart != nil)
        host.setHomeLive(false)
        #expect(!host.gazeStarting && !host.live)
    }

    @Test func previouslyDeniedDeviceGoesToItsOwnPrivacyPane() async throws {
        for device in [AVMediaType.video, .audio] {
            let host = AppState(store: UserDefaults(suiteName: "ai.freefall.device." + UUID().uuidString)!)
            let s = ClientSession(config: SessionConfig())
            defer { s.close() }
            host.session = s
            host.gazeLiveEnabled = true
            var panes = [String]()
            host.openGazePermission = { panes.append($0) }
            host.prepareGazeDevices(status: { $0 == device ? .denied : .authorized },
                                     request: { _ in Issue.record("Do not ask twice"); return false },
                                     ready: { Issue.record("Denied device cannot start") })
            let task = try #require(host.gazeAccessTask)
            await task.value
            #expect(panes == [device == .video ? "Privacy_Camera" : "Privacy_Microphone"])
            #expect(!host.live && !host.gazeStarting)
        }
    }
}

extension GazeLiveTests {
    @Test func reopeningWaitsForTheRestoredDisplayDuringAnOrdinaryMaskHold() async throws {
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.reopen." + UUID().uuidString)!, mic: OfflineGazeMic())
        host.gazeLiveEnabled = true
        host.gazeController.readBuiltIn = { [display] in display }
        host.speechModel = ""
        host.voiceLocal = false
        host.consent = .init(accepted: Set(host.recipients(includeLive: true)))
        host.readPermissions = { .init(screenRecording: true, accessibility: true, microphone: .allowed) }
        var cfg = SessionConfig()
        cfg.captureEnabled = false
        cfg.capture.requiredDisplayID = display.id
        let s = ClientSession(config: cfg)
        defer { s.close() }
        host.session = s
        host.status = .connected
        host.wire(s)
        host.gazeRetryDisplay = display.id
        let capture = s.newCapturer()
        s.capturer = capture
        capture.secureFields = { _ in .hold(.focusedUnknown) }
        _ = capture.maskFields(.screen(front: nil))
        await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        host.setHomeLive(true)
        #expect(host.gazeRestart != nil && !host.live)
        s.heldFrames(.focusedUnknown, since: s.clock.now())
        #expect(host.gazeRestart != nil && !host.live)
        let socket = URLSession(configuration: .ephemeral)
        defer { socket.invalidateAndCancel() }
        s.connection.urlSession(socket, webSocketTask: socket.webSocketTask(with: cfg.brainURL), didOpenWithProtocol: nil)
        capture.secureFields = { _ in .mask([]) }
        _ = capture.maskFields(.screen(front: nil))
        capture.onFrame(frame(1, s.clock.now()))
        for _ in 0..<2 { await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } } }
        #expect(host.gazeRestart == nil && !host.live && host.gazeLiveStatus.contains("Calibrate"))
    }
}

extension GazeLiveTests {
    @Test func explicitStopIsNotReportedAsAPrivacyError() {
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.pointer." + UUID().uuidString)!)
        var cfg = SessionConfig()
        cfg.gazeLive = true
        cfg.mode = .guide
        cfg.captureEnabled = false
        cfg.capture.requiredDisplayID = display.id
        let s = ClientSession(config: cfg)
        host.session = s
        host.status = .connected
        host.gazeLiveEnabled = true
        host.gazeLiveDisplay = display
        host.live = true
        host.wire(s)
        s.userStop()
        #expect(!host.live && host.session == nil && host.gazeRetryDisplay == nil)
        #expect(host.gazeLiveStatus != AppState.gazeCaptureStoppedNote)
    }
}

extension GazeLiveTests {
    @Test func streamInterruptionKeepsVoiceButExplicitStopRevokesIt() async {
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.pointer." + UUID().uuidString)!)
        var cfg = SessionConfig()
        cfg.gazeLive = true
        cfg.mode = .guide
        cfg.captureEnabled = false
        cfg.capture.requiredDisplayID = display.id
        let s = ClientSession(config: cfg)
        host.session = s
        host.status = .connected
        host.gazeLiveEnabled = true
        host.gazeLiveDisplay = display
        host.live = true
        host.wire(s)
        s.canRestoreScreen = { $0 == 1 }
        let stream = s.newCapturer()
        s.capturer = stream
        stream.streamStopped(NSError(domain: SCStreamError.errorDomain, code: -3805))
        await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        #expect(host.live && host.session === s && s.gazeMaskPending && s.captureHeld)
        #expect(s.captureRestart != nil)
        stream.streamStopped(NSError(domain: SCStreamError.errorDomain, code: -3817))
        await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        #expect(!host.live && host.session == nil && s.closed && s.captureRestart == nil)
        #expect(s.sharingStoppedByUser)
    }
}

extension GazeLiveTests {
    // Recorded relative timing. Coordinates and movement between exposures are fixtures.
    @Test func frame192ContinuityIsNotANewObservation() throws {
        let start = 48.91047395833333
        let point = CGPoint(x: 0.31, y: 0.91)
        var index = LiveGazeIndex(display: display)
        var screen = frame(192, start - 0.244)
        screen.changedRect = []
        _ = index.record(screen)
        for delta in [0.203, 0.136] {
            _ = index.read(point, at: start - delta, now: start - delta + 0.147)
        }
        let anchor = try #require(index.read(point, at: start - 0.069, now: start + 0.078).hint)
        #expect(anchor.seq == 192 && anchor.x == 0.31 && anchor.y == 0.91)

        var reading = index
        let movement = CGPoint(x: 0.33, y: 0.90)
        let gap = reading.read(movement, at: start - 0.002, now: start + 0.145)
        let wire = try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode(gap)) as? [String: Any])
        #expect(gap.hint == nil && wire["lost"] as? Bool == true)
        let same = try #require(wire["same"] as? [String: Any])
        #expect(same["seq"] as? Int == 192 && same["eye"] as? Double == anchor.at)
        #expect(wire["x"] == nil && wire["y"] == nil)
        let expired = reading.read(point, at: start + 0.115, now: start + 0.152)
        guard case .lost = expired else { Issue.record("A gap renewed expired evidence"); return }

        for other in [nil, CGPoint(x: 0.85, y: 0.15), CGPoint(x: 2, y: 1)] {
            var copy = index
            guard case .lost = copy.read(other, at: start - 0.002, now: start + 0.145)
            else { Issue.record("Loss or movement was treated as continuity"); return }
        }
        var reset = index
        _ = reset.record(frame(193, start - 0.30))
        guard case .lost = reset.read(point, at: start - 0.002, now: start + 0.145)
        else { Issue.record("Invalid mapping retained evidence"); return }
        _ = index.record(frame(193, start - 0.050))
        let next = index.read(point, at: start - 0.002, now: start + 0.145)
        #expect(next.hint?.seq == 193)
    }
}

extension GazeLiveTests {
    @Test func referenceClockDoesNotMistakeTimeOrDiscourseForPointing() {
        #expect(ReferenceSpeech.reference([("刚才", 1, 0.5)]) == nil)
        #expect(ReferenceSpeech.reference([("这个", 2, 0.4), ("刚才", 3, 0.3)]) == 2)
    }
}

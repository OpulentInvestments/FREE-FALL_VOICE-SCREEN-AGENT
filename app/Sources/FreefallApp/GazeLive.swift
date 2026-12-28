import AppKit
import AVFoundation
import FreefallClient
import FreefallCore
import FreefallGaze
import Speech

/// Owns no microphone, screen capture or network connection. All callbacks
/// are scoped to this particular Live session, including permission replies.
@MainActor final class GazeLive {
    weak var host: AppState?
    weak var session: ClientSession?
    private var index: LiveGazeIndex
    private var camera: GazeCamera?
    private var speech: ReferenceSpeech?
    private let elements = GazeElements()
    private var started = false
    private var received = false
    private var watchdog: Timer?
    private var lastFrame = 0.0

    init(_ host: AppState, session: ClientSession, display: DisplayGeometry) {
        self.host = host
        self.session = session
        self.index = LiveGazeIndex(display: display)
    }

    private var active: Bool {
        guard let host, let session else { return false }
        return host.session === session && host.live && host.gazeStream === self && session.acceptsGaze
    }

    private var minimumSampleTime = -Double.infinity
    private var waitingForMask = false

    func pauseForMask() {
        waitingForMask = true
        index = LiveGazeIndex(display: index.display)
        speech?.stop()
        elements.reset()
    }

    func record(_ frame: CapturedFrame) {
        guard index.record(frame) else {
            host?.failGazeLive("Screen changed. Gaze Live stopped.")
            return
        }
        if waitingForMask {
            waitingForMask = false
            minimumSampleTime = frame.captured ?? frame.ts
            lastFrame = session?.clock.now() ?? frame.ts
            host?.gazeLiveStatus = received ? "Camera on · Read only" : "Waiting for the camera…"
        }
        host?.gazeReview.screenFrame(frame.seq)
        if active {
            elements.observe(frame) { [weak self] seq, boxes in
                guard let self, self.active, !self.waitingForMask else { return }
                self.session?.sendGazeElements(seq: seq, boxes: boxes)
            }
        }
        startIfReady()
    }

    func startIfReady() {
        guard active, !started, let host, let session, session.sharedDisplayID == index.display.id else { return }
        started = true
        guard AVCaptureDevice.authorizationStatus(for: .video) == .authorized,
              AVCaptureDevice.authorizationStatus(for: .audio) == .authorized else {
            host.failGazeLive("Check camera and microphone permissions in Settings → Gaze.")
            return
        }
        // Reuse the Live PCM from its first packet, even while the camera warms up.
        let locale = Locale(identifier: host.gazeController.chinese ? "zh-CN" : "en-US")
        if SFSpeechRecognizer.authorizationStatus() == .authorized, AppleOnDeviceSpeech().supportsOnDevice(locale) {
            let recognizer = ReferenceSpeech(locale: locale)
            speech = recognizer
            recognizer.onWords = { [weak self] words in
                guard let self, self.active, !self.waitingForMask else { return }
                self.session?.sendGazeWords(words)
            }
            recognizer.onStatus = { [weak self] status in
                guard let self, self.active, !self.waitingForMask else { return }
                self.session?.reportGazeTiming(status)
            }
            session.useGazeWordTiming()
        }
        openCamera()
    }

    private func openCamera() {
        guard let session, let host else { return }
        guard host.gazeController.builtIn == index.display, host.gazeController.isCalibrated,
              let profile = host.gazeController.profile else {
            host.failGazeLive("Calibrate the built-in display in Settings → Gaze.")
            return
        }
        let device = GazeCamera(clock: session.clock)
        camera = device
        lastFrame = session.clock.now()
        watchdog = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] timer in
            MainActor.assumeIsolated {
                guard let self, let session = self.session else { timer.invalidate(); return }
                guard self.active else { return }
                if session.clock.now() - self.lastFrame > 6 {
                    self.host?.failGazeLive("Camera frames stopped. Check camera access and restart Live.")
                }
            }
        }
        host.gazeLiveStatus = "Waiting for the first camera frame…"
        device.start(receive: { [weak self] features, time in
            guard let self, self.active, let session = self.session else { return }
            let point = features.flatMap { profile.fit.predict($0) }.map { profile.trim?.apply($0) ?? $0 }
            self.observe(point, time: time, now: session.clock.now())
        }, unavailable: { [weak self] in self?.host?.failGazeLive("Camera unavailable. Check Settings → Gaze.") })
    }

    private func observe(_ point: CGPoint?, time: Double, now: Double) {
        guard let host, let session else { return }
        guard time >= minimumSampleTime else { return }
        lastFrame = now
        if !received {
            received = true
            host.gazeLiveStatus = "Camera on · Read only"
        }
        let sample = index.read(point, at: time, now: now)
        session.reportGaze(sample)
        host.gazeReview.sample(point, hint: sample.hint, at: time, now: now)
    }

    func audio(_ pcm: Data, at time: Double) {
        if active && !waitingForMask && time >= minimumSampleTime { speech?.feed(pcm, at: time) }
    }

    func stop() {
        watchdog?.invalidate()
        watchdog = nil
        camera?.stop()
        camera = nil
        speech?.stop()
        speech = nil
        elements.reset()
        session = nil
        host = nil
    }
}

extension AppState {
    // Only a deliberate click may request system access. Returning from
    // Settings must never start a sensor or resume a disconnected Live turn.
    @MainActor func setHomeLive(_ on: Bool) {
        if on && gazeLiveEnabled && !live && !gazeStarting && !firstLook && !quietSessions &&
            !listening && !voiceKeptLocal && !voiceStaysLocal && captureMode == .screen &&
            !gazeController.active && disclosureAccepted && session?.screenUnavailable != true {
            let access = currentPermissions()
            if !access.screenRecordingWorks {
                gazeLiveStatus = "Allow Screen Recording for Freefall, then start Live again."
                openGazePermission("Privacy_ScreenCapture")
                return
            }
            if !access.accessibility {
                gazeLiveStatus = "Allow Accessibility so Freefall can hide password fields, then start Live again."
                openGazePermission("Privacy_Accessibility")
                return
            }
            // A deliberate Live click is also the retry after a disconnected
            // session. Never infer this request from permission or wake events.
            if session == nil && gazeRetryDisplay == nil && !hasGazeConflict && autoStartBrain {
                gazeRetryDisplay = gazeController.builtIn?.id
            }
        }
        setLive(on)
    }

    @MainActor func gazeLiveBlock() -> String? {
        guard !quietSessions, !firstLook, forcedMode == nil, !listening, pendingText.isEmpty, !hasGazeConflict,
              !gazeController.active else { return "Finish the current task or calibration first." }
        guard gazeController.builtIn != nil else { return "Open the built-in display to use gaze." }
        guard gazeController.isCalibrated else { return "Calibrate the built-in display in Settings → Gaze first." }
        guard liveProvider == LiveProviders.appDefault, provider == "DeepSeek", model == "deepseek-flash",
              brainBaseURL(vendor: "deepseek") == nil, brainBaseURL(vendor: "gemini") == nil else {
            return "Choose Gemini Live 1 and DeepSeek Flash with their default endpoints."
        }
        guard autoStartBrain else { return "Enable automatic startup in Settings → Models." }
        guard let s = session, status == .connected else { return Self.gazeReconnectNote }
        guard s.supportsGazeLive else { return "The connected local brain does not support Gaze Live." }
        guard captureMode == .screen, s.config.captureMode == .screen, s.config.targetApp == nil,
              s.config.captureEnabled, !s.config.blankFrames, !s.captureHeld, !s.stopped,
              let builtIn = gazeController.builtIn, s.sharedDisplayID == builtIn.id else {
            return "Share the built-in display and resume sharing first. Check Settings → Gaze."
        }
        let p = currentPermissions()
        guard p.screenRecordingWorks && p.accessibility else { return "Review screen and masking access in Settings → Gaze." }
        guard keyIsSaved("DEEPSEEK_API_KEY"), keyIsSaved("GEMINI_API_KEY") else { return "Add Gemini and DeepSeek keys in Settings." }
        return nil
    }

    func cancelGazeAccess() {
        guard let task = gazeAccessTask else { return }
        task.cancel()
        gazeAccessTask = nil
        gazeLiveStatus = ""
    }

    // A permission sheet can interrupt the secure-field check for several
    // seconds. Keep the ordinary socket until permissions have settled.
    @MainActor func prepareGazeDevices(
        status: @escaping (AVMediaType) -> AVAuthorizationStatus = { AVCaptureDevice.authorizationStatus(for: $0) },
        request: @escaping (AVMediaType) async -> Bool = { await AVCaptureDevice.requestAccess(for: $0) },
        offerTiming: Bool = false,
        ready: @escaping @MainActor () -> Void
    ) {
        guard let s = session, gazeLiveEnabled, gazeAccessTask == nil else { return }
        let needed = [AVMediaType.video, .audio].filter { status($0) != .authorized }
        let locale = Locale(identifier: gazeController.chinese ? "zh-CN" : "en-US")
        let ask = offerTiming && SFSpeechRecognizer.authorizationStatus() == .notDetermined
            && AppleOnDeviceSpeech().supportsOnDevice(locale)
        if needed.isEmpty && !ask { ready(); return }
        gazeAccessTask = Task { @MainActor [weak self, weak s] in
            guard let self, let s, !Task.isCancelled else { return }
            defer { if !Task.isCancelled { self.gazeAccessTask = nil } }
            for device in needed {
                let name = device == .video ? "camera" : "microphone"
                self.gazeLiveStatus = "Waiting for " + name + " permission…"
                let before = status(device)
                var allowed = before == .authorized
                if before == .notDetermined { allowed = await request(device) }
                guard !Task.isCancelled, self.session === s, self.gazeLiveEnabled else { return }
                guard allowed else {
                    self.gazeLiveStatus = "Allow " + name + " access for Freefall in System Settings, then start Live again."
                    if before == .denied {
                        self.openGazePermission(device == .video ? "Privacy_Camera" : "Privacy_Microphone")
                    }
                    return
                }
                // The permission sheet may still cover the display for a frame.
                for _ in 0..<15 {
                    guard s.captureHeld, !s.stopped, !Task.isCancelled else { break }
                    try? await Task.sleep(nanoseconds: 100_000_000)
                }
                guard !Task.isCancelled else { return }
                guard self.session === s, self.status == .connected, !s.stopped, !s.captureHeld else {
                    self.gazeLiveStatus = "Check screen sharing before restarting Live."
                    return
                }
            }
            if ask {
                self.gazeLiveStatus = "Optional on-device speech timing…"
                _ = await AppleOnDeviceSpeech().authorize()
                guard !Task.isCancelled, self.session === s, self.gazeLiveEnabled else { return }
                for _ in 0..<15 {
                    guard s.captureHeld, !s.stopped, !Task.isCancelled else { break }
                    try? await Task.sleep(nanoseconds: 100_000_000)
                }
                guard !Task.isCancelled, self.session === s, self.gazeLiveEnabled else { return }
            }
            self.gazeAccessTask = nil
            self.gazeLiveStatus = ""
            ready()
        }
    }

    @MainActor func beginGazeLive() {
        guard gazeLiveEnabled, !live, !voiceKeptLocal, !voiceStaysLocal,
              consent.covers(recipients(includeLive: true)) else { return }
        if let reason = gazeLiveBlock() { gazeLiveStatus = reason; return }
        guard let d = gazeController.builtIn, let url = BrainLaunch.sessionURL(brainURL),
              brain.ownerConnection(for: url) != nil else {
            gazeLiveStatus = "Freefall needs its own local brain."
            return
        }
        gazeLiveStatus = "Connecting Gemini Live and DeepSeek…"
        gazeLiveDisplay = d
        live = true
        liveDetail = "Starting read-only Live"
        // Session mode is immutable. Replace the socket on the same owned
        // service. No change to the user's saved Drive or sharing settings.
        openSession(at: url, requiredDisplay: d.id)
        guard live, let session, session.config.gazeLive else { return }
        let stream = GazeLive(self, session: session, display: d)
        gazeStream = stream
        DispatchQueue.main.asyncAfter(deadline: .now() + 25) { [weak self, weak stream] in
            guard let self, let stream, self.gazeStream === stream, !self.gazeMicOpen else { return }
            self.failGazeLive("Live startup timed out. Check the shared display, camera and model access.")
        }
    }

    func failGazeLive(_ message: String) {
        guard gazeLiveRunning else { return }
        gazeLiveStatus = message
        endLive(notify: true)
    }

    func gazeStage(_ event: LiveGazeStage) {
        guard gazeLiveRunning else { return }
        let chinese = MainActor.assumeIsolated { gazeController.chinese }
        if let note = ClientSession.gazePhrase(event, chinese: chinese, paused: session?.gazeMaskPending == true) {
            liveDetail = note
            overlay.model.liveStatus(note, reading: ["matching", "reading", "waiting"].contains(event.stage))
            return
        }
        switch event.stage {
        case "caption":
            overlay.model.endLiveCaption()
            liveDetail = chinese ? "已显示文字回答" : "Answer shown on screen"
        case "result":
            guard let answer = event.answer, !answer.isEmpty, session?.captureHeld == false else { return }
            liveDetail = chinese ? "已识图" : "Visual answer"
            overlay.model.visualCaption(String(answer.prefix(400)))
        case "ready":
            overlay.model.set(state: .listening)
            liveDetail = "Answering…"
        case "talk", "cancelled":
            liveDetail = chinese ? "正在听" : "Listening"
            overlay.model.set(state: .listening)
        default: break
        }
    }
}

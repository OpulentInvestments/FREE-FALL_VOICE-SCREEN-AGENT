import AppKit
import FreefallClient
import FreefallCore

// Connect the Live lifecycle to Freefall's existing session. All camera
// and audio callbacks belong to one session, never to a saved preference.
extension AppState {
    func cancelGazeCalibration() {
        guard gazeLiveEnabled else { return }
        MainActor.assumeIsolated { gazeController.interrupted() }
    }

    static let gazeCaptureStoppedNote = "Live stopped. Check sharing and screen privacy before reconnecting."

    func wireGaze(_ s: ClientSession) {
        s.events.gazeReview = { [weak self, weak s] event in
            guard let self, let s, self.session === s, self.gazeLiveRunning else { return }
            MainActor.assumeIsolated { self.gazeReview.receive(event) }
        }
        s.events.gazeStage = { [weak self, weak s] stage in
            guard let self, let s, self.session === s, s.acceptsGazeVoice else { return }
            self.gazeStage(stage)
        }
        let forward = s.events.frame
        s.events.frame = { [weak self, weak s] frame in
            forward(frame)
            guard let self, let s, self.session === s else { return }
            MainActor.assumeIsolated {
                if s.config.gazeLive { self.gazeStream?.record(frame) }
                else {
                    self.gazeStandbyFrame(s)
                }
            }
        }
        s.events.gazeMaskPaused = { [weak self, weak s] in
            guard let self, let s, self.session === s, self.gazeLiveRunning else { return }
            self.gazeLiveStatus = "Voice only · Screen paused for privacy. Keep talking."
            MainActor.assumeIsolated {
                self.gazeReview.screenPaused()
                self.gazeStream?.pauseForMask()
            }
            if s.acceptsGazeVoice && !self.gazeMicOpen && self.gazeStream != nil {
                _ = self.startGazeMicrophone()
            }
        }
        let invalidate = s.events.captureInvalidated
        s.events.captureInvalidated = { [weak self, weak s] in
            invalidate()
            guard let self, let s, self.session === s else { return }
            if !s.waitingForSafeGazeFrame { self.gazeRestart = nil }
            if s.config.gazeLive && self.gazeLiveRunning {
                if s.sharingStoppedByUser {
                    self.gazeLiveStatus = "Screen sharing stopped. Reconnect to share again."
                } else if s.screenUnavailable {
                    self.gazeLiveStatus = "Live stopped while the screen was locked or asleep."
                } else if s.stopped {
                    self.gazeLiveStatus = ""
                } else {
                    self.gazeLiveStatus = Self.gazeCaptureStoppedNote
                }
                self.endLive(notify: false)
            }
            self.cancelGazeCalibration()
        }
    }

    var hasGazeConflict: Bool {
        TaskBook.activeIndex(session: brainSession, in: tasks) != nil
    }

    var gazeNeedsBuiltIn: Bool {
        guard captureMode == .screen, let id = session?.sharedDisplayID else { return false }
        return CGDisplayIsBuiltin(id) <= 0
    }

    // A stopped session still has a connected socket. Only an explicit
    // user action may replace it. Never unpause or replay the previous task.
    var gazeStopped: Bool {
        status == .connected && (session?.stopped == true || session?.sharingStoppedByUser == true)
    }

    @MainActor func shareBuiltInForGaze() {
        let calibration = gazeController
        guard gazeLiveEnabled, !gazeStarting, !live, !calibration.active, !wantsLive, !listening, !hasGazeConflict, pendingText.isEmpty,
              status == .connected, captureMode == .screen, let session,
              session.config.captureMode == .screen, session.config.targetApp == nil,
              session.config.captureEnabled, !session.config.blankFrames, session.canRequestScreenShare,
              gazeNeedsBuiltIn || gazeStopped, let screen = calibration.builtIn else { return }
        calibration.cancel()
        // User explicitly chose the built-in screen. Replace the sharing
        // session rather than starting a second capture stream.
        connect(requiredDisplay: screen.id)
    }
}

// Host integration. An ordinary connection must preserve the user's screen
// choice, input policy, native voice and disclosure behavior.
extension AppState {
    func configureGaze(_ cfg: inout SessionConfig, requiredDisplay: UInt32?) -> Bool {
        if cfg.captureMode == .screen, let requiredDisplay {
            cfg.capture.requiredDisplayID = requiredDisplay
        }
        if let display = gazeLiveDisplay {
            guard requiredDisplay == display.id, cfg.ownerToken != nil,
                  captureMode == .screen, cfg.captureMode == .screen else {
                failGazeLive("Session changed. Start Gaze Live again.")
                return false
            }
            cfg.gazeLive = true
            cfg.mode = .guide
            cfg.driveConsent = false
            // Guide ignores ordinary input. Preserve the host’s double-Esc stop tap.
            cfg.capture.maxFPS = 8
            cfg.capture.heartbeat = 0.125
        }
        return true
    }

    func gazeConnected(_ s: ClientSession) {
        guard s.config.gazeLive, gazeLiveRunning, live, s.supportsGazeLive,
            !voiceKeptLocal, !voiceStaysLocal, consent.covers(recipients(includeLive: true)) else {
            failGazeLive("The local brain did not confirm Gaze Live. Camera off.")
            return
        }
        s.startLive(provider: LiveProviders.appDefault)
    }

    func updateGazeLive(_ state: LiveState, session s: ClientSession) {
        guard gazeLiveRunning else { return }
        guard session === s, live else { return }
        guard state.confirmedGaze, s.acceptsGazeVoice else {
            failGazeLive(state.error ?? "Gaze Live stopped.")
            return
        }
        // A repeated "on" is an acknowledgement, not a new turn. Do not
        // reset current reading or camera feedback on a duplicate packet.
        guard !gazeMicOpen else { return }
        MainActor.assumeIsolated { gazeReview.attach(s) }
        // Start listening on the confirmed, owned Live connection. Waiting for
        // the first camera callback would drop the beginning of the question.
        if gazeStream != nil && !startGazeMicrophone() { return }
        if s.gazeMaskPending { return }
        liveDetail = "Listening"
        gazeLiveStatus = "Waiting for the shared display…"
        MainActor.assumeIsolated { gazeStream?.startIfReady() }
    }

    func startGazeMicrophone() -> Bool {
        guard gazeLiveRunning, live, let session, session.acceptsGazeVoice, !gazeMicOpen else { return false }
        mic.deviceID = chosenMicrophone
        beginAudioCapture(requiresLive: true)
        do { try mic.start() } catch {
            failGazeLive("Microphone unavailable. Check your input device and microphone permission.")
            return false
        }
        gazeMicOpen = true
        overlay.model.set(state: .listening)
        return true
    }

    func closeGazeSession(_ previous: DisplayGeometry, restore: Bool) {
        guard let s = session, s.config.gazeLive else { return }
        let reusable = !s.stopped && !s.sharingStoppedByUser && !s.screenUnavailable
            && captureMode == .screen && s.config.capture.requiredDisplayID == previous.id
            && (s.sharedDisplayID == nil || s.sharedDisplayID == previous.id)
        // Remember only the display, never pixels, permissions or an intent
        // to start the microphone. A hard stop cannot auto-resume sharing.
        gazeRetryDisplay = reusable ? previous.id : nil
        let reconnect = restore && reusable && status == .connected && disclosureAccepted
            && (!s.captureHeld || s.gazeMaskPending)
        session = nil
        s.close()
        if status == .connected || status == .connecting { status = .off }
        if reconnect { restoreGazeStandby(previous.id) }
    }

    func resumeGazeOnRequest() -> Bool {
        guard let id = gazeRetryDisplay, captureMode == .screen, autoStartBrain,
              !firstLook, !quietSessions, !listening, !wantsLive, forcedMode == nil,
              !voiceKeptLocal, !voiceStaysLocal, disclosureAccepted,
              MainActor.assumeIsolated({ gazeController.builtIn?.id == id && !gazeController.active })
        else { return false }
        if status == .connected {
            guard let s = session, s.config.capture.requiredDisplayID == id, !s.stopped,
                  (!s.captureHeld || s.waitingForSafeGazeFrame), s.sharedDisplayID == nil else { return false }
        } else if status != .connecting {
            restoreGazeStandby(id)
            guard status == .connecting || status == .connected else { return false }
        }
        let request = UUID()
        gazeRestart = request
        gazeLiveStatus = "Reconnecting to the built-in display…"
        DispatchQueue.main.asyncAfter(deadline: .now() + 8) { [weak self] in
            guard let self, self.gazeRestart == request else { return }
            self.gazeRestart = nil
            self.gazeLiveStatus = "No fresh frame. Check sharing in Settings → Gaze."
        }
        return true
    }

    func gazeStandbyFrame(_ s: ClientSession) {
        guard session === s, status == .connected, !s.stopped, !s.config.gazeLive,
              !s.captureHeld, let id = s.sharedDisplayID else { return }
        // A manual reconnect does not always have a queued Live request.
        // Only a new safe frame from the intended display clears the old warning.
        if gazeLiveEnabled, gazeLiveStatus == Self.gazeCaptureStoppedNote,
           MainActor.assumeIsolated({ gazeController.builtIn?.id == id }) {
            gazeLiveStatus = ""
        }
        guard gazeRetryDisplay == id else { return }
        gazeRetryDisplay = nil
        guard let request = gazeRestart else { return }
        DispatchQueue.main.async { [weak self, weak s] in
            guard let self, self.gazeRestart == request else { return }
            self.gazeRestart = nil
            guard let s, self.session === s, self.status == .connected, self.gazeLiveEnabled,
                  !self.live, !s.stopped, !s.captureHeld, s.sharedDisplayID == id else { return }
            self.setLive(true)
        }
    }
}

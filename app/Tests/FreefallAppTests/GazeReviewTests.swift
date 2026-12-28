import AppKit
import FreefallCore
import Testing
@testable import FreefallApp
@testable import FreefallClient

@MainActor struct GazeReviewTests {
    func event(_ json: String) throws -> GazeReviewEvent {
        try JSONDecoder().decode(GazeReviewEvent.self, from: Data(json.utf8))
    }

    @Test func visualSelectionTracesPreserveStageAndDoNotCountAsUploads() throws {
        var row = GazeReviewTurn(turn: 7)
        row.merge(try event(#"{"token":42,"turn":7,"stage":"matching"}"#))
        for name in ["frame_gap", "bound_preview", "bound"] {
            row.merge(try event(#"{"token":42,"turn":7,"stage":"\#(name)"}"#))
            #expect(row.stage == "matching" && row.pending && !row.visual)
            #expect(row.trace.last?.contains("本轮中断") == false)
        }
        #expect(row.trace.count == 4)
    }

    @Test func optInFreezeAndRevoke() throws {
        let store = GazeReview()
        let failure = try event(#"{"token":42,"turn":1,"stage":"clarify","reason":"no_frame","question":"这是啥","onset":2.5}"#)
        store.receive(failure)
        #expect(store.rows.isEmpty)
        store.enable(token: 42)
        store.receive(failure)
        #expect(store.rows.count == 1 && store.rows.first?.pictures.isEmpty == true)
        store.pin(store.rows[0].id)
        store.receive(try event(#"{"token":42,"turn":2,"stage":"matching","question":"What is this?"}"#))
        #expect(store.rows.count == 2 && store.current?.question == "这是啥")
        store.receive(try event(#"{"token":42,"turn":1,"stage":"ready","answer":"wrong"}"#))
        #expect(store.current?.answer == nil)
        store.follow()
        #expect(store.current?.turn == 2)
        store.disable()
        store.clear()
        store.receive(failure)
        #expect(store.rows.isEmpty && !store.enabled)
    }

    @Test func archiveChecksTTLAndErasure() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let archive = GazeReviewArchive(folder: folder)
        var row = GazeReviewTurn(turn: 5)
        row.question = "这是啥"
        try archive.save(row)
        #expect(try archive.read(now: row.date)[0].question == row.question)
        #expect(try archive.read(now: row.date.addingTimeInterval(7*86400)).isEmpty)
        try archive.save(row)
        try archive.clear()
        #expect(try archive.read(now: row.date).isEmpty)
    }

    @Test func normalCloseCanRepeatRegardlessOfAsk() {
        for ask in [true, false] {
            let host = AppState(store: UserDefaults(suiteName: "ai.freefall.retry." + UUID().uuidString)!)
            host.defaults.set(ask, forKey: "GazeAsk.enabled")
            host.gazeLiveEnabled = true
            host.consent = .init(accepted: Set(host.recipients(includeLive: true)))
            let display = DisplayGeometry(id: 7, x: 0, y: 0, widthPt: 800, heightPt: 480, scale: 2)
            var restores = [UInt32]()
            host.restoreGazeStandby = { restores.append($0) }
            for _ in 0..<3 {
                var cfg = SessionConfig()
                cfg.gazeLive = true
                cfg.capture.requiredDisplayID = display.id
                cfg.captureEnabled = false
                let s = ClientSession(config: cfg)
                host.session = s
                host.wire(s)
                host.gazeLiveDisplay = display
                host.status = .connected
                host.live = true
                host.setLive(false) // home switch, even before the first shared frame
                #expect(!host.live && !host.gazeLiveRunning && s.closed && host.gazeLiveStatus.isEmpty)
                #expect(!host.gazeController.active && host.gazeLiveEnabled)
            }
            #expect(restores == [7,7,7])
        }
    }
}

extension GazeReviewTests {
    @Test func ownerSocketHandshakeAndExactLocalImage() throws {
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.review." + UUID().uuidString)!)
        var cfg = SessionConfig()
        cfg.mode = .guide
        cfg.gazeLive = true
        cfg.captureEnabled = false
        cfg.blankFrames = false
        cfg.ownerToken = "fixture"
        cfg.capture.requiredDisplayID = 7
        let s = ClientSession(config: cfg)
        defer { s.close() }
        s.expectedBrainProof = String(repeating: "a", count: 64)
        var sent: [Envelope] = []
        s.connection.sentTap = { sent.append($0) }
        s.handle(Envelope(type: EventType.sessionCreated, ts: 0, data: [
            "session": "test", "owner_proof": .string(s.expectedBrainProof!), "gaze_live": true
        ]))
        s.startLive(provider: LiveProviders.appDefault)
        host.session = s
        host.status = .connected
        host.live = true
        host.gazeLiveDisplay = DisplayGeometry(id: 7, x: 0, y: 0, widthPt: 800, heightPt: 480, scale: 2)
        host.wire(s)
        s.handle(Envelope(type: EventType.liveState, ts: 0.1, data: [
            "on": true, "provider": .string(LiveProviders.appDefault),
            "visual_gaze": true, "dual_gaze": true, "vision_model": "deepseek-flash"
        ]))
        #expect(!sent.contains { $0.data["review"] != nil })
        host.gazeReview.enable(token: 123)
        #expect(sent.last?.data["review"] == .number(123))
        s.handle(Envelope(type: "live.gaze_review", ts: 1, data: [
            "token": 123, "turn": 0, "stage": "attached"
        ]))
        #expect(host.gazeReview.status.contains("已连接"))
        let packet = Envelope(type: "live.gaze_review", ts: 2, data: [
            "token": 123, "turn": 1, "stage": "request", "question": "这是啥", "word": 1.03, "onset": 1.01,
            "pictures": [["seq": 3, "width": 100, "height": 52, "screen": 1, "eye": 1.02, "x": 0.2, "y": 0.4,
                          "basis": "capture", "historical": false, "cx": 0.5, "cy": 0.5, "radius": 0.2, "jpeg": "AQI="]]
        ])
        s.handle(packet)
        let picture = try #require(host.gazeReview.current?.pictures.first)
        #expect(picture.jpeg == Data([1, 2]) && picture.seq == 3)
        host.gazeReview.clear()
        s.handle(packet)
        #expect(host.gazeReview.current == nil)
        host.gazeReview.disable()
        #expect(sent.last?.data["review"] == .number(0))
    }

    @Test func reopeningFromHomeUsesFreshStandbyAndHonorsCancel() async throws {
        let host = AppState(store: UserDefaults(suiteName: "ai.freefall.restart." + UUID().uuidString)!)
        let display = DisplayGeometry(id: 7, x: 0, y: 0, widthPt: 800, heightPt: 480, scale: 2)
        host.gazeController.readBuiltIn = { display }
        host.gazeLiveEnabled = true
        host.voiceLocal = false
        host.consent = .init(accepted: Set(host.recipients(includeLive: true)))
        var cfg = SessionConfig()
        cfg.gazeLive = true
        cfg.capture.requiredDisplayID = display.id
        cfg.captureEnabled = false
        let old = ClientSession(config: cfg)
        host.session = old
        host.status = .connected
        host.gazeLiveDisplay = display
        host.live = true
        host.wire(old)
        old.events.captureInvalidated()
        try #require(host.status == .off && !host.gazeLiveStatus.isEmpty && !host.live)
        var restores = [UInt32]()
        host.restoreGazeStandby = { id in restores.append(id); host.status = .connecting }
        host.setLive(true)
        try #require(host.gazeRestart != nil && restores == [display.id] && !host.gazeController.active)
        host.setLive(false)
        #expect(host.gazeRestart == nil && !host.live)
        host.setLive(true)
        try #require(host.gazeRestart != nil)
        cfg.gazeLive = false
        let fresh = ClientSession(config: cfg)
        defer { fresh.close() }
        host.session = fresh
        host.wire(fresh)
        host.status = .connected
        host.gazeStandbyFrame(old)
        #expect(host.gazeRestart != nil)
        let socket = URLSession(configuration: .ephemeral)
        defer { socket.invalidateAndCancel() }
        fresh.connection.urlSession(socket, webSocketTask: socket.webSocketTask(with: cfg.brainURL), didOpenWithProtocol: nil)
        fresh.sendFrame(CapturedFrame(jpeg: Data([1]), seq: 1, ts: 1, width: 800, height: 480, display: display, captured: 1))
        await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        // No real calibration or devices in the suite. A second start must
        // reach the calibration preflight, not the stale disconnected guard.
        #expect(host.gazeRestart == nil && !host.live && !host.gazeController.active)
        #expect(host.gazeLiveStatus.contains("Calibrate"))
    }
}

extension GazeReviewTests {
    @Test func recordingChoiceSurvivesRelaunchButSessionTokensDoNot() {
        let name = "ai.freefall.preference." + UUID().uuidString
        let defaults = UserDefaults(suiteName: name)!
        defer { defaults.removePersistentDomain(forName: name) }
        let first = AppState(store: defaults)
        #expect(!first.gazeReview.enabled)
        first.gazeReview.enable(token: 42)
        let second = AppState(store: defaults)
        #expect(second.gazeReview.enabled)
        second.gazeReview.disable()
        let third = AppState(store: defaults)
        #expect(!third.gazeReview.enabled)
    }

    @Test func delayedTranscriptCannotRewriteFailure() throws {
        let store = GazeReview()
        store.enable(token: 42)
        store.receive(try event(#"{"token":42,"turn":1,"stage":"clarify","reason":"transcript_pending"}"#))
        store.receive(try event(#"{"token":42,"turn":1,"stage":"transcript","question":"这是啥"}"#))
        #expect(store.current?.stage == "clarify")
        #expect(store.current?.pending == false)
    }
}

extension GazeReviewTests {
    @Test func playbackCannotBeAttributedToAnotherTurnOrRecording() throws {
        let store = GazeReview()
        store.enable(token: 22)
        store.receive(try event(#"{"token":22,"turn":1,"stage":"voice","onset":1.5}"#))
        store.receive(try event(#"{"token":22,"turn":1,"stage":"candidate","candidate_seq":17,"candidate_offset_ms":-21}"#))
        #expect(store.current?.candidateSeq == 17 && store.current?.pictures.isEmpty == true)
        store.recordPlayback(turn: 2, token: 22, at: 2)
        store.recordPlayback(turn: 1, token: 21, at: 2)
        #expect(store.current?.renderedMS == nil)
        store.recordPlayback(turn: 1, token: 22, at: 2.25)
        store.recordPlayback(turn: 1, token: 22, at: 2.5)
        #expect(store.current?.renderedMS == 750)
        store.clear()
        store.recordPlayback(turn: 1, token: 22, at: 3)
        #expect(store.rows.isEmpty)
    }
}

extension GazeReviewTests {
    @Test func unsentPreviewSurvivesStopButNeverTouchesTheArchive() throws {
        let review = GazeReview()
        let sample = try event(#"{"token":33,"turn":4,"stage":"candidate","candidate_seq":289,"candidate_offset_ms":-77,"candidate_picture":{"seq":289,"width":100,"height":80,"screen":0.95,"eye":1.02,"x":0.25,"y":0.4,"basis":"capture","historical":false,"cx":0.5,"cy":0.5,"radius":0.1,"jpeg":"AQIDBAUGBwgJ"}}"#)
        review.enable(token: 33)
        review.receive(sample)
        review.receive(try event(#"{"token":33,"turn":4,"stage":"clarify","reason":"transcript_pending"}"#))
        review.detach("Stopped")
        let row = try #require(review.current)
        review.pin(row.id)
        #expect(review.candidate(for: row)?.seq == 289)
        #expect(row.pictures.isEmpty && !row.visual && row.stage == "clarify")
        let bytes = try JSONEncoder().encode(row)
        #expect(!String(decoding: bytes, as: UTF8.self).contains("AQIDBAUGBwgJ"))
        review.disable()
        #expect(review.candidate(for: row) == nil)
        review.enable(token: 33)
        review.receive(sample)
        let next = try #require(review.rows.first)
        #expect(review.candidate(for: next)?.seq == 289)
        review.clear()
        review.receive(sample)
        #expect(review.rows.isEmpty && review.candidate(for: next) == nil)
    }

    @Test func rejectMislabeledOrOversizedCandidate() throws {
        let review = GazeReview()
        review.enable(token: 11)
        review.receive(try event(#"{"token":11,"turn":1,"stage":"voice"}"#))
        review.receive(try event(#"{"token":11,"turn":1,"stage":"candidate","candidate_seq":19,"candidate_picture":{"seq":18,"width":100,"height":80,"screen":1,"eye":1.02,"x":0.25,"y":0.4,"basis":"capture","historical":false,"cx":0.5,"cy":0.5,"radius":0.1,"jpeg":"AQID"}}"#))
        review.receive(try event(#"{"token":11,"turn":1,"stage":"candidate","candidate_seq":18,"candidate_picture":{"seq":18,"width":1900,"height":80,"screen":1,"eye":1.02,"x":0.25,"y":0.4,"basis":"capture","historical":false,"cx":0.5,"cy":0.5,"radius":0.1,"jpeg":"AQID"}}"#))
        let row = try #require(review.current)
        #expect(review.candidate(for: row) == nil && row.pictures.isEmpty)
    }
}

extension GazeReviewTests {
    @Test func finalCandidateIsComparedToRequestBytesAndEyeTime() throws {
        for match in [false, true] {
            let review = GazeReview()
            review.enable(token: 43)
            let pic = #"{"seq":10,"width":100,"height":80,"screen":0.95,"eye":1.02,"x":0.25,"y":0.4,"basis":"capture","historical":false,"cx":0.5,"cy":0.5,"radius":0.1,"jpeg":"AQID"}"#
            let submit = match ? pic : pic.replacingOccurrences(of: "AQID", with: "AQIE")
            review.receive(try event(#"{"token":43,"turn":1,"stage":"candidate","candidate_seq":10,"candidate_picture":\#(pic)}"#))
            review.receive(try event(#"{"token":43,"turn":1,"stage":"request","pictures":[\#(submit)]}"#))
            #expect(review.current?.candidateMatches == match)
            review.clear()
        }
    }
}

extension GazeReviewTests {
    @Test func estimatedReferenceAndEndAreSeparateFromWordTime() throws {
        var row = GazeReviewTurn(turn: 2)
        row.merge(try event(#"{"token":42,"turn":2,"stage":"candidate","word":3.4}"#))
        row.merge(try event(#"{"token":42,"turn":2,"stage":"request","onset":3,"reference":3.7,"reference_basis":"estimated","speech_end":4.8}"#))
        #expect(row.reference == 3.7 && row.word == nil && row.referenceBasis == "estimated")
        #expect(row.speechEnd == 4.8)
        row.merge(try event(#"{"token":42,"turn":2,"stage":"clock_late","word":4.2}"#))
        #expect(row.reference == 3.7 && row.stage == "request" && row.word == nil)
    }
}

extension GazeReviewTests {
    @Test func clarificationVoiceIsAuditableWithoutErasingTheOriginalFailure() throws {
        var row = GazeReviewTurn(turn: 3)
        row.merge(try event(#"{"token":42,"turn":3,"stage":"clarify","reason":"pick_horizontal","question":"Which word?"}"#))
        row.merge(try event(#"{"token":42,"turn":3,"stage":"clarification_reply","reply":"Left or right?"}"#))
        row.merge(try event(#"{"token":42,"turn":3,"stage":"transcript","question":"late"}"#))
        #expect(row.reply == "Left or right?")
        #expect(row.question == "Which word?" && row.reason == "pick_horizontal")
        #expect(row.stage == "clarify" && !row.visual)
        #expect(row.trace.last?.contains("Gemini") == true)
    }

    @Test func archivedCandidateCoordinatesDoNotPersistUnsubmittedPixels() throws {
        let review = GazeReview()
        review.enable(token: 43)
        let pic = #"{"seq":17,"width":100,"height":80,"screen":0.95,"eye":1.02,"x":0.77,"y":0.43,"basis":"capture","historical":false,"cx":0.5,"cy":0.5,"radius":0.1,"jpeg":"AQID"}"#
        review.receive(try event(#"{"token":43,"turn":1,"stage":"candidate","candidate_seq":17,"candidate_picture":\#(pic)}"#))
        let row = try #require(review.current)
        let data = try JSONEncoder().encode(row)
        let object = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
        #expect(object["candidateX"] as? Double == 0.77 && object["candidateY"] as? Double == 0.43)
        #expect(!String(decoding: data, as: UTF8.self).contains("AQID") && !row.visual)
    }
}

import AppKit
import Testing
@testable import FreefallClient
@testable import FreefallCore

/// Drive with no shared app: the brain sends a key line for the app the last
/// client.state named. Another app can come forward after that report, during
/// a `wait` or in the middle of a long text; its keys are then not posted.
/// The front app is a seam and input goes to a recorder.
@MainActor @Suite(.serialized) struct DriveFrontAppTests {
    static let notes: pid_t = 501
    static let mail: pid_t = 777

    final class Box<T> { var value: T; init(_ v: T) { value = v } }

    /// `front` is the app in front.
    func drive(target: String? = nil) -> (ClientSession, RecordingPoster, Box<pid_t?>) {
        var cfg = SessionConfig()
        cfg.mode = .drive
        cfg.driveConsent = true
        cfg.targetApp = target
        cfg.captureEnabled = false
        cfg.inputTap = false
        let poster = RecordingPoster()
        let s = ClientSession(config: cfg, poster: poster)
        let front = Box<pid_t?>(Self.notes)
        s.appForAX = { _, _ in nil }  // reads no app
        s.readFocusContainer = { _ in nil }
        s.commandBoxHasKeyboard = { false }
        s.frontPID = { front.value }
        s.executor.frontmostPID = { front.value }
        s.executor.commandBoxHasKeyboard = { false }
        s.executor.typesIntoSecureField = { false }
        s.executor.ownWindowAt = { _ in false }
        s.executor.pointerLocation = { (5, 5) }
        return (s, poster, front)
    }

    func run(_ s: ClientSession, _ line: String, id: String = "c1", sentOn: String? = nil) async throws -> ExecOutcome {
        let got = Box<ExecOutcome?>(nil)
        s.events.commandDone = { _, out in got.value = out }
        var cmd = WireCommand(cmdID: id, line: line, mode: "drive")
        cmd.front = sentOn
        s.queue = [cmd]
        s.pump()
        for _ in 0..<2000 where got.value == nil { try await Task.sleep(nanoseconds: 5_000_000) }
        return try #require(got.value)
    }

    @Test(arguments: ["type \"ab\"", "press tab", "press cmd+a", "press return", "hold shift"])
    func keysGoOnlyToTheAppOfTheLastReport(line: String) async throws {
        let (s, poster, front) = drive()
        s.publishState()
        #expect(try await run(s, line).ok)
        #expect(!poster.log.isEmpty)
        s.executor.releaseAll()
        poster.clear()
        #expect(try await run(s, "wait 1", id: "c2").ok)
        front.value = Self.mail  // came forward during the wait, after the report
        let out = try await run(s, line, id: "c3")
        #expect(!out.ok && out.error == "stale_target" && out.via == "none" && out.postedAt == nil)
        #expect(out.observed == ["front": "changed"])
        #expect(poster.log.isEmpty)
        // The next report names the new app: a line sent on it runs.
        s.publishState()
        #expect(try await run(s, line, id: "c4").ok)
        #expect(!poster.log.isEmpty)
    }

    @Test func beforeTheFirstReportKeysAreNotChecked() async throws {
        let (s, poster, front) = drive()
        front.value = Self.mail
        #expect(try await run(s, "type \"a\"").ok)
        #expect(!poster.log.isEmpty)
    }

    /// A report that changed nothing is not sent, but the app may be another
    /// copy with the same name: its keys must not be refused for good.
    @Test func anUnchangedReportStillNotesTheProcessInFront() async throws {
        let (s, _, front) = drive()
        s.publishState()
        front.value = Self.mail
        s.publishState()
        #expect(s.reportedFront == Self.mail)
        #expect(try await run(s, "type \"a\"").ok)
    }

    @Test func noAppInFrontIsAlsoAChange() async throws {
        let (s, poster, front) = drive()
        front.value = nil
        s.publishState()
        #expect(try await run(s, "type \"a\"").ok)
        poster.clear()
        front.value = Self.mail
        #expect(try await run(s, "type \"a\"", id: "c2").error == "stale_target")
        s.publishState()
        front.value = nil
        #expect(try await run(s, "type \"a\"", id: "c3").error == "stale_target")
        #expect(poster.log.isEmpty)
    }

    /// The line was sent on the report from before it: one sent while the line
    /// waits on the executor's queue does not let it through.
    @Test func aReportSentAfterTheLineArrivedDoesNotLetItThrough() async throws {
        let (s, poster, front) = drive()
        s.publishState()
        let gate = DispatchSemaphore(value: 0)
        s.work.async { _ = gate.wait(timeout: .now() + 10) }
        let got = Box<ExecOutcome?>(nil)
        s.events.commandDone = { _, out in got.value = out }
        s.queue = [WireCommand(cmdID: "c1", line: "type \"ab\"", mode: "drive")]
        s.pump()
        front.value = Self.mail
        s.publishState(force: true)
        gate.signal()
        for _ in 0..<2000 where got.value == nil { try await Task.sleep(nanoseconds: 5_000_000) }
        #expect(got.value?.error == "stale_target" && poster.log.isEmpty)
    }

    /// The new app is in front and reported, but the brain sent the line before
    /// that report reached it.
    @Test func aReportThatCrossedTheLineDoesNotLetItThrough() async throws {
        let (s, poster, _) = drive()
        s.publishState()
        s.lastState?.frontmost_app = "Mail"
        #expect(try await run(s, "hold shift", sentOn: "Mail").ok)
        poster.clear()
        #expect(try await run(s, "type \"ab\"", id: "c2", sentOn: "Notes").error == "stale_target")
        #expect(s.executor.held.isEmpty)
        #expect(poster.log.allSatisfy { $0.0.kind == .keyUp })
        poster.clear()
        #expect(try await run(s, "type \"ab\"", id: "c3", sentOn: "Mail").ok)
        #expect(!poster.log.isEmpty)
    }

    /// The user clicks Insert in a Freefall window, which then gives the
    /// keyboard back: the last report can still name Freefall.
    @Test func anInsertGoesToTheAppInFrontNow() async throws {
        let (s, poster, front) = drive()
        s.publishState()
        front.value = Self.mail
        s.insertPending = true
        #expect(try await run(s, "type \"answer\"", sentOn: "Freefall").ok)
        #expect(poster.log.compactMap(\.0.text).joined() == "answer")
        poster.clear()
        #expect(try await run(s, "type \"b\"", id: "c2").error == "stale_target")
        #expect(poster.log.isEmpty)
    }

    @Test func aRefusedLineLetsHeldKeysGo() async throws {
        let (s, _, front) = drive()
        s.publishState()
        #expect(try await run(s, "hold shift").ok)
        #expect(!s.executor.held.isEmpty)
        front.value = Self.mail
        #expect(try await run(s, "press down", id: "c2").error == "stale_target")
        #expect(s.executor.held.isEmpty)
    }

    @Test func releasesAndClicksAreNotChecked() async throws {
        let (s, _, front) = drive()
        s.publishState()
        #expect(try await run(s, "hold shift").ok)
        front.value = Self.mail
        #expect(try await run(s, "release shift", id: "c2").ok)
        #expect(try await run(s, "hold mouse", id: "c3").ok)
        #expect(try await run(s, "release mouse", id: "c4").ok)
    }

    @Test func aSessionWithATargetAppIsUnchanged() async throws {
        let (s, poster, front) = drive(target: "Notes")
        s.publishState()
        front.value = Self.mail
        #expect(try await run(s, "type \"a\"").ok)
        #expect(!poster.log.isEmpty)
    }

    @Test func aLongTextStopsWhereAnotherAppCameForward() async throws {
        let (s, poster, front) = drive()
        s.publishState()
        #expect(try await run(s, "hold shift").ok)
        s.executor.frontmostPID = { poster.log.filter { $0.0.kind == .unicode }.count < 2 ? Self.notes : Self.mail }
        let long = String(repeating: "abcdefghij", count: 40)
        let out = try await run(s, "type \"\(long)\"", id: "c2")
        #expect(front.value == Self.notes)
        #expect(!out.ok && out.error == "stale_target" && out.via == "hid-events" && out.postedAt != nil)
        #expect(out.observed == ["returned": "false"])
        let typed = poster.log.compactMap(\.0.text).joined()
        #expect(typed == String(long.prefix(40)))
        #expect(s.executor.held.isEmpty)
    }

    /// The brain counts a Return that went out as a message that may be sent.
    @Test(arguments: [("0123456789\\n", true), ("012345678901234567890123456789\\n", false)])
    func aStoppedTextSaysWhetherAReturnWentOut(start: String, returned: Bool) async throws {
        let (s, poster, _) = drive()
        s.publishState()
        s.executor.frontmostPID = { poster.log.isEmpty ? Self.notes : Self.mail }
        let out = try await run(s, "type \"\(start)0123456789012345678901234567890123456789\"")
        #expect(out.via == "hid-events" && out.observed["returned"] == "\(returned)")
        #expect(poster.log.compactMap(\.0.text).joined().count == 20)
    }

    /// A Return sent as a key counts too.
    @Test(arguments: [("press return+tab", true), ("press enter+a", true), ("press down+return", false)])
    func aStoppedPressSaysWhetherAReturnWentOut(line: String, returned: Bool) async throws {
        let (s, poster, _) = drive()
        s.publishState()
        s.executor.frontmostPID = { poster.log.isEmpty ? Self.notes : Self.mail }
        let out = try await run(s, line)
        #expect(out.via == "hid-events" && out.observed == ["returned": "\(returned)"])
    }

    /// Another cause: the brain keeps the app it knew.
    @Test func aRefusalForTheCommandBoxIsNotAFrontChange() async throws {
        let (s, poster, _) = drive()
        s.publishState()
        s.commandBoxHasKeyboard = { true }
        let out = try await run(s, "type \"b\"")
        #expect(out.error == "stale_target" && out.observed["front"] == nil && poster.log.isEmpty)
    }

    final class Unnamed: NSRunningApplication {
        var bundle: String?
        override var localizedName: String? { nil }
        override var bundleIdentifier: String? { bundle }
        override var processIdentifier: pid_t { 777 }
    }

    /// Without a name in the report the brain keeps the last one, and every
    /// line it sends for that app is refused.
    @Test func anAppWithoutANameIsReportedAndGetsKeysOnlyThen() async throws {
        let (s, poster, front) = drive()
        let app = Unnamed()
        s.frontApp = { front.value == Self.mail ? app : nil }
        s.publishState()
        front.value = Self.mail
        #expect(try await run(s, "type \"a\"").error == "stale_target")
        s.publishState()
        #expect(s.lastState?.frontmost_app == "process 777")
        #expect(try await run(s, "type \"a\"", id: "c2", sentOn: "Notes").error == "stale_target")
        #expect(poster.log.isEmpty)
        #expect(try await run(s, "type \"a\"", id: "c3", sentOn: "process 777").ok)
        #expect(!poster.log.isEmpty)
        app.bundle = "com.example.tool"  // `open` finds an app by it
        s.publishState()
        #expect(s.lastState?.frontmost_app == "com.example.tool")
    }

    /// `type #N` types into the element's own app, whatever the last report named.
    @Test func typingIntoAnElementStopsWhenItsAppLeavesTheFront() {
        let poster = RecordingPoster()
        let e = Executor(mode: .drive, poster: poster)
        var front = Self.notes
        e.frontmostPID = { front }
        e.commandBoxHasKeyboard = { false }
        e.typesIntoSecureField = { false }
        let type = { (then: pid_t) in
            e.typeIntoElement("ab", pid: Self.notes, mapping: nil, focus: { true }, axInsert: { nil },
                              clickCenter: { ExecOutcome(ok: false, via: "none") }, fieldFocus: { front = then; return .inField })
        }
        #expect(type(Self.notes).ok && !poster.log.isEmpty)
        poster.clear()
        #expect(type(Self.mail).error == "stale_target" && poster.log.isEmpty)
    }
}

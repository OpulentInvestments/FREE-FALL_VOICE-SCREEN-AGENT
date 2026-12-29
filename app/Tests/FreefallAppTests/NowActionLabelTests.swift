import AppKit
import FreefallClient
import FreefallCore
import SwiftUI
import Testing
@testable import FreefallApp

/// Inspect the native Now row without running commands or enabling VoiceOver.
@MainActor
@Test func nowDistinguishesPlannedDispatchedAndFailedActions() throws {
    _ = NSApplication.shared
    let suite = "ai.freefall.now-labels.\(UUID())"
    let store = try #require(UserDefaults(suiteName: suite))
    defer { store.removePersistentDomain(forName: suite) }
    store.set("Local", forKey: "provider")
    let memory = MemoryStore(directory: FileManager.default.temporaryDirectory.appendingPathComponent(suite))
    let state = AppState(store: store, memory: memory)
    let box = PopoverView(state: state)

    // Feed synthetic receipts through the same formatter and record path as the app.
    state.brainSession = "fixture"
    state.tasks = [TaskRecord(id: "task", run: "fixture/1", title: "Test", state: "active",
                              started: Date(), mode: "background")]

    func recorded(_ line: String, _ outcome: ExecOutcome, ms: Double? = 400) throws -> Step {
        state.commandDone(WireCommand(cmdID: "row", line: line), outcome)
        var step = try #require(state.current?.steps.first)
        #expect(step.line == line)
        #expect(step.ok == outcome.ok && step.via == outcome.via)
        step.act = ms
        return step
    }

    func read(_ step: Step) throws -> (label: String, value: String) {
        let host = NSHostingView(rootView: box.stepRow(step, time: 0).environment(\.accessibilityEnabled, true))
        host.frame = CGRect(x: 0, y: 0, width: 312, height: 24)
        host.layoutSubtreeIfNeeded()
        let row = try #require(host.accessibilityChildren()?.first as AnyObject?)
        let value: String? = row.accessibilityValue?()
        return (row.accessibilityLabel?() ?? "", value ?? "")
    }

    let line = "click 50 60"
    var click = try recorded(line, ExecOutcome(ok: true, via: "dry-run"))
    let planned = try read(click)
    #expect(planned.label == "Dry run. Click planned")
    #expect(planned.value == "0.4 seconds")
    let sent = try read(recorded(line, ExecOutcome(ok: true, via: "pid-events")))
    #expect(sent.label == "Click dispatched")
    #expect(sent.value == "0.4 seconds")

    let blocked = try recorded(line, ExecOutcome(ok: false, error: "off_target_window", via: "none"))
    #expect(blocked.text == "Not sent: off target window")
    let refused = try read(blocked)
    #expect(refused.label == "Click not sent")
    #expect(refused.value == "0.4 seconds")

    // A partial failure is different from a refusal before input was sent.
    let failed = try read(recorded(line, ExecOutcome(ok: false, error: "partial", via: "hid-events")))
    #expect(failed.label == "Click failed")
    #expect(failed.value == "0.4 seconds")

    let receipt = ExecOutcome(ok: true, via: "pid-events", observed: ["confirm": Executor.unconfirmed])
    let unconfirmed = try read(recorded("type \"Sample words\"", receipt))
    #expect(unconfirmed.label == "Text entry dispatched, not confirmed")
    #expect(unconfirmed.value == "0.4 seconds")

    for (line, via, expected) in [
        ("press cmd+l", "hid-events", "Key press dispatched"),
        ("press #2", "ax-press", "Control press dispatched"),
        ("press #2", "ax-select", "Control press dispatched"),
        ("click 10 20", "ax-select", "Click dispatched"),
        ("type #3 \"Sample words\"", "ax-insert", "Text entry dispatched"),
        ("type \"Sample (not confirmed)\"", "pid-events", "Text entry dispatched"),
        ("type \"Sample words\"", "dry-run", "Dry run. Text entry planned"),
        ("open \"Example App\"", "workspace", "Open request dispatched"),
        ("scroll 10 10 0 3", "ax-scroll", "Scroll dispatched"),
        ("click 10 20", "ax", "Click dispatched"),
        ("click 10 20 x2", "dry-run", "Dry run. Double click planned"),
    ] {
        let row = try read(recorded(line, ExecOutcome(ok: true, via: via)))
        #expect(row.label == expected)
    }

    let selection = try read(recorded("press #2", ExecOutcome(ok: false, error: "Sample detail", via: "ax-select")))
    #expect(selection.label == "Control press failed")
    #expect(selection.value == "0.4 seconds")

    // A waiting step, an unreported dispatch or a non-action keeps its status.
    for status in [Step.Status.waiting, .active, .todo] {
        click.status = status
        let row = try read(click)
        #expect(row.value.hasPrefix(status.rawValue))
        #expect(!row.label.contains("dispatched") && !row.label.contains("failed"))
    }
    for via in ["", "noop", "virtual", "unknown", "ax-read"] {
        let row = try read(recorded(line, ExecOutcome(ok: true, via: via), ms: nil))
        #expect(row.label == "Clicked" && row.value.hasPrefix("done"))
    }
    let wait = try read(recorded("wait 250", ExecOutcome(ok: true, via: "noop"), ms: nil))
    #expect(wait.label == "Waited 250 ms")
}

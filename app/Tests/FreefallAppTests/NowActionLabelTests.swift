import AppKit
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

    func read(_ step: Step) throws -> (label: String, value: String) {
        let host = NSHostingView(rootView: box.stepRow(step, time: 0).environment(\.accessibilityEnabled, true))
        host.frame = CGRect(x: 0, y: 0, width: 312, height: 24)
        host.layoutSubtreeIfNeeded()
        let row = try #require(host.accessibilityChildren()?.first as AnyObject?)
        let value: String? = row.accessibilityValue?()
        return (row.accessibilityLabel?() ?? "", value ?? "")
    }

    var click = Step(id: "1", line: "click 50 60", text: "Clicked", status: .done, via: "dry-run", act: 400)
    let planned = try read(click)
    #expect(planned.label == "Dry run. Click planned")
    #expect(planned.value == "0.4 seconds")
    click.via = "pid-events"
    let sent = try read(click)
    #expect(sent.label == "Click dispatched")
    #expect(sent.value == "0.4 seconds")
    click.via = "none"
    click.status = .failed
    click.ok = false
    let failed = try read(click)
    #expect(failed.label == "Click failed")

    // A failure can arrive with a real dispatch route after a partial action.
    click.via = "hid-events"
    let partial = try read(click)
    #expect(partial.label == "Click failed")
    for (line, via, expected) in [
        ("press cmd+l", "hid-events", "Key press dispatched"),
        ("press #2", "ax-press", "Control press dispatched"),
        ("press #2", "ax-select", "Control press dispatched"),
        ("click 10 20", "ax-select", "Click dispatched"),
        ("type #3 \"Sample words\"", "ax-insert", "Text entry dispatched"),
        ("type \"Sample words\"", "dry-run", "Dry run. Text entry planned"),
        ("open \"Example App\"", "workspace", "Open request dispatched"),
        ("scroll 10 10 0 3", "ax-scroll", "Scroll dispatched"),
        ("click 10 20", "ax", "Click dispatched"),
        ("click 10 20 x2", "dry-run", "Dry run. Double click planned"),
    ] {
        let row = try read(Step(id: "a", line: line, text: Step.words(for: line), status: .done, via: via))
        #expect(row.label == expected)
    }

    // Selection can fail after a route has been chosen. Leave the visible help alone.
    let refused = try read(Step(id: "r", line: "press #2", text: "Sample row", status: .failed,
                                ok: false, via: "ax-select", error: "Sample failure detail", act: 500))
    #expect(refused.label == "Control press failed")
    #expect(refused.value == "0.5 seconds")

    // A waiting step, an unreported dispatch or a non-action keeps its status.
    for status in [Step.Status.waiting, .active, .todo] {
        click.status = status
        let row = try read(click)
        #expect(row.value.hasPrefix(status.rawValue))
        #expect(!row.label.contains("dispatched") && !row.label.contains("failed"))
    }
    for via in ["", "noop", "virtual", "unknown", "ax-read"] {
        let row = try read(Step(id: "a", line: "click 1 2", text: "Clicked", status: .done, via: via))
        #expect(row.label == "Clicked" && row.value.hasPrefix("done"))
    }
    let wait = try read(Step(id: "w", line: "wait 250", text: "Waited 250 ms", status: .done, via: "noop"))
    #expect(wait.label == "Waited 250 ms")
}

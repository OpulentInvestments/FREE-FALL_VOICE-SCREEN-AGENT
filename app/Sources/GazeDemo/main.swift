import AppKit
import Foundation
import FreefallGaze
import SwiftUI

if CommandLine.arguments.contains("--replay") {
    for example in Replay.allCases {
        let ids = example.run().map { "#\($0.seq)" }
        print(example.rawValue + ": " + (ids.isEmpty ? "no hint" : ids.joined(separator: ", ")))
    }
    exit(0)
}

final class DemoWindow: NSWindow {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }
}

@MainActor
final class DemoDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    private var window: DemoWindow!
    private var demo: Experiment!
    private var expanded = false
    private var changingLayout = false
    private var original = NSRect.zero
    private var screen: NSScreen!

    func applicationDidFinishLaunching(_ notification: Notification) {
        let args = CommandLine.arguments
        if args.contains("--check-movie") {
            MovieCheck.run()
            return
        }
        guard
            let builtIn = NSScreen.screens.first(where: {
                guard let id = $0.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? UInt32
                else {
                    return false
                }
                return CGDisplayIsBuiltin(id) != 0
            }) ?? NSScreen.main
        else {
            NSApp.terminate(nil)
            return
        }
        screen = builtIn
        let path = args.firstIndex(of: "--model").flatMap { args.dropFirst($0 + 1).first }
        demo = Experiment(size: builtIn.frame.size, modelURL: path.map { URL(fileURLWithPath: $0) })
        let area = builtIn.visibleFrame
        let w = min(1050, area.width - 20)
        let h = min(710, area.height - 36)
        window = DemoWindow(
            contentRect: NSRect(x: area.midX - w / 2, y: area.midY - h / 2, width: w, height: h),
            styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
        window.title = demoText("Freefall  ·  Gaze & Voice", "Freefall  ·  视线与语音")
        window.delegate = self
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        let content = NSHostingView(rootView: Stage(demo: demo))
        content.sizingOptions = []
        window.contentView = content
        demo.setExpanded = { [weak self] on in self?.expand(on) }
        demo.snapshot = { [weak content] in
            guard let view = content else { return nil }
            return autoreleasepool { WindowImage.jpeg(view) }
        }
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            if event.keyCode == 53 {
                self?.demo.reset()
                return nil
            }
            return event
        }
        if args.contains("--check-review") {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { [self] in
                guard let p = SampleReview.make(), p.word.number == 1, p.end?.number == 2,
                    p.word.bytes.count > 10000, p.word.bytes != p.end?.bytes,
                    p.word.point?.x == 0.25, p.end?.point?.x == 0.75,
                    let home = self.demo.snapshot(), home.count > 10000
                else {
                    print("FAIL: offline image check")
                    exit(1)
                }
                self.expand(true)
                guard self.window.frame.size == self.screen.frame.size else { exit(1) }
                self.expand(false)
                guard !self.demo.active else { exit(1) }
                self.demo.review(p, example: true)
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [self] in
                    guard !self.demo.inspectTiming, let shown = self.demo.snapshot(), shown != home else {
                        exit(1)
                    }
                    self.demo.markers = false
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [self] in
                        guard let hidden = self.demo.snapshot(), hidden != shown,
                            self.demo.pair?.word.bytes == p.word.bytes
                        else { exit(1) }
                        self.demo.inspectTiming = true
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [self] in
                            guard let detail = self.demo.snapshot(), detail != hidden,
                                self.demo.pair?.word.bytes == p.word.bytes
                            else { exit(1) }
                            print(
                                "PASS: one reference by default, optional timing comparison, original unchanged")
                            exit(0)
                        }
                    }
                }
            }
        }
    }

    private func expand(_ on: Bool) {
        guard on != expanded else { return }
        changingLayout = true
        defer { changingLayout = false }
        expanded = on
        if on {
            original = window.frame
            window.styleMask = .borderless
            window.level = .floating
            NSApp.presentationOptions = [.autoHideDock, .autoHideMenuBar]
            window.setFrame(screen.frame, display: true)
        } else {
            NSApp.presentationOptions = []
            window.level = .normal
            window.styleMask = [.titled, .closable, .miniaturizable]
            window.setFrame(original, display: true)
        }
    }
    func applicationDidChangeScreenParameters(_ notification: Notification) {
        guard expanded, !changingLayout else { return }
        if window.screen?.frame != screen.frame {
            demo.reset(
                demoText(
                    "Display changed. Restart the demo and check calibration.", "显示器设置发生变化。请重启演示，重新检查校准。"))
        }
    }
    func windowDidResignKey(_ notification: Notification) {
        if expanded && !changingLayout && demo.active {
            demo.reset(demoText("Capture stopped when this window lost focus.", "窗口失去焦点，已停止采集。"))
        }
    }
    func applicationWillTerminate(_ notification: Notification) { demo?.reset() }
    func windowWillClose(_ notification: Notification) {
        demo.reset()
        NSApp.terminate(nil)
    }
}

MainActor.assumeIsolated {
    let app = NSApplication.shared
    let delegate = DemoDelegate()
    app.delegate = delegate
    app.setActivationPolicy(.regular)
    withExtendedLifetime(delegate) { app.run() }
}

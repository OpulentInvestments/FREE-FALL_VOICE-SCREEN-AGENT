import AppKit
import FreefallCore
import FreefallGaze
import FreefallGazeCore
import SwiftUI

/// Calibration is part of Freefall. No desktop image, microphone or
/// model request is used by this panel. Keep the previous fit on cancel.
@MainActor final class CalibrationPanel: ObservableObject {
    private final class Panel: NSPanel {
        override var canBecomeKey: Bool { true }
    }

    @Published private(set) var index = 0
    @Published private(set) var status = "Look at the blue dot"
    private let panel: Panel
    private let clock: FreefallCore.SessionClock
    private var run: CalibrationRun
    @Published private(set) var green = false
    var done: ((GazeCalibration?) -> Void)?

    init(screen: NSScreen, clock: FreefallCore.SessionClock, prior: GazeCalibration?) {
        self.clock = clock
        run = CalibrationRun(start: clock.now(), prior: prior)
        panel = Panel(contentRect: screen.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        panel.level = .floating
        panel.isReleasedWhenClosed = false
        panel.sharingType = .none
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
    }

    func show() {
        let view = NSHostingView(rootView: CalibrationView(dots: self))
        view.sizingOptions = []
        panel.contentView = view
        panel.makeKeyAndOrderFront(nil)
    }

    func sample(_ features: [Double]?, _ time: Double) {
        run.add(features, captured: time, received: clock.now())
        if green != run.green { green = run.green }
        if status != run.status { status = run.status }
        if index != run.index { index = run.index }
        if run.failed || run.fit != nil { done?(run.fit) }
    }

    func dismiss() {
        done = nil
        run = CalibrationRun(start: clock.now())
        panel.orderOut(nil)
        panel.contentView = nil
    }

    private struct CalibrationView: View {
        @ObservedObject var dots: CalibrationPanel
        var body: some View {
            GeometryReader { g in
                let point = GazeCalibration.targets[dots.index]
                Color(nsColor: .windowBackgroundColor)
                Circle().fill(dots.green ? Color.green : Color.blue).frame(width: 20, height: 20)
                    .overlay { if dots.green { Image(systemName: "checkmark").foregroundStyle(.white) } }
                    .position(x: g.size.width * point.x, y: g.size.height * point.y)
                VStack(spacing: 10) {
                    Text("Calibration · \(dots.index+1) / 9").font(.headline)
                    Text(dots.status).foregroundStyle(.secondary)
                    Button("Cancel") { dots.done?(nil) }.keyboardShortcut(.cancelAction)
                }.position(x: g.size.width / 2, y: g.size.height * 0.7)
            }
        }
    }
}

struct CalibrationButtons: View {
    @ObservedObject var calibration: GazeCalibrationController
    var body: some View {
        HStack {
            Button(calibration.profile == nil ? "Calibrate" : "Recalibrate") { calibration.begin() }
            if calibration.matchingDemo != nil {
                Button("Use demo calibration") { calibration.importDemo() }
            }
        }.controlSize(.small).disabled(calibration.builtIn == nil)
    }
}

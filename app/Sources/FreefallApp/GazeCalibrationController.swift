import AVFoundation
import AppKit
import FreefallClient
import FreefallCore
import FreefallGaze
import FreefallGazeCore
import SwiftUI

/// Calibration and Live are the only camera owners. This controller has
/// no microphone, access to shared pixels, or route to the task planner.
@MainActor final class GazeCalibrationController: ObservableObject {
    enum Phase { case idle, permission, calibrating }
    @Published private(set) var phase = Phase.idle
    @Published private(set) var message = ""
    @Published var chinese: Bool {
        didSet { host?.defaults.set(chinese, forKey: "GazeAsk.chinese") }
    }
    @Published private(set) var profile: Profile?
    weak var host: AppState?
    private var camera: GazeCamera?
    private var calibration: CalibrationPanel?
    private var generation = UUID()
    private var display: DisplayGeometry?
    private static let key = "GazeAsk.vision.v1"
    var active: Bool { phase != .idle }

    var isCalibrated: Bool {
        guard let display = builtIn else { return false }
        return profile?.size == size(display)
    }

    // Same Codable shape as the demo. Import only when explicitly requested.
    struct Profile: Codable {
        let size: CGSize
        let fit: GazeCalibration
        let trim: GazeTrim?
    }

    // Calibration and its camera permission prompt may run without a socket.
    // Session-level invalidation alone cannot cover that interval.
    private var observers: [(NotificationCenter, NSObjectProtocol)] = []

    init(host: AppState, sleepCenter: NotificationCenter = NSWorkspace.shared.notificationCenter,
         lockCenter: NotificationCenter = DistributedNotificationCenter.default()) {
        self.host = host
        chinese = host.defaults.object(forKey: "GazeAsk.chinese") as? Bool
            ?? SpeechFallback.locale(voiceLanguage: host.voiceLanguage).identifier.hasPrefix("zh")
        if let data = host.defaults.data(forKey: Self.key) {
            profile = try? JSONDecoder().decode(Profile.self, from: data)
        }
        for (center, name) in [(sleepCenter, NSWorkspace.screensDidSleepNotification),
                               (lockCenter, Notification.Name("com.apple.screenIsLocked"))] {
            let token = center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.interrupted() }
            }
            observers.append((center, token))
        }
    }

    deinit {
        for (center, token) in observers { center.removeObserver(token) }
    }

    private func save(_ value: Profile?) {
        profile = value
        host?.gazeLiveStatus = ""
        if let value, let data = try? JSONEncoder().encode(value) {
            host?.defaults.set(data, forKey: Self.key)
        } else {
            host?.defaults.removeObject(forKey: Self.key)
        }
    }

    func delete() {
        cancel()
        save(nil)
        message = "Freefall’s calibration was removed."
    }

    // Offer reuse only when there is actually something to import.
    var demoData: () -> Data? = {
        UserDefaults.standard.persistentDomain(forName: "ai.freefall.gaze-review")?[
            "GazeReview.vision.readout.v1"] as? Data
    }

    var matchingDemo: Profile? {
        guard profile == nil, let d = builtIn, let data = demoData(),
              let fit = try? JSONDecoder().decode(Profile.self, from: data),
              fit.size == size(d) else { return nil }
        return fit
    }

    func importDemo() {
        guard !active, let fit = matchingDemo else {
            message = "No matching demo calibration. Calibrate here instead."
            return
        }
        save(fit)
        message = "Demo calibration copied to Freefall."
    }

    var calibrationStatus: String {
        guard let display = builtIn else { return "Built-in display unavailable" }
        guard let profile else { return "Not calibrated" }
        return profile.size == size(display) ? "Calibrated" : "Recalibrate for this display"
    }

    var readBuiltIn: () -> DisplayGeometry? = { Displays.all().first { CGDisplayIsBuiltin($0.id) > 0 } }
    var builtIn: DisplayGeometry? { readBuiltIn() }
    private func size(_ d: DisplayGeometry) -> CGSize { CGSize(width: d.widthPt, height: d.heightPt) }

    func begin() {
        guard let host, host.gazeLiveEnabled, !active, !host.live, !host.gazeStarting,
              !host.wantsLive, !host.listening, !host.firstLook, !host.quietSessions,
              host.forcedMode == nil else { return }
        guard let d = builtIn else {
            message = "Use the built-in display."
            return
        }
        guard Bundle.main.object(forInfoDictionaryKey: "NSCameraUsageDescription") != nil else {
            message = "Run the bundled Freefall app to enable the camera."
            return
        }
        cancel()
        display = d
        phase = .permission
        message = "Checking camera permission…"
        let token = generation
        Task { [weak self] in
            let ok = await AVCaptureDevice.requestAccess(for: .video)
            guard let self, self.generation == token else { return }
            guard ok else {
                self.cancel("Allow Freefall camera access in System Settings.")
                return
            }
            guard self.builtIn == d else {
                self.cancel("Display changed. Try again.")
                return
            }
            self.calibrate(d)
        }
    }

    private func calibrate(_ d: DisplayGeometry) {
        guard let screen = Displays.screen(for: d.id) else {
            cancel("Display unavailable.")
            return
        }
        phase = .calibrating
        let clock = SessionClock()
        let dots = CalibrationPanel(screen: screen, clock: clock, prior: isCalibrated ? profile?.fit : nil)
        calibration = dots
        dots.done = { [weak self] fit in
            guard let self else { return }
            if let fit {
                self.save(Profile(size: self.size(d), fit: fit, trim: nil))
                self.cancel("Calibration ready.")
            } else {
                self.cancel("Calibration stopped. Previous settings kept.")
            }
        }
        dots.show()
        stream(clock: clock)
        later(120) { $0.cancel("Calibration timed out.") }
    }

    private func stream(clock: SessionClock) {
        let camera = GazeCamera(clock: clock)
        self.camera = camera
        let id = generation
        camera.start(
            receive: { [weak self] features, t in
                guard let self, self.generation == id else { return }
                guard self.display == self.builtIn else {
                    self.cancel("Display changed.")
                    return
                }
                self.calibration?.sample(features, t)
            },
            unavailable: { [weak self] in
                guard let self, self.generation == id else { return }
                self.cancel("Camera unavailable.")
            })
    }

    private func later(_ seconds: Double, _ action: @escaping @MainActor (GazeCalibrationController) -> Void) {
        let id = generation
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [weak self] in
            guard let self, self.generation == id else { return }
            action(self)
        }
    }

    func interrupted() {
        if active { cancel("Calibration stopped. Previous settings kept.") }
    }

    func cancel(_ note: String = "") {
        generation = UUID()
        camera?.stop()
        camera = nil
        calibration?.dismiss()
        calibration = nil
        display = nil
        phase = .idle
        message = note
    }
}

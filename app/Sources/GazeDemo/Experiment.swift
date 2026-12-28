import AVFoundation
import AppKit
import FreefallCore
import FreefallGaze
import FreefallGazeCore
import SwiftUI

@MainActor
final class Experiment: ObservableObject {
    enum Phase { case home, permission, dots, ready, listening, processing, review, retry }
    enum Mode { case fit, trim, question }

    struct Profile: Codable {
        let size: CGSize
        let fit: GazeCalibration
        var trim: GazeTrim?
    }

    @Published private(set) var phase = Phase.home
    @Published private(set) var status = ""
    @Published private(set) var profile: Profile?
    @Published private(set) var cue: CGPoint?
    @Published private(set) var accepted = false
    @Published private(set) var counter = ""
    @Published var inspectTiming = false
    @Published private(set) var pair: WordReview.Pair?
    @Published private(set) var simulated = false
    @Published var markers = true
    @Published var useCloud = false
    @Published private(set) var halo: CGPoint?
    @Published private(set) var heard = ""
    @Published private(set) var answer = ""
    @Published private(set) var submitted: Data?
    @Published private(set) var recording = false
    @Published private(set) var saving = false
    @Published private(set) var file: URL?
    @Published private(set) var saveIssue = ""
    private var movie: TrialMovie?
    private var movieTimer: Timer?
    private var answerTask: Task<Void, Never>?
    private var lastFocus = -Double.infinity
    var cleanSnapshot: () -> Data? = { nil }
    private var captureAnswer = false
    private var take = false

    private let displaySize: CGSize
    let modelURL: URL?
    private var clock = SessionClock()
    private var mode = Mode.fit
    private var round = DotRound(count: 9)
    private var sampler = StableDot(start: 0)
    private var cueTime = 0.0
    private var camera: GazeCamera?
    private var voice: QuestionSpeech?
    private var turn = WordReview()
    private var timer: Timer?
    private var started = 0.0
    private var generation = 0
    private var waitingUntil = 0.0
    private var proposedTiming: WordTiming?
    private var targets: [CGPoint] { mode == .fit ? GazeCalibration.targets : GazeTrim.targets }
    private let profileKey = "GazeReview.vision.readout.v1"
    var setExpanded: (Bool) -> Void = { _ in }
    var snapshot: () -> Data? = { nil }
    var active: Bool { camera != nil || phase == .permission || phase == .processing }

    init(size: CGSize, modelURL: URL? = nil) {
        self.modelURL = modelURL
        displaySize = size
        if modelURL == nil, let data = UserDefaults.standard.data(forKey: profileKey),
            let saved = try? JSONDecoder().decode(Profile.self, from: data), saved.size == size
        {
            profile = saved
        }
    }

    func save(_ value: Profile?) {
        profile = value
        if modelURL == nil {
            if let value, let data = try? JSONEncoder().encode(value) {
                UserDefaults.standard.set(data, forKey: profileKey)
            } else {
                UserDefaults.standard.removeObject(forKey: profileKey)
            }
        }
    }

    func removeTrim() {
        guard var p = profile else { return }
        p.trim = nil
        save(p)
        status = demoText(
            "Fine-tuning removed. Your original calibration is ready.", "已撤销五点微调，九点校准仍然有效。")
    }

    func start(_ mode: Mode, record: Bool = false) {
        guard !active, !saving, !recording, mode == .fit || profile != nil else { return }
        guard Bundle.main.object(forInfoDictionaryKey: "NSCameraUsageDescription") != nil else {
            status = demoText("Launch with app/scripts/gaze-demo.sh.", "请通过 app/scripts/gaze-demo.sh 启动。")
            return
        }
        reset()
        self.mode = mode
        take = record && mode == .question
        captureAnswer = useCloud && mode == .question
        phase = .permission
        status =
            mode == .question
            ? demoText("Checking camera, microphone and on-device speech…", "正在检查相机、麦克风和本机语音识别…")
            : demoText("Checking camera access…", "正在检查相机权限…")
        let token = generation
        Task {
            let allowed = await AVCaptureDevice.requestAccess(for: .video)
            guard generation == token else { return }
            guard allowed else {
                return reset(demoText("Allow camera access in System Settings.", "请在系统设置中允许使用摄像头。"))
            }
            if mode == .question {
                let error = await QuestionSpeech.permission()
                guard generation == token else { return }
                if let error { return reset(error) }
            }
            // The privacy prompt can briefly remain key after its completion handler.
            if !NSApp.isActive { try? await Task.sleep(nanoseconds: 350_000_000) }
            guard generation == token else { return }
            guard NSApp.isActive else {
                return reset(demoText("Return to this window and try again.", "请返回窗口后再开始。"))
            }
            let encoder: LocalEyeModel?
            do { encoder = try modelURL.map { try LocalEyeModel(compiledModel: $0) } } catch {
                return reset(demoText("Couldn’t load the local model.", "无法加载指定的本机模型。"))
            }
            setExpanded(true)
            clock = SessionClock()
            started = clock.now()
            if mode == .question {
                if take {
                    do {
                        let url = try FileManager.default.url(
                            for: .moviesDirectory, in: .userDomainMask,
                            appropriateFor: nil, create: true
                        ).appendingPathComponent("Freefall Gaze")
                        movie = try TrialMovie(directory: url)
                    } catch {
                        return reset(
                            demoText(
                                "Couldn’t create the recording. Check your Movies folder permissions.",
                                "无法创建本机视频。请检查影片目录的写入权限。"))
                    }
                    recording = true
                    movieTimer = Timer.scheduledTimer(withTimeInterval: 0.10, repeats: true) {
                        [weak self] _ in
                        Task { @MainActor in
                            guard let self, self.generation == token, let movie = self.movie else { return }
                            let time = self.clock.now()
                            if let data = self.snapshot() { movie.image(data, at: time) }
                        }
                    }
                }
                phase = .ready
                status = demoText("Look at a chart. Wait for the cue to speak.", "先看一张图。出现「请说」后再提问。")
            } else {
                phase = .dots
                round = DotRound(count: targets.count)
                showDot()
            }
            timer = Timer.scheduledTimer(withTimeInterval: 0.10, repeats: true) { [weak self] _ in
                Task { @MainActor in
                    guard let self, self.generation == token else { return }
                    self.tick()
                }
            }
            camera = GazeCamera(clock: clock, model: encoder)
            camera?.start(
                receive: { [weak self] features, t in
                    guard let self, self.generation == token, self.camera != nil else { return }
                    self.sample(features, at: t)
                },
                unavailable: { [weak self] in
                    guard let self, self.generation == token, self.camera != nil else { return }
                    self.reset(
                        demoText(
                            "Couldn’t start the built-in camera. Check camera access.", "未能启动内置摄像头。请检查相机权限和占用情况。")
                    )
                })
        }
    }

    private func showDot() {
        guard let index = round.current else { return finishCalibration() }
        accepted = false
        cueTime = clock.now()
        sampler = StableDot(start: cueTime)
        cue = targets[index]
        counter = demoText(
            "\(round.completed) / \(targets.count) captured    ·    Dot \(index+1)",
            "已采集 \(round.completed) / \(targets.count)  ·  第 \(index+1) 点")
        status = demoText("Follow the blue dot when it turns green.", "看向蓝点，变绿后跟随下一个")
    }

    func skip() {
        guard phase == .dots, !accepted else { return }
        round.finish(nil)
        showDot()
        status = demoText("Skipped dots will come back at the end.", "只需补采遗漏的点")
    }

    private func sample(_ features: [Double]?, at t: Double) {
        let now = clock.now()
        if phase == .dots {
            guard !accepted else { return }
            guard let row = sampler.add(features, captured: t, received: now) else {
                if now - cueTime > 0.6 && sampler.message != status { status = sampler.message }
                return
            }
            if mode == .trim && profile?.fit.predict(row) == nil {
                status = demoText(
                    "Gaze is off screen. Return to your calibration position.", "落点在屏幕外，请回到校准位置。")
                return
            }
            accepted = true
            round.finish(row)
            status = demoText("Captured", "已采集")
            let token = generation
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { [weak self] in
                guard let self, self.generation == token else { return }
                self.showDot()
            }
            return
        }
        guard let profile else { return }
        let p = features.flatMap(profile.fit.predict).map { profile.trim?.apply($0) ?? $0 }
        turn.observe(p, at: t, received: now)
        if phase == .ready || phase == .listening {
            if let center = turn.focus(at: t).point {
                halo = center
                lastFocus = now
                if phase == .ready && now - started > 1.2 && now - t <= 0.42 { beginVoice() }
            }
        }
    }

    private func finishCalibration() {
        let data = round.samples
        if mode == .fit {
            guard let fit = GazeCalibration(samples: data) else {
                return reset(
                    demoText(
                        "Too little variation between the dots. Try again. Your previous calibration is unchanged.",
                        "九点没有形成足够的横向和纵向差异。请重试，原校准会保留。"))
            }
            save(Profile(size: displaySize, fit: fit))
        } else if var current = profile {
            guard let trim = GazeTrim(data.compactMap(current.fit.predict)) else {
                return reset(
                    demoText(
                        "The readings were inconsistent. Your previous calibration is unchanged.",
                        "五点偏差不一致，保留原校准。"))
            }
            current.trim = trim
            save(current)
        }
        reset(
            mode == .fit
                ? demoText("Calibration complete. Ask a question.", "九点校准完成。可以开始语音提问了。")
                : demoText("Fine-tuning applied. You can undo it at any time.", "五点微调已生效，随时可撤销。"))
    }

    private func beginVoice() {
        let token = generation
        let speech = QuestionSpeech()
        voice = speech
        speech.onFailure = { [weak self] reason in
            guard let self, self.generation == token else { return }
            self.fail(reason)
        }
        speech.onText = { [weak self] text in
            guard let self, self.generation == token, self.phase == .listening else { return }
            self.heard = text
            self.status = demoText("Listening   ·   ", "正在听  ·  ") + text
        }
        speech.onInputEnd = { [weak self] in
            guard let self, self.generation == token else { return }
            self.movie?.endAudio()
            self.phase = .processing
            self.status = demoText("Mic off. Matching the word to the frame…", "麦克风已关闭，正在匹配这句话的时间…")
            self.waitingUntil = self.clock.now() + 4
        }
        speech.onWord = { [weak self] timing in
            guard let self, self.generation == token else { return }
            self.proposedTiming = timing
            self.waitingUntil = self.clock.now() + 0.45
        }
        status = demoText("Speak now    ·    “What’s this?”", "请说「这个是什么？」")
        phase = .listening
        started = clock.now()
        speech.start(clock: clock) { [movie] buffer, stamp in movie?.audio(buffer, at: stamp) }
    }

    func finishVoice() { voice?.finish() }

    private func tick() {
        let now = clock.now()
        switch phase {
        case .dots:
            if now - started > 120 {
                reset(demoText("Calibration timed out. Camera off.", "校准已超时，相机已关闭。"))
            }
        case .ready, .listening:
            if halo != nil && now - lastFocus > 0.30 { halo = nil }
            if let data = cleanSnapshot() { turn.record(data, at: now) }
            if phase == .ready && now - started > 12 {
                return fail(
                    demoText("Gaze unavailable. Adjust your position or recalibrate.", "没有取得有效视线。请调整坐姿或重新校准。")
                )
            }
            if phase == .listening && now - started >= 8 { finishVoice() }
        case .processing:
            guard now >= waitingUntil else { return }
            guard let timing = proposedTiming else {
                voice?.resolve()
                if phase == .processing && proposedTiming == nil {
                    fail(demoText("Couldn’t time the question. Please try again.", "未取得本轮语音时间，请重试。"))
                }
                return
            }
            do { review(try turn.match(timing, requireEnd: false), example: false) } catch WordReview
                .Missing.wordImage
            {
                fail(demoText("The reference frame is missing. Please try again.", "指代词附近没有原图。请重试。"))
            } catch { fail(demoText("The end frame is missing. Please try again.", "句末附近没有原图。请重试。")) }
        default: break
        }
    }

    private func releaseInputs() {
        timer?.invalidate()
        timer = nil
        camera?.stop()
        camera = nil
        voice?.cancel()
        voice = nil
        halo = nil
        lastFocus = -.infinity
        turn = WordReview()
        proposedTiming = nil
        cleanSnapshot = { nil }
    }

    private func fail(_ message: String) {
        guard phase != .retry && phase != .review else { return }
        releaseInputs()
        phase = .retry
        status = message
        movieTimer?.invalidate()
        movieTimer = nil
        movie?.discard()
        movie = nil
        if recording { saveIssue = demoText("Incomplete take discarded.", "本轮未完成，已丢弃录制。") }
        recording = false
    }

    func review(_ value: WordReview.Pair, example: Bool) {
        if example { reset() }
        releaseInputs()
        pair = value
        markers = true
        simulated = example
        phase = .review
        guard !example else { return }
        let token = generation
        guard captureAnswer else {
            answer = demoText("Local review only. No request was sent.", "本轮仅在本机回看，未请求模型。")
            return scheduleSave()
        }
        guard let crop = VisualAnswer.crop(value, display: displaySize) else {
            answer = demoText(
                "No single chart matched. Keep the ring inside a chart and try again. No image was sent.",
                "没有唯一匹配的图表，未发图。请让青圈落在一张图内再提问。")
            return scheduleSave()
        }
        submitted = crop
        answer = demoText("Reading the selected chart…", "正在请 DeepSeek Flash 看这张局部图…")
        answerTask = Task { [weak self] in
            let result = await VisualAnswer.reply(value.timing.text, crop: crop)
            guard let self, self.generation == token, !Task.isCancelled else { return }
            self.answer = result
            self.scheduleSave()
        }
    }

    private func scheduleSave() {
        guard recording else { return }
        let token = generation
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { [weak self] in
            guard let self, self.generation == token else { return }
            self.finishRecording()
        }
    }

    func finishRecording() {
        guard let movie else { return }
        movieTimer?.invalidate()
        movieTimer = nil
        self.movie = nil
        saving = true
        recording = false
        let token = generation
        movie.finish { [weak self] url in
            DispatchQueue.main.async {
                guard let self, self.generation == token else { return }
                self.saving = false
                self.file = url
                if url == nil {
                    self.saveIssue = demoText(
                        "Recording failed. No complete video was saved.", "保存失败，未得到完整音视频。")
                }
            }
        }
    }

    func reset(_ message: String = "") {
        generation += 1
        releaseInputs()
        answerTask?.cancel()
        answerTask = nil
        movieTimer?.invalidate()
        movieTimer = nil
        movie?.discard()
        movie = nil
        captureAnswer = false
        recording = false
        saving = false
        take = false
        saveIssue = ""
        file = nil
        heard = ""
        answer = ""
        submitted = nil
        pair = nil
        cue = nil
        round = DotRound(count: 9)
        sampler = StableDot(start: 0)
        phase = .home
        inspectTiming = false
        status = message
        setExpanded(false)
    }
}

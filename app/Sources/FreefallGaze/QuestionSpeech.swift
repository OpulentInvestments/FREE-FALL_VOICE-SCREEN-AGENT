import AVFoundation
import FreefallCore
import FreefallGazeCore
import Speech

/// A single short question. Audio never leaves this on-device request.
/// The timestamp is that of the first sample, not that of an ASR callback.
@MainActor
package final class QuestionSpeech {
    package init() {}
    private let engine = AVAudioEngine()
    private let request = SFSpeechAudioBufferRecognitionRequest()
    private var recognizer: SFSpeechRecognizer?
    private var task: SFSpeechRecognitionTask?
    private var audio = AudioSpan()
    private var installed = false
    private var ended = false
    private var delivered = false
    private var latest: [(String, Double, Double)] = []
    private var transcript = ""
    package var onFailure: (String) -> Void = { _ in }
    package var onWord: (WordTiming) -> Void = { _ in }
    package var onInputEnd: () -> Void = {}
    package var onText: (String) -> Void = { _ in }

    package static func permission(locale: Locale = Locale(identifier: demoText("en-US", "zh-CN"))) async -> String? {
        guard await AVCaptureDevice.requestAccess(for: .audio) else {
            return demoText("Allow microphone access in System Settings.", "请在系统设置中允许麦克风。")
        }
        let allowed = await withCheckedContinuation { continuation in
            SFSpeechRecognizer.requestAuthorization { continuation.resume(returning: $0 == .authorized) }
        }
        guard allowed else { return demoText("Allow Speech Recognition in System Settings.", "请在系统设置中允许语音识别。") }
        guard let r = SFSpeechRecognizer(locale: locale),
            r.supportsOnDeviceRecognition, r.isAvailable
        else {
            return demoText(
                "On-device speech recognition is unavailable for this language. Check Dictation settings.",
                "本机中文语音识别暂不可用。请检查 macOS 的普通话听写语言包，或先看离线样例。")
        }
        return nil
    }

    package func start(
        clock: SessionClock, locale: Locale = Locale(identifier: demoText("en-US", "zh-CN")),
        audioSink: ((AVAudioPCMBuffer, Double) -> Void)? = nil
    ) {
        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)
        guard format.sampleRate > 0, format.channelCount > 0,
            let r = SFSpeechRecognizer(locale: locale),
            r.supportsOnDeviceRecognition
        else {
            return onFailure(
                demoText("Microphone or local speech recognition unavailable.", "麦克风或本机普通话识别不可用。"))
        }
        recognizer = r
        request.requiresOnDeviceRecognition = true
        request.shouldReportPartialResults = true
        let chinese = locale.identifier.hasPrefix("zh")
        request.contextualStrings = [
            chinese ? "这是什么" : "What is this", chinese ? "这个是什么意思" : "What does this mean",
            chinese ? "这个是什么" : "What's this", chinese ? "右边那张图" : "the right chart",
            chinese ? "左边那张图" : "the left chart",
        ]
        task = r.recognitionTask(with: request) { [weak self] result, error in
            let parts = result?.bestTranscription.segments.map { ($0.substring, $0.timestamp, $0.duration) } ?? []
            let phrase = result?.bestTranscription.formattedString ?? ""
            let isFinal = result?.isFinal == true
            DispatchQueue.main.async {
                guard let self, self.task != nil, !self.delivered else { return }
                if !phrase.isEmpty {
                    self.latest = parts
                    self.transcript = phrase
                    self.onText(phrase)
                }
                if isFinal || error != nil { self.resolve() }
            }
        }
        input.installTap(
            onBus: 0, bufferSize: 1024, format: format,
            block: Self.tap(clock: clock, request: request, audioSink: audioSink) { [weak self] at, duration, rms in
                guard let self, self.installed, !self.ended else { return }
                guard let at else {
                    return self.onFailure(
                        demoText("The microphone didn’t provide timing. Please try again.", "麦克风缺少采集时间，请重试。"))
                }
                switch self.audio.push(at: at, duration: duration, level: rms) {
                case .record: break
                case .finish: self.finish()
                case .gap:
                    self.onFailure(demoText("There was a gap in the audio. Please try again.", "麦克风时间不连续。已放弃本次匹配，请重试。"))
                }
            })
        installed = true
        do {
            engine.prepare()
            try engine.start()
        } catch {
            onFailure(demoText("Couldn’t start the microphone. Check your input device.", "无法启动麦克风，请检查当前输入设备。"))
        }
    }

    private nonisolated static func tap(
        clock: SessionClock, request: SFSpeechAudioBufferRecognitionRequest,
        audioSink: ((AVAudioPCMBuffer, Double) -> Void)?,
        update: @escaping @MainActor (Double?, Double, Double) -> Void
    ) -> AVAudioNodeTapBlock {
        { buffer, when in
            let count = Int(buffer.frameLength)
            guard count > 0 else { return }
            let stamp = when.isHostTimeValid ? clock.at(hostTicks: when.hostTime) : nil
            let duration = Double(count) / buffer.format.sampleRate
            var power = 0.0
            if let channel = buffer.floatChannelData?[0] {
                for i in 0..<count {
                    let v = Double(channel[i * buffer.stride])
                    power += v * v
                }
            }
            let level = sqrt(power / Double(count))
            if let stamp { audioSink?(buffer, stamp) }
            request.append(buffer)
            DispatchQueue.main.async { update(stamp, duration, level) }
        }
    }

    package func resolve() {
        guard !delivered else { return }
        delivered = true
        finish()
        guard let origin = audio.origin, !transcript.isEmpty else {
            return onFailure(
                demoText(
                    "I didn’t catch that. Wait for “Speak now” and ask “What’s this?”", "没有听清问题。看到「请说」后，再说一次「这个是什么」。"))
        }
        guard let timing = WordTiming.resolve(latest, text: transcript, origin: origin, voice: audio.voice) else {
            return onFailure(
                demoText(
                    "I couldn’t time a single reference. Look at one item and ask “What’s this?”",
                    "没有定位到单个指代词。请看着一张图，直接问「这个是什么」。"))
        }
        onWord(timing)
    }

    package func finish() {
        guard !ended else { return }
        ended = true
        if installed {
            engine.inputNode.removeTap(onBus: 0)
            installed = false
            engine.stop()
        }
        request.endAudio()
        onInputEnd()
    }

    package func cancel() {
        delivered = true
        onInputEnd = {}
        finish()
        task?.cancel()
        task = nil
        recognizer = nil
    }
}

import Foundation
import FreefallClient
import FreefallCore
import Speech

/// Finalize the *auxiliary* recognizer on measured quiet. This has no
/// connection to Live turn taking, the microphone or its network stream.
package struct SpeechEndpoint {
    private var voice = 0.0
    private var silence = 0.0
    package mutating func feed(voiced: Bool, duration: Double) -> Bool {
        if voiced {
            voice += duration
            silence = 0
        } else {
            silence += duration
        }
        guard silence >= 0.31 else { return false }
        let close = voice >= 0.08
        self = SpeechEndpoint()
        return close
    }

    static func active(_ data: Data) -> Bool {
        data.withUnsafeBytes { raw in
            var sum = 0.0
            for i in stride(from: 0, to: raw.count - 1, by: 8) {
                let v = Double(Int16(littleEndian: raw.loadUnaligned(fromByteOffset: i, as: Int16.self)))
                sum += v * v
            }
            return sum > Double(raw.count / 8) * 128 * 128
        }
    }
}

/// Optional, local-only timestamp hints. Audio continues directly to Live.
/// Recognition errors and late partials must never block or restart a turn.
package final class ReferenceSpeech {
    private let recognizer: SFSpeechRecognizer?
    package init(locale: Locale) { recognizer = SFSpeechRecognizer(locale: locale) }
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    private var origin = 0.0
    private var next = 0.0
    private var marker = -1.0
    private var epoch = 0
    private var retryAt = 0.0
    private var endpoint = SpeechEndpoint()
    private var draining = false
    package var onStatus: ((String) -> Void)?
    package var onWords: (([TimedSpeech]) -> Void)?
    package var onReference: ((Double) -> Void)?

    package static func reference(_ segments: [(String, Double, Double)]) -> Double? {
        for (word, time, duration) in segments.reversed() {
            guard time.isFinite, time >= 0, duration > 0 else { continue }
            if ["this", "that", "here", "there", "these", "those"].contains(
                word.lowercased().trimmingCharacters(in: .punctuationCharacters)
            ) { return time }
            if let index = word.firstIndex(where: { "这這那".contains($0) }) {
                let offset = Double(word.distance(from: word.startIndex, to: index)) / Double(word.count)
                return time + duration * offset
            }
        }
        return nil
    }

    package func feed(_ data: Data, at time: Double) {
        guard time >= retryAt, time.isFinite, !data.isEmpty, let recognizer else { return }
        let live = onWords != nil
        let voice = live && SpeechEndpoint.active(data)
        if draining && !voice { return }
        if draining || abs(time - next) > 0.15 || time - origin > 48 { stop() }
        if request == nil {
            guard recognizer.supportsOnDeviceRecognition else {
                retryAt = time + 2
                onStatus?("unavailable")
                return
            }
            origin = time
            onStatus?("audio")
            let audio = AppleOnDeviceSpeech.request()
            audio.shouldReportPartialResults = true
            request = audio
            let token = epoch
            task = recognizer.recognitionTask(with: audio) { [weak self] result, error in
                let parts = result?.bestTranscription.segments.map { ($0.substring, $0.timestamp, $0.duration) } ?? []
                let at = Self.reference(parts)
                let suffix = Array(parts.suffix(64))
                let ended = result?.isFinal == true || error != nil
                DispatchQueue.main.async {
                    guard let self, token == self.epoch else { return }
                    if self.onWords != nil {
                        let recent = suffix.compactMap { word, t, length -> TimedSpeech? in
                            let stamp = self.origin + t
                            guard t.isFinite, length.isFinite, t >= 0, length > 0, length < 12,
                                  stamp >= self.next - 8, word.count <= 120 else { return nil }
                            return TimedSpeech(word, stamp, length)
                        }
                        if !recent.isEmpty {
                            self.onWords?(recent)
                        } else if !parts.isEmpty {
                            self.onStatus?("untimed")
                        }
                    }
                    if let at, self.origin + at > self.marker + 0.12 {
                        self.marker = self.origin + at
                        self.onReference?(self.marker)
                    }
                    if ended {
                        if error != nil { self.onStatus?("error") }
                        self.retryAt = self.next + (error == nil ? 0 : 1)
                        self.stop()
                    }
                }
            }
        }
        next = time + Double(data.count)/48_000
        if let buffer = AppleOnDeviceSpeech.buffer(data) {
            request?.append(buffer)
            if live && endpoint.feed(voiced: voice, duration: Double(data.count) / 48_000) {
                draining = true
                request?.endAudio()
            }
        }
    }

    package func stop() {
        epoch += 1
        draining = false
        endpoint = SpeechEndpoint()
        task?.cancel()
        task = nil
        request = nil
    }
}

import FreefallGaze
import AVFoundation
import AppKit

/// Device-free smoke check. The empty PCM fixture exercises container encoding only.
@MainActor
enum MovieCheck {
    static func run() {
        let temp = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        guard let pair = SampleReview.make(), let end = pair.end, let movie = try? TrialMovie(directory: temp),
            let left = VisualAnswer.crop(pair, display: CGSize(width: 1100, height: 700)),
            let card = NSBitmapImageRep(data: left), card.pixelsWide < 550, card.pixelsHigh < 440,
            let fmt = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 1),
            let blank = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: 4800)
        else { exit(2) }
        blank.frameLength = 4800
        memset(blank.floatChannelData![0], 0, 4800 * MemoryLayout<Float>.size)
        for i in 0..<15 {
            movie.image(i < 7 ? pair.word.bytes : end.bytes, at: Double(i) / 10)
            movie.audio(blank, at: Double(i) / 10)
            Thread.sleep(forTimeInterval: 0.06)
        }
        movie.endAudio()
        movie.finish { url in
            Task {
                defer { try? FileManager.default.removeItem(at: temp) }
                guard let url else {
                    try? FileManager.default.removeItem(at: temp)
                    exit(3)
                }
                let asset = AVURLAsset(url: url)
                let images = try? await asset.loadTracks(withMediaType: .video)
                let audio = try? await asset.loadTracks(withMediaType: .audio)
                let duration = try? await asset.load(.duration)
                let first = try? await AVAssetImageGenerator(asset: asset).image(at: .zero)
                let ok =
                    images?.count == 1 && audio?.count == 1 && (duration?.seconds ?? 0) > 1
                    && first?.image.width == 1280
                try? FileManager.default.removeItem(at: temp)
                print(ok ? "PASS: local movie, cropped chart, video, audio track" : "FAIL: export")
                exit(ok ? 0 : 4)
            }
        }
    }
}

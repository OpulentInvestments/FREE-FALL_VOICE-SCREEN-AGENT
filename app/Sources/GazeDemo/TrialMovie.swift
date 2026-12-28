import AVFoundation
import AppKit
import ImageIO

/// One user-requested take, using only the demo view and the existing microphone tap.
/// Never capture a desktop, a permission dialog, a camera image or another app.
final class TrialMovie: @unchecked Sendable {
    private let queue = DispatchQueue(label: "gaze.review.movie", qos: .userInitiated)
    private let writer: AVAssetWriter
    private let video: AVAssetWriterInput
    private let sound: AVAssetWriterInput
    private let adaptor: AVAssetWriterInputPixelBufferAdaptor
    private let url: URL
    private var closed = false
    private var audioWritten = false
    private var frames = 0
    private static let width = 1280, height = 800

    init(directory: URL) throws {
        try FileManager.default.createDirectory(
            at: directory, withIntermediateDirectories: true,
            attributes: [.posixPermissions: 0o700])
        url = directory.appendingPathComponent("Freefall-\(UUID().uuidString.prefix(8)).mov")
        writer = try AVAssetWriter(outputURL: url, fileType: .mov)
        video = AVAssetWriterInput(
            mediaType: .video,
            outputSettings: [
                AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: Self.width, AVVideoHeightKey: Self.height,
                AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 3_000_000],
            ])
        sound = AVAssetWriterInput(
            mediaType: .audio,
            outputSettings: [
                AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 48000, AVNumberOfChannelsKey: 1,
                AVEncoderBitRateKey: 96000,
            ])
        video.expectsMediaDataInRealTime = true
        sound.expectsMediaDataInRealTime = true
        adaptor = AVAssetWriterInputPixelBufferAdaptor(
            assetWriterInput: video,
            sourcePixelBufferAttributes: [
                kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
                kCVPixelBufferWidthKey as String: Self.width, kCVPixelBufferHeightKey as String: Self.height,
                kCVPixelBufferCGImageCompatibilityKey as String: true,
                kCVPixelBufferCGBitmapContextCompatibilityKey as String: true,
            ])
        guard writer.canAdd(video), writer.canAdd(sound) else { throw CocoaError(.fileWriteUnknown) }
        writer.add(video)
        writer.add(sound)
        guard writer.startWriting() else { throw writer.error ?? CocoaError(.fileWriteUnknown) }
        writer.startSession(atSourceTime: .zero)
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
    }

    func image(_ jpeg: Data, at t: Double) {
        queue.async { [self] in
            guard !closed, writer.status == .writing, video.isReadyForMoreMediaData, t >= 0,
                let src = CGImageSourceCreateWithData(jpeg as CFData, nil),
                let image = CGImageSourceCreateImageAtIndex(src, 0, nil),
                let pool = adaptor.pixelBufferPool
            else { return }
            var pixel: CVPixelBuffer?
            guard CVPixelBufferPoolCreatePixelBuffer(nil, pool, &pixel) == kCVReturnSuccess, let pixel else { return }
            CVPixelBufferLockBaseAddress(pixel, [])
            let w = Self.width
            let h = Self.height
            let info = CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.premultipliedFirst.rawValue
            guard
                let ctx = CGContext(
                    data: CVPixelBufferGetBaseAddress(pixel), width: w, height: h,
                    bitsPerComponent: 8, bytesPerRow: CVPixelBufferGetBytesPerRow(pixel),
                    space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: info)
            else {
                CVPixelBufferUnlockBaseAddress(pixel, [])
                return
            }
            ctx.setFillColor(red: 0.94, green: 0.965, blue: 0.967, alpha: 1)
            ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
            let dst = AVMakeRect(
                aspectRatio: CGSize(width: image.width, height: image.height),
                insideRect: CGRect(x: 0, y: 0, width: w, height: h))
            ctx.draw(image, in: dst)
            CVPixelBufferUnlockBaseAddress(pixel, [])
            if adaptor.append(pixel, withPresentationTime: CMTime(seconds: t, preferredTimescale: 600)) { frames += 1 }
        }
    }

    /// Copy data out of the short-lived tap buffer before returning to AVAudioEngine.
    func audio(_ pcm: AVAudioPCMBuffer, at time: Double) {
        guard time >= 0, pcm.frameLength > 0 else { return }
        let rate = Int32(pcm.format.sampleRate)
        var timing = CMSampleTimingInfo(
            duration: CMTime(value: 1, timescale: rate),
            presentationTimeStamp: CMTime(seconds: time, preferredTimescale: rate), decodeTimeStamp: .invalid)
        var sample: CMSampleBuffer?
        guard
            CMSampleBufferCreate(
                allocator: kCFAllocatorDefault, dataBuffer: nil, dataReady: false,
                makeDataReadyCallback: nil, refcon: nil, formatDescription: pcm.format.formatDescription,
                sampleCount: Int(pcm.frameLength), sampleTimingEntryCount: 1, sampleTimingArray: &timing,
                sampleSizeEntryCount: 0, sampleSizeArray: nil, sampleBufferOut: &sample) == noErr,
            let sample,
            CMSampleBufferSetDataBufferFromAudioBufferList(
                sample, blockBufferAllocator: kCFAllocatorDefault,
                blockBufferMemoryAllocator: kCFAllocatorDefault, flags: 0, bufferList: pcm.audioBufferList) == noErr,
            CMSampleBufferSetDataReady(sample) == noErr
        else { return }
        queue.async { [self] in
            guard !closed, writer.status == .writing, sound.isReadyForMoreMediaData else { return }
            if sound.append(sample) { audioWritten = true }
        }
    }

    func endAudio() {
        queue.async { [self] in
            if !closed && writer.status == .writing { sound.markAsFinished() }
        }
    }

    func finish(_ done: @escaping (URL?) -> Void) {
        queue.async { [self] in
            guard !closed else { return }
            closed = true
            guard frames > 1, audioWritten, writer.status == .writing else {
                if writer.status == .writing { writer.cancelWriting() }
                try? FileManager.default.removeItem(at: url)
                return done(nil)
            }
            video.markAsFinished()
            writer.finishWriting { [self] in
                if writer.status == .completed {
                    done(url)
                } else {
                    try? FileManager.default.removeItem(at: url)
                    done(nil)
                }
            }
        }
    }

    func discard() {
        queue.sync {
            guard !closed else { return }
            closed = true
            if writer.status == .writing { writer.cancelWriting() }
            try? FileManager.default.removeItem(at: url)
        }
    }
}

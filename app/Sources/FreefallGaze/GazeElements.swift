import Foundation
import FreefallClient
import FreefallCore
import Vision

/// One in-flight masked JPEG and one replaceable pending frame. Results
/// never block Live and only attach to the original pixels or an exact repeat.
@MainActor package final class GazeElements {
    private let worker = DispatchQueue(label: "freefall.gaze.geometry", qos: .utility)
    private var busy = false
    private var pending: CapturedFrame?
    private var cached: (Data, [GazeElement])?
    private var epoch = 0
    private var lastDetection = -Double.infinity

    package init() {}

    package func reset() {
        epoch += 1
        pending = nil
        cached = nil
        lastDetection = -.infinity
    }

    package func observe(_ frame: CapturedFrame, deliver: @escaping (UInt32, [GazeElement]) -> Void) {
        guard !frame.cropped, frame.windows == nil, !frame.jpeg.isEmpty else { reset(); return }
        if let cached, cached.0 == frame.jpeg {
            pending = nil
            deliver(frame.seq, cached.1)
            return
        }
        if busy { pending = frame; return }
        guard frame.ts - lastDetection >= 0.24 else { return }
        lastDetection = frame.ts
        busy = true
        let token = epoch
        worker.async { [weak self] in
            let boxes = autoreleasepool { Self.detect(frame.jpeg) }
            DispatchQueue.main.async {
                guard let self else { return }
                self.busy = false
                if self.epoch == token {
                    self.cached = (frame.jpeg, boxes)
                    deliver(frame.seq, boxes)
                }
                if let next = self.pending {
                    self.pending = nil
                    self.observe(next, deliver: deliver)
                }
            }
        }
    }

    /// Recognize lines, individual words and card-like shapes. No recognized
    /// strings leave this worker. Apple Vision uses a bottom-left origin.
    nonisolated package static func detect(_ data: Data) -> [GazeElement] {
        let text = VNRecognizeTextRequest()
        text.recognitionLevel = .fast
        text.usesLanguageCorrection = false
        text.minimumTextHeight = 0.008
        let rects = VNDetectRectanglesRequest()
        rects.minimumAspectRatio = 0.08
        rects.minimumConfidence = 0.55
        rects.maximumObservations = 24
        rects.minimumSize = 0.035
        let handler = VNImageRequestHandler(data: data, options: [:])
        do { try handler.perform([rects, text]) } catch { return [] }
        var boxes = (rects.results ?? []).map { GazeElement("block", $0.boundingBox) }
        let lines = Array((text.results ?? []).prefix(110))
        boxes += lines.map { GazeElement("line", $0.boundingBox) }
        var words = [CGRect]()
        for line in lines {
            guard boxes.count + words.count < 320, let item = line.topCandidates(1).first, item.confidence >= 0.35 else { continue }
            let string = item.string
            string.enumerateSubstrings(in: string.startIndex..<string.endIndex, options: .byWords) { _, range, _, stop in
                guard boxes.count + words.count < 320 else { stop = true; return }
                if let bounds = try? item.boundingBox(for: range) {
                    words.append(bounds.boundingBox)
                }
            }
        }
        // Fast OCR can return only the last few letters of a large label.
        // Accurate Vision can instead report a whole line for every word.
        // Restrict it to standalone labels on sparse screens, off the audio path.
        if lines.count <= 24 {
            let labels = VNRecognizeTextRequest()
            labels.recognitionLevel = .accurate
            labels.minimumTextHeight = 0.028
            labels.usesLanguageCorrection = false
            if (try? handler.perform([labels])) != nil {
                for line in (labels.results ?? []).prefix(24) {
                    guard let item = line.topCandidates(1).first, item.confidence >= 0.5 else { continue }
                    let title = item.string
                    var count = 0
                    title.enumerateSubstrings(in: title.startIndex..<title.endIndex, options: .byWords) { _, _, _, _ in
                        count += 1
                    }
                    if count == 1 { refine(line.boundingBox, in: &words) }
                }
            }
        }
        boxes += words.prefix(320 - boxes.count).map { GazeElement("word", $0) }
        return boxes
    }

    nonisolated static func refine(_ label: CGRect, in words: inout [CGRect]) {
        let hits = words.indices.filter { words[$0].intersects(label) }
        guard let i = hits.first else { words.append(label); return }
        // Never turn two independently detected words into a single target.
        let part = words[i]
        guard hits.count == 1, label.width > part.width * 1.15,
              label.contains(CGPoint(x: part.midX, y: part.midY)) else { return }
        words[i] = label
    }
}

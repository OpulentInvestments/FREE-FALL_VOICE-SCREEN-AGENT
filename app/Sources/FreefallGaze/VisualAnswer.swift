import AppKit
import FreefallClient
import FreefallGazeCore

/// Both callers require explicit opt-in.
/// Never follow a redirect with an API key or a user's image.
private final class NoRedirection: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession, task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) { completionHandler(nil) }
}

package enum VisualAnswer {
    package static func crop(_ pair: WordReview.Pair, display: CGSize) -> Data? {
        let layout = ChartLayout(size: display)
        guard let p = pair.word.point, let rect = layout.chart(for: p),
            let image = NSBitmapImageRep(data: pair.word.bytes)?.cgImage
        else { return nil }
        let side = rect == layout.left ? "左" : "右"
        if let named = pair.timing.namedSide, named != side, named != (rect == layout.left ? "left" : "right") {
            return nil
        }
        let w = CGFloat(image.width)
        let h = CGFloat(image.height)
        guard abs(w / h - display.width / display.height) < 0.01 else { return nil }
        let scaled = rect.applying(CGAffineTransform(scaleX: w / display.width, y: h / display.height)).insetBy(
            dx: 1, dy: 1
        ).integral
        guard let card = image.cropping(to: scaled),
            let context = CGContext(
                data: nil, width: card.width,
                height: card.height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        context.draw(card, in: CGRect(origin: .zero, size: scaled.size))
        let radius = w / 12
        let ring = CGRect(
            x: p.x * w - scaled.minX - radius, y: scaled.maxY - p.y * h - radius, width: radius * 2, height: radius * 2)
        context.setLineWidth(4)
        context.setStrokeColor(red: 0, green: 0.76, blue: 0.87, alpha: 1)
        context.strokeEllipse(in: ring)
        guard let marked = context.makeImage() else { return nil }
        return NSBitmapImageRep(cgImage: marked).representation(using: .jpeg, properties: [.compressionFactor: 0.91])
    }

    package static func reply(_ question: String, crop: Data) async -> String {
        guard let key = KeychainStore.read(account: "DEEPSEEK_API_KEY"), !key.isEmpty else {
            return demoText(
                "Couldn’t read the DeepSeek key in Freefall. No image was sent.", "未能读取 Freefall 的 DeepSeek 密钥。没有发送图片。")
        }
        let config = URLSessionConfiguration.ephemeral
        config.urlCache = nil
        config.httpCookieStorage = nil
        config.urlCredentialStorage = nil
        config.timeoutIntervalForResource = 18
        let client = URLSession(configuration: config, delegate: NoRedirection(), delegateQueue: nil)
        defer { client.invalidateAndCancel() }
        do {
            try Task.checkCancellation()
            var request = try ChartRequest.make(question: question, markedCrop: crop)
            request.setValue("Bearer " + key, forHTTPHeaderField: "Authorization")
            let (data, response) = try await client.data(for: request)
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            guard status == 200 else {
                switch status {
                case 401: return demoText("Check your DeepSeek key in Freefall.", "密钥无效，请检查 Freefall 设置。")
                case 402: return demoText("Insufficient DeepSeek credit.", "DeepSeek 账户余额不足。")
                case 429: return demoText("Too many requests. Try again later.", "请求过于频繁，请稍后再试。")
                default: return demoText("DeepSeek request failed (HTTP \(status)).", "DeepSeek 请求未成功（HTTP \(status)）。")
                }
            }
            struct Reply: Decodable {
                struct Choice: Decodable {
                    struct Message: Decodable { let content: String }
                    let message: Message
                }
                let choices: [Choice]
            }
            let responseText = try JSONDecoder().decode(Reply.self, from: data).choices.first?.message.content
                .trimmingCharacters(in: .whitespacesAndNewlines)
            guard let answer = responseText, !answer.isEmpty else {
                return demoText("The model returned no text.", "模型未返回文字。")
            }
            return answer
        } catch { return demoText("Couldn’t get a reply. Check your connection and try again.", "未能取得回答。请检查网络或稍后重试。") }
    }
}

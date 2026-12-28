import AppKit
import SwiftUI
import FreefallCore

extension GazeReview {
    func open() {
        if window == nil {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 940, height: 646),
                             styleMask: [.titled, .closable, .resizable, .miniaturizable],
                             backing: .buffered, defer: false)
            w.title = "Freefall   ·   Gaze Live 调试台"
            w.sharingType = .none
            w.isReleasedWhenClosed = false
            w.minSize = NSSize(width: 830, height: 540)
            let host = NSHostingView(rootView: GazeReviewView(review: self))
            host.sizingOptions = []
            w.contentView = host
            w.center()
            window = w
        }
        NSApp.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
    }
}

struct ReviewToggle: View {
    @ObservedObject var review: GazeReview
    var body: some View {
        Toggle("记录本机问答", isOn: Binding(get: { review.enabled }, set: { on in
            if on { review.enable() } else { review.disable() }
        })).toggleStyle(.switch).controlSize(.small)
    }
}

struct GazeReviewSettings: View {
    @ObservedObject var review: GazeReview
    var body: some View {
        HStack {
            Button("打开调试台") { review.open() }
            Spacer()
            Text(review.status + " · " + String(review.rows.count) + " 轮")
                .font(T.callout).foregroundStyle(P.ink2)
        }
    }
}

struct GazeReviewView: View {
    @ObservedObject var review: GazeReview
    @ViewState private var clearing = false
    @ViewState private var picture = 0

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Image(systemName: "eye.fill").font(.title2).foregroundStyle(P.canopy)
                VStack(alignment: .leading, spacing: 4) {
                    Text(review.status).font(.headline)
                    Text("视线 Live 的对话转写、请求图和落点仅在本机保留 7 天。最近 24 张候选图退出即清除。")
                        .font(.caption).foregroundStyle(.secondary)
                }
                Spacer()
                ReviewToggle(review: review)
                Button("清空…") { clearing = true }
            }.padding(16)
            Divider()
            if !review.warning.isEmpty { Text(review.warning).foregroundStyle(.red).padding(6) }
            HStack(spacing: 0) {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text("提问记录  \(review.rows.count)").font(.headline)
                        Spacer()
                        Button(review.selected == nil ? "定格" : "跟随最新") {
                            if review.selected != nil { review.follow() }
                            else if let row = review.current { review.pin(row.id) }
                        }.disabled(review.rows.isEmpty).controlSize(.small)
                    }.padding(.horizontal, 14).padding(.top, 14)
                    ScrollView {
                        LazyVStack(spacing: 4) {
                            ForEach(review.rows) { row in
                                Button {
                                    review.pin(row.id)
                                } label: {
                                    VStack(alignment: .leading, spacing: 6) {
                                        HStack {
                                            Text(row.date, format: .dateTime.month().day().hour().minute().second())
                                            Spacer()
                                            Text("#\(row.turn)")
                                        }.font(.caption).monospacedDigit().foregroundStyle(.secondary)
                                        Text(row.question ?? (row.stage == "talk" ? "普通对话" : "语音片段"))
                                            .lineLimit(2).fontWeight(.medium)
                                        Text(GazeReviewTurn.label(row.stage))
                                            .font(.caption).foregroundStyle(row.reason == nil ? P.canopy : P.hold)
                                    }.frame(maxWidth: .infinity, alignment: .leading).padding(10)
                                    .background(review.current?.id == row.id ? P.canopy.opacity(0.12) : .clear,
                                                in: RoundedRectangle(cornerRadius: 9)).contentShape(Rectangle())
                                }.buttonStyle(.plain)
                            }
                        }.padding(8)
                    }
                    Divider()
                    VStack(alignment: .leading, spacing: 6) {
                        Text("当前内屏落点").font(.caption).foregroundStyle(.secondary)
                        GeometryReader { size in
                            ZStack {
                                RoundedRectangle(cornerRadius: 6).fill(Color.secondary.opacity(0.09))
                                if let point = review.position {
                                    Circle().stroke(Color.cyan, lineWidth: 2).frame(width: 25, height: 25)
                                        .position(x: point.x * size.size.width, y: point.y * size.size.height)
                                } else {
                                    Text("暂无匹配").font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }.frame(height: 106)
                        Text(review.signal).font(.caption).monospacedDigit()
                    }.padding(14)
                }.frame(width: 236).background(Color(nsColor: .controlBackgroundColor))
                Divider()
                if let row = review.current {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 14) {
                            Text(row.question ?? GazeReviewTurn.label(row.stage)).font(.title2.bold()).textSelection(.enabled)
                            HStack(spacing: 8) {
                                Text(GazeReviewTurn.label(row.stage)).fontWeight(.medium)
                                Text(row.visual ? "识图请求已发起" : "尚无发图记录")
                                if let ms = row.elapsed { Text("识图流程 \(ms) ms") }
                            }.font(.callout).foregroundStyle(P.canopy)
                            if let error = row.reason {
                                Text(GazeReviewTurn.hint(error, chinese: true) + "  ·  " + error)
                                    .foregroundStyle(P.hold).textSelection(.enabled)
                            }
                            if let preview = review.candidate(for: row) {
                                VStack(alignment: .leading, spacing: 6) {
                                    Text("本机候选图  ·  仅内存").font(.headline)
                                    ReviewPicture(p: preview, freeze: { review.pin(row.id) })
                                        .id("candidate-\(row.id)-\(preview.seq)")
                                    Text(timing(row, preview)).font(.callout).monospacedDigit().textSelection(.enabled)
                                }
                            } else if row.candidateSeq != nil {
                                Text("候选图已从内存清除。").foregroundStyle(.secondary)
                            }
                            if !row.pictures.isEmpty {
                                let index = min(picture, row.pictures.count - 1)
                                let p = row.pictures[index]
                                HStack {
                                    Text("DeepSeek 请求图  \(index + 1) / \(row.pictures.count)").font(.headline)
                                    if row.cited.contains(index + 1) { Text("模型引用").foregroundStyle(P.canopy) }
                                    Spacer()
                                    Button("上一张") { review.pin(row.id); picture = index - 1 }.disabled(index == 0)
                                    Button("下一张") { review.pin(row.id); picture = index + 1 }.disabled(index + 1 >= row.pictures.count)
                                }
                                ReviewPicture(p: p, freeze: { review.pin(row.id) }).id("\(row.id)-\(index)")
                                Text(timing(row, p)).font(.callout).monospacedDigit().textSelection(.enabled)
                            } else if row.omitted {
                                Text("请求图超出回看大小限制，未存图。")
                            } else if row.stage != "talk" {
                                Text("本轮开始时  ·  " + (row.sample ?? "未取得状态")).foregroundStyle(.secondary)
                                if let signal = row.signal {
                                    Text("匹配状态  ·  " + signal + "   近 30 秒可用读数 \(row.observations ?? 0)")
                                        .font(.callout).foregroundStyle(.secondary)
                                }
                            }
                            if let equal = row.candidateMatches {
                                Text(equal ? "最终候选与请求图一致 · 帧号、时间、图像字节" : "候选与请求图不一致")
                                    .font(.callout).foregroundStyle(equal ? P.canopy : Color.orange)
                            }
                            if let correction = row.correction { Text(correction).font(.caption).monospacedDigit() }
                            if let seq = row.candidateSeq {
                                Text("候选 #\(seq)  ·  落点相对参考时间 \(row.candidateOffset ?? 0) ms")
                                    .font(.callout).foregroundStyle(.secondary)
                                if let x = row.candidateX, let y = row.candidateY {
                                    Text(String(format: "候选位置  距左 %.1f%%  距上 %.1f%%", x * 100, y * 100))
                                        .font(.caption).monospacedDigit().foregroundStyle(.secondary)
                                }
                            }
                            if let onset = row.onset {
                                Text(String(format: "会话内开口 %.3f s    ", onset) + row.referenceDescription)
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                            if let ms = row.renderedMS {
                                Text("从开口到 Mac 渲染首段回复音频  \(ms) ms").font(.callout).monospacedDigit()
                                if let end = row.speechEnd, let onset = row.onset, end >= onset {
                                    let lag = ms - Int(((end - onset) * 1000).rounded())
                                    if lag >= 0 {
                                        Text("从估计说完到首段播放  \(lag) ms").font(.callout).monospacedDigit()
                                    }
                                }
                            }
                            if let text = row.answer { entry("DeepSeek 识图", text) }
                            if let text = row.reply {
                                entry(row.stage == "clarify" ? "Gemini 澄清转写" : "Gemini 回复转写", text)
                            }
                            Divider()
                            Text("本轮经过 · 相对后台收到语音").font(.headline)
                            Text(row.trace.joined(separator: "\n")).monospacedDigit().foregroundStyle(.secondary).textSelection(.enabled)
                        }.frame(maxWidth: .infinity, alignment: .leading).padding(22)
                    }
                    .id(row.id)
                    .onChange(of: row.id) { _, _ in picture = 0 }
                } else {
                    VStack(spacing: 16) {
                        Image(systemName: "viewfinder").font(.system(size: 36)).foregroundStyle(P.canopy)
                        Text(review.enabled ? "等待下一个问题" : "查看「这是啥」指向了哪里").font(.title2.bold())
                        Text(review.enabled ? "看向一个对象，问「这是啥？」。未匹配到画面也会记录原因。" : "打开「记录本机问答」才能保存之后的提问。")
                            .multilineTextAlignment(.center).lineSpacing(5).foregroundStyle(.secondary)
                        Text("仅记录已开启视线辅助的 Live。打开调试台不会启动相机、麦克风或识图。")
                            .font(.caption).foregroundStyle(.secondary)
                    }.frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            if !review.note.isEmpty { Divider(); Text(review.note).padding(8) }
        }
        .tint(P.canopy)
        .alert("清空本机调试记录？", isPresented: $clearing) {
            Button("取消", role: .cancel) {}
            Button("清空", role: .destructive) { review.clear() }
        } message: { Text("只删除调试台保存的局部图和记录，保留校准和应用配置。") }
    }

    func entry(_ title: String, _ text: String) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(title).font(.headline)
            Text(text).textSelection(.enabled).lineSpacing(3)
        }
    }

    func timing(_ row: GazeReviewTurn, _ p: GazeReviewEvent.Picture) -> String {
        let t = row.reference ?? row.word ?? row.onset
        let offset = t.map { String(format: "    相对参考点 %+.0f ms", (p.eye - $0) * 1000) } ?? ""
        return String(format: "第 %d 帧    内屏落点 %.0f%%, %.0f%%    视线比画面晚 %.0f ms",
                      p.seq, p.x * 100, p.y * 100, (p.eye - p.screen) * 1000) + offset
            + (p.basis == "heartbeat" ? "    静态画面重发" : "")
    }
}

private struct ReviewPicture: View {
    let p: GazeReviewEvent.Picture
    let freeze: () -> Void
    @ViewState private var target: CGPoint?
    var body: some View {
        VStack(spacing: 6) {
            if let image = NSImage(data: p.jpeg) {
                Image(nsImage: image).resizable().aspectRatio(contentMode: .fit)
                    .frame(maxWidth: 560, maxHeight: 302)
                    .overlay {
                        GeometryReader { proxy in
                            let r = min(proxy.size.width / Double(p.width), proxy.size.height / Double(p.height))
                            let w = Double(p.width) * r, h = Double(p.height) * r
                            let ox = (proxy.size.width - w) / 2, oy = (proxy.size.height - h) / 2
                            if let target {
                                Circle().fill(Color.orange).frame(width: 10, height: 10)
                                    .position(x: ox + target.x * w, y: oy + target.y * h)
                            }
                            Color.clear.contentShape(Rectangle()).onTapGesture { point in
                                let x = (point.x - ox) / w, y = (point.y - oy) / h
                                guard (0...1).contains(x), (0...1).contains(y) else { return }
                                freeze()
                                target = CGPoint(x: x, y: y)
                            }
                        }
                    }
                if let target {
                    let distance = hypot((target.x - p.cx) * Double(p.width), (target.y - p.cy) * Double(p.height))
                    let radius = p.radius * Double(min(p.width, p.height))
                    Text(String(format: "目标距青圈中心 %.0f 图像像素 · %.2f 个半径", distance, distance / radius)).font(.caption)
                } else {
                    Text("青圈是估计位置，点击原本想指的位置可测偏差。标记仅在本窗口显示。").font(.caption).foregroundStyle(.secondary)
                }
            }
        }.frame(maxWidth: .infinity)
    }
}

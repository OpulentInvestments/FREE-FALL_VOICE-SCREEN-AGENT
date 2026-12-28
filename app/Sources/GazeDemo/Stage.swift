import FreefallGaze
import FreefallGazeCore
import SwiftUI

private let ink = Color(red: 0.075, green: 0.16, blue: 0.22)
private let teal = Color(red: 0.0, green: 0.38, blue: 0.38)
private let fog = Color(red: 0.94, green: 0.965, blue: 0.967)
private let coral = Color(red: 0.82, green: 0.33, blue: 0.17)

struct Charts: View {
    let page: Int
    var compact = false

    private func chart(_ a: Bool) -> some View {
        let color = a ? teal : coral
        let values: [Double] =
            a ? [0.70, 0.63, 0.68, 0.41, 0.54, 0.26, 0.14] : [0.16, 0.48, 0.40, 0.67, 0.48, 0.57, 0.79]
        return VStack(alignment: .leading, spacing: compact ? 6 : 14) {
            HStack {
                Text(
                    a
                        ? demoText("A    ·    Visits", "A    ·    访问量")
                        : demoText("B    ·    Sign-ups", "B    ·    注册量")
                ).font(.title2.bold())
                Spacer()
                Image(systemName: a ? "arrow.up.right" : "arrow.down.right")
            }.foregroundStyle(color)
            Text(a ? "\(1240 + 37 * page)" : "\(386 - 9 * page)")
                .font(.system(size: compact ? 34 : 50, weight: .medium, design: .rounded)).monospacedDigit()
            GeometryReader { box in
                let w = box.size.width
                let h = box.size.height
                let pts = values.enumerated().map { i, v in
                    CGPoint(
                        x: w * CGFloat(i) / 6, y: h * (v + (i == 6 ? (a ? -1 : 1) * Double(page) * 0.012 : 0)))
                }
                ZStack {
                    Path { p in
                        for y in [0.0, 0.33, 0.66, 1.0] {
                            p.move(to: CGPoint(x: 0, y: y * h))
                            p.addLine(to: CGPoint(x: w, y: y * h))
                        }
                    }.stroke(ink.opacity(0.10), style: StrokeStyle(lineWidth: 1, dash: [5, 4]))
                    Path { p in
                        p.addLines(pts)
                        p.addLine(to: CGPoint(x: w, y: h))
                        p.addLine(to: CGPoint(x: 0, y: h))
                        p.closeSubpath()
                    }.fill(
                        LinearGradient(
                            colors: [color.opacity(0.23), color.opacity(0.01)], startPoint: .top,
                            endPoint: .bottom))
                    Path { $0.addLines(pts) }.stroke(
                        color, style: StrokeStyle(lineWidth: 4, lineJoin: .round))
                    ForEach(pts.indices, id: \.self) { i in
                        Circle().fill(.white).stroke(color, lineWidth: 3).frame(width: 9, height: 9).position(
                            pts[i])
                    }
                }
            }
            HStack {
                Text(demoText("Mon", "周一"))
                Spacer()
                Text(demoText("Sun", "周日"))
            }.foregroundStyle(.secondary)
        }.padding(compact ? 18 : 30).background(.white, in: RoundedRectangle(cornerRadius: 24))
    }

    var body: some View {
        HStack(spacing: 32) {
            chart(true)
            chart(false)
        }.foregroundStyle(ink)
    }
}

struct ReadingPage: View {
    let page: Int
    let status: String
    var body: some View {
        GeometryReader { g in
            let layout = ChartLayout(size: g.size)
            ZStack {
                fog
                VStack(spacing: 12) {
                    HStack {
                        Label(
                            demoText("FREEFALL    /    GAZE + VOICE", "FREEFALL   /   视线与语音"), systemImage: "eye"
                        )
                        .font(.headline)
                        Spacer()
                        Text(demoText("Sample data", "示例数据"))
                    }.foregroundStyle(teal)
                    Text(status).font(.title2.weight(.semibold)).lineLimit(2).frame(height: 56)
                    Spacer()
                }.padding(.horizontal, 44).padding(.top, 30)
                Charts(page: page).frame(width: g.size.width - 88, height: layout.left.height)
            }.frame(width: g.size.width, height: g.size.height)
        }.foregroundStyle(ink).preferredColorScheme(.light)
    }
}

/// Keep the preview overlay out of the unmarked evidence. The movie captures the
/// whole demo view. The model receives one crop from the clean inner view.
private struct EvidenceView: NSViewRepresentable {
    let page: Int
    let status: String
    let demo: Experiment
    func makeNSView(context: Context) -> NSHostingView<ReadingPage> {
        let view = NSHostingView(rootView: ReadingPage(page: page, status: status))
        view.sizingOptions = []
        demo.cleanSnapshot = { [weak view] in
            guard let view else { return nil }
            return autoreleasepool { WindowImage.jpeg(view) }
        }
        return view
    }
    func updateNSView(_ view: NSHostingView<ReadingPage>, context: Context) {
        if view.rootView.page != page || view.rootView.status != status {
            view.rootView = ReadingPage(page: page, status: status)
        }
    }
}

/// One visual cue in the live preview and in the selected frame. The tag
/// stays inside the view, separate from the clean image sent to the cropper.
private struct GazeMarker: View {
    let point: CGPoint
    var compact = false

    var body: some View {
        GeometryReader { box in
            let w = box.size.width
            let h = box.size.height
            let r = w / 12
            let x = point.x * w
            let y = point.y * h
            let tagWidth = min(w, compact ? 134 : 172)
            let tagHeight: CGFloat = compact ? 25 : 32
            let above = y - r
            let labelY = above >= tagHeight / 2 + 4 ? above : y + r
            Circle().fill(Color.cyan.opacity(0.09)).stroke(.white, lineWidth: compact ? 5 : 6)
                .overlay(Circle().stroke(Color.cyan, lineWidth: 3))
                .frame(width: r * 2, height: r * 2)
                .position(x: x, y: y)
                .accessibilityHidden(true)
            Label(demoText("Estimated gaze", "视线落点（估计）"), systemImage: "eye.fill")
                .font(.system(size: compact ? 13 : 16, weight: .semibold))
                .lineLimit(1).minimumScaleFactor(0.78).foregroundStyle(.white)
                .frame(width: tagWidth, height: tagHeight)
                .background(teal, in: Capsule())
                .overlay(Capsule().stroke(Color.cyan, lineWidth: 1.5))
                .position(
                    x: min(max(x, tagWidth / 2), w - tagWidth / 2),
                    y: min(max(labelY, tagHeight / 2), h - tagHeight / 2))
        }.clipped().allowsHitTesting(false)
    }
}

struct Stage: View {
    @ObservedObject var demo: Experiment

    var body: some View {
        ZStack {
            fog.ignoresSafeArea()
            switch demo.phase {
            case .home, .permission: home
            case .dots: calibration
            case .ready, .listening, .processing:
                EvidenceView(page: 0, status: demo.status, demo: demo)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .overlay {
                        if let p = demo.halo {
                            GazeMarker(point: p).animation(.easeOut(duration: 0.09), value: p)
                        }
                    }
                VStack {
                    Spacer()
                    HStack(spacing: 18) {
                        if demo.recording {
                            Label(
                                demo.useCloud
                                    ? demoText("Recording · DeepSeek Flash", "录制中 · DeepSeek Flash")
                                    : demoText("Recording · Local only", "录制中 · 仅本机"),
                                systemImage: "record.circle.fill"
                            ).foregroundStyle(.red)
                        }
                        Button(demoText("Cancel   Esc", "取消   Esc")) { demo.reset() }
                        if demo.phase == .listening {
                            Button(demoText("Done speaking", "说完了")) { demo.finishVoice() }.buttonStyle(
                                .borderedProminent)
                        }
                    }.padding(.bottom, 26)
                }
            case .retry:
                VStack(spacing: 22) {
                    Text(demoText("Let’s try that again", "这次没有对上")).font(.largeTitle.bold())
                    if !demo.heard.isEmpty {
                        Text(demoText("Heard “", "听到「") + demo.heard + demoText("”", "」")).font(.title2)
                    }
                    Text(demo.status)
                    Text(demoText("Capture stopped. No image was sent. ", "采集已停止。没有发图。") + demo.saveIssue)
                        .foregroundStyle(.secondary)
                    modelControl
                    HStack {
                        Button(demoText("Back", "返回")) { demo.reset() }
                        Button(demoText("Try again", "再试一次")) { demo.start(.question) }
                        Button(recordTitle) { demo.start(.question, record: true) }.buttonStyle(
                            .borderedProminent)
                    }.controlSize(.large)
                }.frame(maxWidth: 750).padding(38).background(
                    .white, in: RoundedRectangle(cornerRadius: 24))
            case .review:
                if let pair = demo.pair { review(pair) }
            }
        }.foregroundStyle(ink).tint(teal).preferredColorScheme(.light)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var recordTitle: String {
        demo.useCloud
            ? demoText("Record with AI", "录制这一次 · 含回答") : demoText("Record locally", "录制这一次 · 仅本机")
    }

    private var modelControl: some View {
        HStack(spacing: 16) {
            Toggle(
                demo.phase == .home
                    ? demoText("DeepSeek Flash answers", "DeepSeek Flash 回答")
                    : demoText("Use DeepSeek Flash next time", "下一轮用 DeepSeek Flash 回答"), isOn: $demo.useCloud
            )
            .toggleStyle(.switch).disabled(demo.phase == .permission)
            Text(
                demo.useCloud
                    ? demoText(
                        "Sends your question and one marked chart to DeepSeek. Charges may apply. Audio stays on this Mac.",
                        "提问时仅发送问题和带圈的图表局部，可能计费。原声留在本机。")
                    : demoText("Local review only. Turn on DeepSeek Flash for an answer.", "当前仅本机回看，不会请求模型。")
            )
            .foregroundStyle(.secondary).font(.callout)
        }
    }

    private var home: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack {
                Label("FREEFALL   /   GAZE", systemImage: "eye").font(.headline).foregroundStyle(teal)
                Spacer()
                Text(demoText("Camera and mic off", "当前未采集    ·    相机和麦克风已关闭")).foregroundStyle(.secondary)
            }
            Text(demoText("What’s this?", "这个是什么？")).font(.system(size: 32, weight: .bold))
            Text(
                demoText(
                    "Look at one chart and ask “What’s this?” The ring shows where Freefall thinks you’re looking.",
                    "看着一张图，问「这个是什么？」青圈会标出估计的视线落点。")
            )
            .font(.title3).foregroundStyle(.secondary)
            Charts(page: 0, compact: true).frame(minHeight: 170, maxHeight: 206)
            HStack {
                VStack(alignment: .leading, spacing: 7) {
                    Text(
                        demo.profile == nil
                            ? demoText("Start with nine dots", "第一步    ·    九点校准")
                            : (demo.profile?.trim == nil
                                ? demoText("Calibration ready", "九点校准可用")
                                : demoText("Fine-tuning applied", "九点校准和五点微调可用"))
                    ).font(.headline)
                    Text(
                        demo.modelURL == nil
                            ? demoText("Only the fitted settings are saved locally.", "仅保存本机拟合参数，可随时删除。")
                            : demoText("Custom model    ·    Session only", "自备模型   ·   校准仅本次有效")
                    )
                    .foregroundStyle(.secondary)
                }
                Spacer()
                if demo.profile != nil {
                    Button(demoText("Recalibrate", "重新校准")) { demo.start(.fit) }
                    Button(demoText("Fine-tune", "五点微调")) { demo.start(.trim) }
                    if demo.profile?.trim != nil { Button(demoText("Undo", "撤销微调")) { demo.removeTrim() } }
                    Button(demoText("Delete", "删除校准")) {
                        demo.save(nil)
                        demo.reset(demoText("Calibration deleted.", "已删除校准。"))
                    }
                }
            }.padding(16).background(.white, in: RoundedRectangle(cornerRadius: 16))
            modelControl
            Text(
                demo.status.isEmpty
                    ? demoText(
                        "Record saves this window and your voice to Movies. Ask without recording skips the video. Esc cancels.",
                        "「录制这一次」将演示窗口和你的原声保存到本机影片。普通提问不保存视频。Esc 取消。") : demo.status
            )
            .lineLimit(3).foregroundStyle(demo.status.isEmpty ? ink.opacity(0.7) : teal)
            .frame(minHeight: 24, alignment: .leading)
            HStack {
                if demo.phase == .permission {
                    Button(demoText("Cancel", "取消")) { demo.reset() }
                } else {
                    Button(demoText("Offline example", "先看离线样例")) {
                        guard let pair = SampleReview.make() else {
                            return demo.reset(demoText("Couldn’t load the sample.", "无法生成样例图。"))
                        }
                        demo.review(pair, example: true)
                    }
                    Spacer()
                    if demo.profile != nil {
                        Button {
                            demo.start(.question, record: true)
                        } label: {
                            Label(recordTitle, systemImage: "record.circle")
                        }.foregroundStyle(coral)
                    }
                    Button(
                        demo.profile == nil
                            ? demoText("Calibrate", "开始九点校准") : demoText("Ask without recording", "开始提问")
                    ) {
                        demo.start(demo.profile == nil ? .fit : .question)
                    }.buttonStyle(.borderedProminent)
                }
            }.controlSize(.large)
        }.padding(.horizontal, 42).padding(.vertical, 28)
    }

    private var calibration: some View {
        GeometryReader { proxy in
            if let p = demo.cue {
                let color: Color = demo.accepted ? .green : .blue
                Circle().fill(color).frame(width: 18, height: 18)
                    .overlay(Circle().stroke(color.opacity(0.38), lineWidth: 3).padding(-12))
                    .position(x: p.x * proxy.size.width, y: p.y * proxy.size.height)
            }
            VStack(spacing: 10) {
                Text(demo.counter).font(.headline.monospacedDigit()).foregroundStyle(teal)
                Text(demo.status).foregroundStyle(.secondary)
                HStack {
                    Button(demoText("Retry this dot later", "稍后补这个点")) { demo.skip() }.disabled(demo.accepted)
                    Button(demoText("Exit   Esc", "退出   Esc")) { demo.reset() }
                }
            }.position(x: proxy.size.width * 0.5, y: proxy.size.height * 0.70)
        }
    }

    private func panel(_ f: WordReview.Frame, label: String, at t: Double) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text(label).font(.headline)
                Spacer()
                Text(String(format: "#%d   %.3f s", f.number, f.time)).monospacedDigit().foregroundStyle(
                    teal)
            }
            if let image = NSImage(data: f.bytes) {
                Image(nsImage: image).resizable().aspectRatio(contentMode: .fit)
                    .overlay {
                        if let p = f.point, demo.markers {
                            GazeMarker(point: p, compact: true)
                        }
                    }.clipShape(RoundedRectangle(cornerRadius: 10)).frame(maxWidth: .infinity)
            } else {
                Text(demoText("Image unavailable", "原图无法解码"))
            }
            if demo.inspectTiming {
                Text(
                    String(
                        format: demoText("Frame %+.0f ms    ·    ", "画面 %+.0f ms    ·    "), (f.time - t) * 1000
                    )
                        + (f.gazeTime.map {
                            String(format: demoText("Gaze %+.0f ms", "视线 %+.0f ms"), ($0 - t) * 1000)
                        }
                            ?? demoText("Gaze unavailable", "缺少有效视线"))
                )
                .font(.callout.monospacedDigit()).foregroundStyle(.secondary)
            }
        }.frame(maxWidth: .infinity).padding(16).background(
            .white, in: RoundedRectangle(cornerRadius: 18))
    }

    private func review(_ pair: WordReview.Pair) -> some View {
        VStack(alignment: .leading, spacing: 20) {
            HStack {
                Text(
                    demo.simulated
                        ? demoText("OFFLINE EXAMPLE    /    Scripted timing and gaze", "离线样例    /    预设时间和视线")
                        : (demo.recording
                            ? demoText("RECORDING    /    Mic off", "正在录制    /    麦克风已关闭")
                            : demoText("REVIEW    /    Camera and mic off", "本轮原图    /    采集已关闭"))
                ).bold().foregroundStyle(teal)
                Spacer()
                if !demo.recording && !demo.saving {
                    Toggle(demoText("Compare timing", "对照句末"), isOn: $demo.inspectTiming).toggleStyle(.switch)
                }
                Toggle(demoText("Show gaze", "显示视线圈"), isOn: $demo.markers).toggleStyle(.switch)
            }
            Text("“\(pair.timing.text)”").font(.largeTitle.bold()).lineLimit(2)
            if demo.inspectTiming {
                Text(
                    String(
                        format: (pair.timing.estimated
                            ? demoText("Estimated reference %.3f s", "按开口估计 %.3f s")
                            : demoText("Reference %.3f s", "指代词约 %.3f s"))
                            + demoText(
                                "     →     End %.3f s     ·     Offsets are relative to each speech event",
                                "     →     句末约 %.3f s     ·     时间差相对各自的语音时刻"),
                        pair.timing.reference, pair.timing.end)
                ).foregroundStyle(.secondary)
            }
            HStack(spacing: 16) {
                panel(
                    pair.word,
                    label: pair.timing.estimated
                        ? demoText("Selected frame · Estimated timing", "选中画面 · 时间为估计值")
                        : demoText(
                            pair.timing.text.lowercased().contains("this")
                                ? "When I said “this”" : "At the reference word", "说到指代词时"),
                    at: pair.timing.reference)
                if demo.inspectTiming {
                    if let end = pair.end {
                        panel(end, label: demoText("End of the question", "说完整句话时"), at: pair.timing.end)
                    } else {
                        Text(
                            demoText(
                                "No matching end frame. The original reference frame is still available.",
                                "句末没有同步画面，已保留指代词原图。")
                        ).frame(maxWidth: .infinity)
                    }
                }
            }
            if !demo.answer.isEmpty {
                HStack(alignment: .center, spacing: 18) {
                    if let data = demo.submitted, let image = NSImage(data: data) {
                        Image(nsImage: image).resizable().scaledToFit().frame(width: 130, height: 84)
                    }
                    VStack(alignment: .leading, spacing: 5) {
                        Text(
                            demo.submitted == nil
                                ? demoText("Local review", "本机回看")
                                : demoText("DeepSeek Flash    ·    Frame #", "DeepSeek Flash    ·    请求图 #")
                                    + String(pair.word.number)
                        )
                        .font(.headline).foregroundStyle(teal)
                        Text(demo.answer).font(.title2).lineLimit(4).fixedSize(
                            horizontal: false, vertical: true)
                    }
                    Spacer()
                }.padding(14).background(.white, in: RoundedRectangle(cornerRadius: 16))
            }
            if let side = pair.timing.namedSide {
                Text(
                    demoText(
                        "You named the \(side) chart. The ring shows estimated gaze.",
                        "你明确说了「\(side)」，以\(side)图为准。青圈只显示视线估计。"))
            } else if pair.word.point == nil {
                Text(
                    demoText(
                        "Gaze was unclear at the reference word. The original frame is shown without a marker.",
                        "指代词附近缺少稳定视线。保留原图，不借用其他时刻的光圈。"))
            }
            if !demo.recording && !demo.saving && demo.profile != nil { modelControl }
            HStack {
                if demo.recording {
                    Text(
                        demo.submitted == nil
                            ? demoText("Saving in 4 seconds", "回看出现 4 秒后自动保存")
                            : demoText("Saves 4 seconds after the reply", "回答出现 4 秒后自动保存")
                    ).foregroundStyle(.secondary)
                    Spacer()
                    Button(demoText("Discard", "丢弃录制")) { demo.reset() }
                    Button(demoText("Save now", "现在保存")) { demo.finishRecording() }.buttonStyle(
                        .borderedProminent)
                } else if demo.saving {
                    Text(demoText("Saving video…", "正在保存视频…"))
                } else {
                    Button(demoText("Home", "返回首页")) { demo.reset() }
                    if let url = demo.file {
                        Button(demoText("Show video in Finder", "查看本机视频")) {
                            NSWorkspace.shared.activateFileViewerSelecting([url])
                        }
                    }
                    if !demo.saveIssue.isEmpty { Text(demo.saveIssue).foregroundStyle(coral) }
                    Spacer()
                    if demo.profile != nil {
                        Button(recordTitle) { demo.start(.question, record: true) }
                    }
                    Button(
                        demo.profile == nil ? demoText("Calibrate", "开始九点校准") : demoText("Ask again", "再问一次")
                    ) {
                        demo.start(demo.profile == nil ? .fit : .question)
                    }.buttonStyle(.borderedProminent)
                }
            }.controlSize(.large)
        }.padding(36)
    }
}

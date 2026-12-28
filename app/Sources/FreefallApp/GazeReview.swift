import AppKit
import FreefallCore
import FreefallClient

struct GazeReviewTurn: Identifiable, Codable {
    var id = UUID()
    var date = Date()
    var turn: Int
    var stage = "heard"
    var question: String?
    var answer: String?
    var reply: String?
    var reason: String?
    var signal: String?
    var onset: Double?
    var word: Double?
    var reference: Double?
    var referenceBasis: String?
    var speechEnd: Double?
    var referenceDescription: String {
        let time = reference ?? word
        let label: String
        switch referenceBasis {
        case "estimated": label = "按句中位置估算"
        case "area", "resume": label = "澄清前原始注视"
        case "within_segment": label = "词内估算"
        case "onset": return "无词时间，按开口估算"
        default: label = "指代参考"
        }
        return time.map { label + String(format: " %.3f s", $0) } ?? "暂无词级时间"
    }
    var elapsed: Int?
    var candidateMatches: Bool?
    var correction: String?
    var renderedMS: Int?
    var candidateSeq: Int?
    var candidateX: Double?
    var candidateY: Double?
    var candidateOffset: Int?
    var observations: Int?
    var pictures: [GazeReviewEvent.Picture] = []
    var cited: [Int] = []
    var omitted = false
    var trace: [String] = []
    var sample: String?
    var visual: Bool { !pictures.isEmpty || omitted }
    var pending: Bool { ["voice", "transcribing", "heard", "transcript", "corroborated", "matching", "reading", "request", "waiting", "vision", "fallback"].contains(stage) }

    static func hint(_ key: String, chinese: Bool) -> String {
        let message: (String, String)
        switch key {
        case "previous_or_current": message = ("有两个可能对象，待选择前文或眼前", "Waiting for a target choice.")
        case "pending_target": message = ("有候选，问题未确认，保留一次接话机会", "One clarification available.")
        case "expired_focus": message = ("上一候选已失效，未重新发图", "The previous target expired.")
        case "pick_horizontal", "pick_vertical": message = ("两个词都很近，等你选一个", "Two words are equally close.")
        case "areas_horizontal": message = ("已保留两个原始位置，请选左边或右边", "Choose left or right.")
        case "areas_vertical": message = ("已保留两个原始位置，请选上面或下面", "Choose above or below.")
        case "uncertain_time": message = ("无可靠词时间，发问期间出现两个位置", "Two targets without word timing.")
        case "quote_mismatch": message = ("模型引用与本轮转写不一致", "The tool quote differs from the transcript.")
        case "withdrawn": message = ("已撤销，未提交", "Request withdrawn.")
        case "no_tool": message = ("这次没看到你指的内容，请再问一次", "I missed the item. Ask again.")
        case "screen_unavailable": message = ("画面暂停，仍能语音聊天", "Voice only. Screen paused.")
        case "screen_changed": message = ("指代时目标区域已变化，本轮未发图", "The target changed. No image sent.")
        case "screen_stale": message = ("没有新的共享画面，请检查共享", "No fresh screen. Check sharing.")
        case "no_frame": message = ("提问时没对上视线和画面，本轮未发图", "No matching gaze. No image sent.")
        case "direction": message = ("视线与所说方向不一致", "Gaze and direction differ.")
        case "previous_turn": message = ("只有上一轮的落点，未复用", "Only an earlier look was available.")
        case "need_focus": message = ("局部图看不清，请放大后再问", "Unclear crop. Zoom in and retry.")
        case "noise": message = ("仅有短促声响，未识别到提问", "Brief sound without speech.")
        case "unconfirmed_speech": message = ("这段声音没有对应的转写", "No transcript for this sound.")
        case "ambiguous": message = ("两段语音无法区分，请单独再问一次", "Overlapping turns. Ask again.")
        case "invalid_citation": message = ("模型引用的图片编号不存在", "Invalid image reference.")
        case "changed": message = ("转写或指代时间已变，已放弃旧回答", "Reference changed. Ask again.")
        case "transcript_pending": message = ("语音转写确认超时，本轮未发图", "Transcript confirmation timed out. No image sent.")
        case "speech_stale": message = ("这次等得太久了，请看着目标再问一次", "The picture is out of sync. Look and ask again.")
        case "http_401", "http_403": message = ("DeepSeek 拒绝访问，请检查密钥和权限", "Check DeepSeek access.")
        case "http_402": message = ("DeepSeek 额度不足", "Check DeepSeek credit.")
        case "http_429": message = ("DeepSeek 请求频率过高，请稍后再试", "DeepSeek rate limit. Retry later.")
        case "timeout", "deadline": message = ("识图等待超时，请重试", "Visual request timed out.")
        case "cancelled", "interrupted": message = ("本轮已中断", "Turn interrupted.")
        case "incomplete": message = ("识图回答不完整", "Incomplete visual answer.")
        case "unconfirmed", "clarify": message = ("没能确认所指的对象，请再问一次", "Which item do you mean?")
        default: message = ("识图请求失败，请查看调试台", "Visual request failed. See Gaze review.")
        }
        return chinese ? message.0 : message.1
    }

    mutating func merge(_ e: GazeReviewEvent) {
        if ["talk", "spoken", "caption"].contains(stage), ["transcript", "heard"].contains(e.stage) {
            if question == nil { question = e.question }
            return
        }
        // Live can ask for clarification after closing the visual request.
        if stage == "clarify", ["clarification_audio", "clarification_reply"].contains(e.stage) {
            if let text = e.reply { reply = text }
            if trace.count < 40 { trace.append("+\(e.since_ms ?? 0) ms  " + Self.label(e.stage)) }
            return
        }
        // An asynchronous transcript can arrive after the question was closed.
        // It cannot turn a completed failure back into a pending request.
        if ["cancelled", "clarify", "timeout", "error"].contains(stage) { return }
        if e.stage == "candidate" {
            candidateSeq = e.candidate_seq
            candidateX = e.candidate_picture?.x
            candidateY = e.candidate_picture?.y
            candidateOffset = e.candidate_offset_ms
        } else if !["frame_gap", "bound_preview", "bound", "reselected", "redrawn", "awaiting_route"].contains(e.stage)
                    && !e.stage.hasPrefix("snap_") && !e.stage.hasPrefix("focus_") && !e.stage.hasPrefix("clock_") {
            stage = e.stage
        }
        if let q = e.question { question = q }
        if let s = e.answer { answer = s }
        if let s = e.reply { reply = s }
        if let keys = e.cited { cited = keys }
        if let n = e.elapsed_ms { elapsed = n }
        if let r = e.reason { reason = r }
        if e.stage == "request" && !visual {
            reference = e.reference
            referenceBasis = e.reference_basis
            speechEnd = e.speech_end
        }
        if !visual && e.stage != "clock_late" {
            onset = e.onset ?? onset
            word = e.stage == "request" ? e.word : (e.word ?? word)
            observations = e.observations ?? observations
            signal = e.signal ?? signal
            omitted = e.omitted == true
            if let pics = e.pictures { pictures = pics }
        }
        if let delta = e.correction { correction = delta }
        if trace.count < 40 { trace.append("+\(e.since_ms ?? 0) ms  " + Self.label(e.stage)) }
    }

    static func label(_ stage: String) -> String {
        switch stage {
        case "voice": return "检测到说话，等待转写"
        case "transcribing": return "等待完整转写"
        case "heard": return "收到语音转写"
        case "transcript": return "收到最终转写"
        case "corroborated": return "转写、模型原话和停顿交叉确认"
        case "intent": return "模型请求判断视觉对象"
        case "no_route": return "未及时取得回答或识图请求"
        case "awaiting_route": return "已有转写，等待模型回应或请求识图"
        case "clarification_audio": return "收到 Gemini 澄清音频"
        case "clarification_reply": return "Gemini 已澄清 · 保留原始原因"
        case "recheck": return "漏答后复核意图 · 未发图"
        case "clock_missing": return "本轮未收到本机语音回调"
        case "clock_unavailable": return "本机词时间未开启或设备不支持"
        case "clock_error": return "本机语音识别发生错误"
        case "clock_audio": return "已输入本机音频，暂无转写"
        case "clock_untimed": return "收到本机转写，暂无有效时间"
        case "clock_late": return "确认后才收到本机词时间，未改动已选帧"
        case "clock_outside": return "词时间在本轮以外或无效"
        case "clock_empty_anchor": return "模型未指定指代短语"
        case "clock_unmatched": return "本机转写与指代短语无法唯一匹配"
        case "clock_choice": return "取澄清前保存的原图"
        case "focus_recheck": return "视线已换区，复核重复提问，未发图"
        case "focus_two_areas": return "两个可能位置已保留，等待方位选择"
        case "focus_area": return "已通过方位选定原始帧"
        case "focus_estimated": return "根据语句进度和连续注视估算"
        case "focus_dominant": return "指代在句首，沿用跨开口持续稳定的区域"
        case "focus_conflict": return "重复提问且已换区，历史回答与当前焦点冲突"
        case "focus_conversation": return "语义复核后转为普通对话"
        case "clock_word": return "本机语音片段起点"
        case "clock_within_segment": return "按片段内文字位置估算"
        case "clock_onset": return "无词时间 · 按开口估算"
        case "focus_current": return "明确指向本轮画面"
        case "focus_previous_answer": return "明确追问前文"
        case "focus_far": return "换区 · 超过一个直径，至少 3 次且跨度 ≥150 ms"
        case "focus_neighbor": return "换区 · 同层不同元素，已停稳"
        case "focus_inside": return "仍在同一元素"
        case "focus_near": return "距离不足以判定换区"
        case "focus_brief": return "短暂扫过，不判定换区"
        case "focus_insufficient": return "无新落点"
        case "focus_no_previous": return "无有效上轮对象"
        case "focus_resume": return "接着上一次澄清的对象"
        case "focus_expired": return "旧对象不再有效"
        case "snap_pending": return "元素未就绪或未检出 · 保持原圈"
        case "snap_no_raw": return "没有原始落点 · 保持原圈"
        case "snap_outside": return "没有同时靠近两个落点的元素"
        case "snap_tie": return "多个元素相近 · 保持原圈"
        case "snap_inside": return "已在元素内 · 不移动"
        case "snap_recentered": return "原圈内的单词得到原始落点支持，已移到词中心"
        case "snap_snapped": return "吸附到附近唯一目标"
        case "snap_pick_horizontal", "snap_pick_vertical": return "两个词相近 · 暂不发图"
        case "snap_expired_focus": return "待选词已变化"
        case "pending_target": return "等待用户补全问题"
        case "redrawn": return "同帧重新标注 · 已更新候选"
        case "reselected": return "根据本轮时间重新选定候选"
        case "quiet": return "短促声响或未转写片段"
        case "talk": return "普通对话"
        case "fallback": return "本机补充识图"
        case "matching": return "匹配视线"
        case "candidate": return "已在本机预备候选图"
        case "frame_gap": return "视线仍在原区域，暂缺同步帧"
        case "bound_preview": return "本轮采用已准备的候选图"
        case "bound": return "按本轮指代时间确定目标"
        case "result": return "已返回识图文字"
        case "reading": return "已准备局部图"
        case "request": return "发起识图"
        case "waiting": return "等待识图"
        case "vision": return "收到视觉结果"
        case "ready": return "结果交给 Gemini"
        case "first_audio": return "收到首段回复音频"
        case "spoken": return "收到回复"
        case "caption": return "已显示文字回答"
        case "clarify": return "未能确认"
        case "timeout": return "等待超时"
        case "error": return "请求失败"
        default: return "本轮中断"
        }
    }
}

/// One atomic file per attempt. This directory is never read by any model path.
struct GazeReviewArchive: Sendable {
    let folder: URL
    static let lifetime: TimeInterval = 7 * 86400
    private var fm: FileManager { .default }
    private func files() throws -> [URL] {
        guard fm.fileExists(atPath: folder.path) else { return [] }
        return try fm.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.fileSizeKey, .isRegularFileKey])
            .filter { $0.pathExtension == "json" && UUID(uuidString: $0.deletingPathExtension().lastPathComponent) != nil }
    }

    func save(_ row: GazeReviewTurn) throws {
        try fm.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        var dir = folder
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try dir.setResourceValues(values)
        let url = folder.appendingPathComponent(row.id.uuidString + ".json")
        try JSONEncoder().encode(row).write(to: url, options: .atomic)
        try fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
    }

    func read(now: Date) throws -> [GazeReviewTurn] {
        var result: [GazeReviewTurn] = []
        for url in try files() {
            let info = try url.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey, .isSymbolicLinkKey])
            guard info.isRegularFile == true, info.isSymbolicLink != true, (info.fileSize ?? 0) < 1_000_000,
                  let row = try? JSONDecoder().decode(GazeReviewTurn.self, from: Data(contentsOf: url)),
                  row.id.uuidString == url.deletingPathExtension().lastPathComponent,
                  row.date > now.addingTimeInterval(-Self.lifetime) else {
                try fm.removeItem(at: url)
                continue
            }
            result.append(row)
        }
        return result.sorted { $0.date > $1.date }
    }

    func clear() throws { for url in try files() { try fm.removeItem(at: url) } }
}

@MainActor final class GazeReview: ObservableObject {
    @Published private(set) var rows = [GazeReviewTurn]()
    @Published private(set) var token = 0
    @Published private(set) var status = "记录关闭"
    @Published private(set) var signal = "等待相机"
    @Published private(set) var position: CGPoint?
    @Published private(set) var selected: UUID?
    @Published private(set) var warning = ""
    @Published private(set) var note = ""
    private weak var client: ClientSession?
    // Intentionally separate from GazeReviewTurn (Codable). Old rows remain
    // inspectable after Live stops. No unsolicited image is written to disk.
    @Published private var candidates: [UUID: GazeReviewEvent.Picture] = [:]
    private static let previewLimit = 24

    func candidate(for row: GazeReviewTurn) -> GazeReviewEvent.Picture? { candidates[row.id] }

    private var currentID: UUID?
    private var lastTurn = 0
    private var screen: UInt32?
    private var lastUpdate = -Double.infinity
    private var archive: GazeReviewArchive?
    private let io = DispatchQueue(label: "ai.freefall.gaze-review", qos: .utility)
    private var generation = 0
    private var expiry: Timer?
    var window: NSWindow?
    private let defaults: UserDefaults?
    private static let preference = "GazeReview.enabled"
    var enabled: Bool { token != 0 }

    init(defaults: UserDefaults? = nil) {
        self.defaults = defaults
        if defaults?.bool(forKey: Self.preference) == true { enable() }
    }
    var current: GazeReviewTurn? {
        if let selected { return rows.first { $0.id == selected } }
        return rows.first
    }

    func startArchive(_ store: GazeReviewArchive) {
        archive = store
        prune()
        expiry?.invalidate()
        expiry = Timer.scheduledTimer(withTimeInterval: 300, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.prune() }
        }
    }

    private func prune() {
        let now = Date()
        rows.removeAll { now.timeIntervalSince($0.date) >= GazeReviewArchive.lifetime }
        if !candidates.isEmpty {
            let ids = Set(rows.map(\.id))
            candidates = candidates.filter { ids.contains($0.key) }
        }
        guard let archive else { return }
        let epoch = generation
        io.async {
            do {
                let old = try archive.read(now: now)
                DispatchQueue.main.async { [weak self] in
                    guard let self, self.generation == epoch else { return }
                    let ids = Set(self.rows.map(\.id))
                    self.rows += old.filter { !ids.contains($0.id) }
                }
            } catch { self.reportFailure() }
        }
    }

    private nonisolated func reportFailure() {
        DispatchQueue.main.async { [weak self] in self?.warning = "无法读写或清理本机记录，请检查存储空间和目录权限。" }
    }

    private func persist(_ row: GazeReviewTurn) {
        guard let archive else { return }
        io.async { do { try archive.save(row) } catch { self.reportFailure() } }
    }

    func pin(_ id: UUID) { selected = id }
    func follow() { selected = nil }

    func enable(token: Int = Int.random(in: 1...Int(Int32.max))) {
        if !enabled { defaults?.set(true, forKey: Self.preference) }
        self.token = token
        status = client == nil ? "待机 · 等待开启 Live" : "等待本地后台确认"
        currentID = nil
        lastTurn = 0
        client?.reviewGaze(token)
    }

    func disable() {
        defaults?.set(false, forKey: Self.preference)
        client?.reviewGaze(0)
        token = 0
        candidates.removeAll()
        currentID = nil
        resetSensor()
        status = "记录关闭"
    }

    func clear() {
        generation += 1
        selected = nil
        candidates.removeAll()
        rows.removeAll()
        note = ""
        warning = ""
        resetSensor()
        if enabled { enable() }
        guard let archive else { return }
        io.async { do { try archive.clear() } catch { self.reportFailure() } }
    }

    func attach(_ session: ClientSession) {
        guard session !== client else { return }
        client = session
        note = ""
        if enabled { enable() }
    }

    func detach(_ message: String) {
        if enabled {
            if let id = currentID, rows.first?.id == id, rows.first?.pending == true {
                rows[0].stage = "cancelled"
                rows[0].reason = "interrupted"
                persist(rows[0])
            }
            status = "待机 · Live 已结束"
            note = message
        }
        currentID = nil
        client = nil
        resetSensor()
    }

    private func resetSensor() {
        screen = nil
        lastUpdate = -.infinity
        position = nil
        signal = "等待相机"
    }

    func screenPaused() {
        resetSensor()
        if enabled {
            signal = "画面暂停 · 只用语音"
            if let id = currentID, rows.first?.id == id, rows.first?.pending == true {
                rows[0].stage = "cancelled"
                rows[0].reason = "screen_unavailable"
                persist(rows[0])
            }
        }
    }

    func screenFrame(_ seq: UInt32) { if enabled { screen = seq } }

    func sample(_ point: CGPoint?, hint: LiveGazeHint?, at time: Double, now: Double) {
        guard enabled, now - lastUpdate >= 0.12 else { return }
        lastUpdate = now
        position = hint.map { CGPoint(x: $0.x, y: $0.y) }
        let lag = Int((now - time) * 1000)
        if let hint {
            signal = "已匹配 #\(hint.seq) · 相机延迟 \(lag) ms"
        } else if point == nil { signal = "没有取得眼部落点" }
        else if let point, !(0..<1).contains(point.x) || !(0..<1).contains(point.y) { signal = "估计落点在屏幕之外" }
        else if lag > 420 { signal = "相机读数过期 · \(lag) ms" }
        else { signal = screen == nil ? "尚未收到内屏画面" : "等待连续落点或同时刻画面" }
    }

    func recordPlayback(turn: Int, token: Int, at time: Double) {
        guard enabled, token == self.token, let id = currentID, let row = rows.first,
              row.id == id, row.turn == turn, row.renderedMS == nil, row.reason == nil,
              let onset = row.onset, (0...120).contains(time - onset) else { return }
        rows[0].renderedMS = Int(((time - onset) * 1000).rounded())
        persist(rows[0])
    }

    func receive(_ e: GazeReviewEvent) {
        guard enabled, e.token == token else { return }
        if e.stage == "attached" { status = "已连接 · 正在记录"; return }
        guard e.turn > 0, e.turn >= lastTurn else { return }
        if e.stage == "request" && e.pictures == nil && e.omitted != true { return }
        func valid(_ p: GazeReviewEvent.Picture) -> Bool {
            (1...1280).contains(p.width) && (1...1280).contains(p.height) && (1...600_000).contains(p.jpeg.count)
                && (0...1).contains(p.x) && (0...1).contains(p.y) && (0...1).contains(p.cx)
                && (0...1).contains(p.cy) && p.radius > 0 && p.radius <= 1
        }
        if let p = e.candidate_picture {
            guard e.stage == "candidate", p.seq == e.candidate_seq, e.pictures == nil, valid(p) else { return }
        }
        if let pictures = e.pictures {
            guard e.stage == "request", (1...2).contains(pictures.count), pictures.allSatisfy(valid)
            else { warning = "回看图无效，未保存"; return }
        }
        if e.turn != lastTurn || currentID == nil {
            if let id = currentID, rows.first?.id == id, rows.first?.pending == true {
                rows[0].stage = "cancelled"
                rows[0].reason = "interrupted"
                persist(rows[0])
            }
            var row = GazeReviewTurn(turn: e.turn)
            row.sample = signal
            rows.insert(row, at: 0)
            currentID = row.id
            lastTurn = e.turn
        }
        if let preview = e.candidate_picture {
            let id = rows[0].id
            if candidates[id] == nil && candidates.count >= Self.previewLimit,
               let oldest = rows.last(where: { candidates[$0.id] != nil }) {
                candidates[oldest.id] = nil
            }
            candidates[id] = preview
        }
        if let pictures = e.pictures, pictures.count == 1, let p = pictures.first,
           let candidate = candidates[rows[0].id] {
            rows[0].candidateMatches = p.seq == candidate.seq && p.eye == candidate.eye && p.jpeg == candidate.jpeg
        }
        rows[0].merge(e)
        persist(rows[0])
    }
}

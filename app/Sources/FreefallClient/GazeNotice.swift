import FreefallCore

extension ClientSession {
    public static func gazePhrase(_ event: LiveGazeStage, chinese: Bool, paused: Bool) -> String? {
        let phrase: (String, String)
        switch event.stage {
        case "matching": phrase = ("定位中…", "Finding the area…")
        case "reading", "waiting": phrase = ("正在看…", "Reading…")
        case "timeout": phrase = ("识图超时，请再问一次", "Reading timed out. Try again.")
        case "error": phrase = ("识图暂不可用，可以继续聊", "Reading unavailable. Keep talking.")
        case "clarify":
            switch paused ? "screen_unavailable" : event.reason {
            case "screen_unavailable", "screen_stale": phrase = ("画面暂停，可以继续聊", "Screen paused. Keep talking.")
            case "pending_target": phrase = ("已定位，等你补充", "Area found. What about it?")
            case "previous_or_current": phrase = ("刚说的，还是眼前的？", "Previous or current?")
            case "areas_horizontal", "pick_horizontal": phrase = ("左边还是右边？", "Left or right?")
            case "areas_vertical", "pick_vertical": phrase = ("上面还是下面？", "Above or below?")
            case "transcript_pending", "quote_mismatch": phrase = ("提问未确认，请再说一次", "Question unconfirmed. Try again.")
            case "ambiguous": phrase = ("两段声音重叠，请再问一次", "Overlapping sounds. Try again.")
            case "expired_focus", "screen_changed": phrase = ("目标已变化，请再指一次", "Look at the target again.")
            case "direction": phrase = ("请确认方向", "Which side?")
            case "need_focus": phrase = ("请放大一点", "Try zooming in.")
            default: phrase = ("没对准，请看着目标再问", "Look at the target and try again.")
            }
        default: return nil
        }
        return chinese ? phrase.0 : phrase.1
    }
}

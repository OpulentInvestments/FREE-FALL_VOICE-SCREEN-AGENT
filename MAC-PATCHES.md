# MAC-PATCHES:Freefall 0.3.2 的 macOS 本地补丁(2026-12-27)

本分支在 `release/v0.3.2` 之上叠加当天在 Mac Studio(macOS 27)上调通的六组补丁,
全部围绕**让 Freefall 在这台 Mac 上真正能干活、并且把对话留在屏幕上**。

## 1. 退出/关闭免确认(confirm_closes)

- `brain/config.py`:新增 `confirm_closes`(默认跟随 confirmations 语义,本地配 `false`)。
- `brain/safety/gate.py`:confirmations 关闭时 close combos(⌘Q/⌘W)原本仍弹 Now 确认胶囊;
  `confirm_closes=false` 后退出/关闭直接执行,不再每次等用户点 Now。
- `brain/server/dispatch.py`:risk_check 旁路同步对齐。
- 动机:后台会话里每条「退出夸克网盘」都要人点 Now,10 秒倒计时超时即 deny,任务被 killswitch 停掉。

## 2. `<tool_call>` 泄漏清理

- 模型偶尔把 `<tool_call>` 标签写进正文/命令,brain 侧在命令解析与步骤渲染前剥掉,
  避免标签被当成命令名或显示给用户。

## 3. 对话日志常驻屏幕 + 重启持久化

- `app/Sources/FreefallClient/UI/BuddyModel.swift`:`log`/`logLine`(去重、cap 40),
  写 `UserDefaults[conversationLogEntries]`(最近 7 条,`t`/`s` 字段),init 读回。
- `ConversationLog.swift`:左下角日志列(最近 7 条圆点 + floatingSurface)。
- `AppState.swift`:`conversationLog` 开关(Settings → Buddy「Keep what was said and answered on screen」,默认开)。
- `ClientSession.swift`:`task.updated` 分支把任务标题/模型回答喂进日志(origin=model 走 say 样式)。
- 动机:Heard 气泡是瞬时的,重启后屏幕全空;持久化让日志跨重启保留。

## 4. quit 动词(真退出,不是 open 循环)

- `app/.../Commands.swift`:新增 `.quit`(verbName/isMutating/parse/stringVerbs)。
- `app/.../Executor.swift`:`quit()` 用 `NSWorkspace.shared.terminate` + 2.5s 轮询确认进程消失。
- `brain/commands.py`、`brain/act/executor.py`、`brain/safety/gate.py`(quit → CLOSE_REASON)、
  `brain/instant.py`、`brain/prompt.py`:brain 侧识别 quit 意图;prompt 增加 least-work 规则
  (永不「quit 后再 open 回来」)。
- 动机:夸克网盘无视 ⌘Q(PID 扛过所有 cmd+q),模型又常「纸面 ok」后把应用重开。

## 5. 日志关闭按钮 + 面板级点击路由

- `ConversationLog.swift`:列右上角固定 × 按钮。
- `Overlay.swift`:`OverlayPanel.pendingDown` + `OverlayController.step()` 消费点击——
  click-through 的 NSPanel 在 SwiftUI hit-test 前吞掉 press,手势收不到;
  × 与行点击都改走 step() 的 60Hz 路由。

## 6. 日志列限宽 + 长条目折叠 + 点按展开

- 根因:日志视图挂 `.fixedSize(horizontal: true)`,长转录把整列拉满屏幕、× 被挤出视野。
- 改 `.frame(maxWidth: 360)`;行 `lineLimit(2)` + `truncationMode(.tail)` 折叠;
  `BuddyModel.expandedLog` + `toggleLogRow` 控制展开/收起;
  `LogRowFrameKey` preference 上报各行矩形,step() 用其并集做点击区域(logRect 不落地时的兜底)。

## 7. open 支持普通文件(默认应用打开)

- 根因:`OpenTarget.resolve` 的绝对路径分支只认 plain folder,文件返回 nil →
  `open_not_found` → killswitch 停任务(用户看到「没反应」)。
- `OpenTarget.swift`:新增 `case file(path:)`;resolve 增加 `exists` 闭包参数,
  绝对路径非文件夹但存在时解析为文件。
- `Executor.swift`:performOpen 对文件走 `NSWorkspace.open` 默认 handler;
  background 模式下后续按键交给该文件的默认应用(同 link 的逻辑)。
- `prompt.py`:open 说明与命令行列表注明可开文件;新增「open 回答 Opened <what>
  即成功,随即 done,不重复 open、不 wait」一条,消掉重复 open 烧重复守卫。

## macOS 专属注意事项

- **AppleDouble**:`/Volumes` 卷会给每个新文件生成 `._*` sidecar,毁 uv RECORD 与 codesign;
  构建链固定 `find -name '._*' -delete`(bundle.sh 的 make_app 内也加了一道)。
- **签名**:`FREEFALL_SIGNING=stable` 用本地 identity keychain(freefall-signing.keychain-db),
  让 Screen Recording / Accessibility / Microphone 的 TCC 授权跨重建存活。
- **构建**:`cd app && bash scripts/bundle.sh` → `app/build/Freefall.app`;
  部署 = quit → rm -rf /Applications/Freefall.app → cp -R → open -a(app 监督进程拉起 brain)。
- **点击路由**:overlay 是 screen-saver 级 click-through NSPanel,所有可点区域
  (pill、×、展开按钮)都必须进 `OwnWindows.setTakingClicks` 并由 step() 消费,SwiftUI 手势不可靠;
  按钮矩形要留 ~10pt slack:60 Hz 的 ignoresMouseEvents 翻转会错过「指针刚移入就按下」的那一下。
  日志行本身 click-through(列底抬到 dock 上方 150pt),dock 与列后窗口保持可点。

## 验证记录(2026-12-27,Mac Studio / macOS 27)

- 退出夸克网盘:quit 动词执行、进程消失、不重开;免 Now 胶囊。
- 日志:跨重启保留;header 展开按钮全展开/全收起;× 隐藏列;限宽 360pt 不随文本拉伸;
  列抬在 dock 上方,dock 图标与列后窗口均可点。
- 截图与 run 记录见会话 history(history.json / tasks.sqlite)。
### 关闭按钮的再显示

× 只隐藏当前日志列;下一个任务开始时自动恢复(`BuddyModel.noteTaskStart` 经 `AppState.conversationLog`),Settings 开关同样是真源。

## 证据(evidence/)

| 文件 | 对应 pr-quality 条目 |
| --- | --- |
| `evidence/before-confirm-card.webp` / `after-conversation-log.webp` | before/after proof:旧版 cmd+q 等 Now 卡,新版免卡且日志常驻 |
| `evidence/demo-quit.mov` + `demo-frame.png` | Mac recording:14 s 录屏, patched app 跑「退出夸克网盘」 |
| `evidence/tests-main-fail.txt` / `tests-pr-pass.txt` | before/after proof:同 5 个单元测试 main 5 败 / 本分支 5 过 |
| `evidence/e2e-main.txt` / `e2e-pr.txt` | impact:e2e 100/100 vs 94/100,step p50 1.2/0.6 ms、p95 104.7/103.2 ms |
| `evidence/latency.txt` | impact:latency_bench --compare PASS,launch-to-ready 82–90 vs 116–124 ms |
| 会话转录 gist | agent log:https://gist.github.com/yanlike20003-sketch/5dec9cde6c5e3ea322d12ee92267d759 |

复现:`make venv && .venv/bin/python -m pytest tests/test_macos_patches.py -v`,再跑 `scripts/e2e_suite.py --agent scripted --check --src src` 与 `scripts/latency_bench.py --baseline mac-patches` / `--compare mac-patches`。

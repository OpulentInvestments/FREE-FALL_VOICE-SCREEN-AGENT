# Port of the Windows app from Python to Rust

The Rust app has to look and behave exactly like the Python app, so that the Python app can be closed for good. It is a port and no redesign: where Python and taste differ, Python is right.

Baseline: the Python app at `5acb1a9` on `windows-local`. `migration/baseline.json` holds a hash of each of its files. The folder `windows-local/` in this branch is older; nothing is ported from it.

```sh
python -X utf8 -B migration/baseline.py check PATH_OF_THE_PYTHON_APP   # which files have changed since
```

## How to go on

1. Read this file, then the last `REPORT-NN.md` in the mailbox of the project, and `git log`.
2. A copy of the Python code lies in `.scratch/live` (ignored by git). Make it again from the app folder when it is gone: `ffdesk`, `ffdrive`, `tests`, `fonts`, `HANDS-FREE.md`, `backups/port_pictures.py`. Tests of the Python app run there, never in the live folder.
3. Build into a folder of its own, because an older app may be running from `target/x86_64-pc-windows-msvc`: `CARGO_TARGET_DIR=target/port`.
4. A stage is over when `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all --check` pass, the app builds and starts, the report is written and the work is committed. Commits stay local.

Rules that hold everywhere

- Constants, word lists and patterns are never typed again. `migration/draft.py` turns them into Rust, function bodies are written by hand.
- The guides to the model are taken over byte by byte with `migration/guides.py`. Nobody improves them.
- Results are proved: `migration/record.py` runs the live Python functions, also while the Python tests run, and writes input and result down. The Rust tests read that. A fixture is never changed so that it fits.
- No names of real people, keys, addresses or local paths in this repository. It is public.
- The name of the product stands in one place.

## How it is built

One program without a web view. It paints its windows itself, dot by dot, and Windows only shows the finished picture.

| Crate | What it is | Python |
| --- | --- | --- |
| `crates/py` | How Python reads text: `re`, `str`, `difflib`, `json`, `urllib.parse`, numbers. A small matcher of its own instead of `regex`, because the rules were measured with Python's `re` | standard library |
| `crates/mind` | What the user's words mean. Text rules only, and `product`: the one place with the name of the app | `mind intent router(parse) names window_actions(parse) onpage(find) launcher(names) tongues tamil called numerals spelling spoken likeness styles`, the privacy rules of `cloud` and `cloud_drive` |
| `crates/lines` | What the model is shown and what it may answer: the list of the screen, the guides, the parser | `listed`, and the text parts of `agent`, `eyes`, `research` |
| `crates/screen` | What is on the screen: windows, the controls in them through UI Automation, pictures with the dots of Pillow. It only looks | `uia a11y parity`, the questions of `winutil`, the small pictures of `eyes` |
| `crates/hands` | What a person does with mouse and keyboard, with a look before each move: click, type, notes, drag, windows, tabs, starting apps, and the watch that stops everything. `World` is the door to Windows | `ground steps pointer strokes switching`, the doing half of `names router window_actions launcher winutil` |
| `crates/agent` | The AI that sees the screen: what it is shown, what it answers, what comes of it, and what may be told to the user | `eyes agent` |
| `crates/task` | A task as a process of its own: its lines to the desk, stop, wait, words in between, and its end | `host`, the task half of `runtime` |
| `crates/thinker` | The way to the AI for a task: a model directly, or the Codex app that keeps the conversation | `codex service_group`, the asking half of `plan` |
| `crates/theatre` | An invented Windows for tests: windows, pages, a browser with tabs, Notepad, keys, a clock. Python plays the same pieces on it | |
| `crates/ear` | Listening as a process of its own: finds each phrase and has it written down by Sarvam, a speech server or this PC. What is secret stays here | `local_ear far_ear sarvam_ear` |
| `crates/sound` | The microphone without the sound of the loudspeaker, whether somebody speaks, the speech model of this PC and the recogniser of Windows | `microphone silero speech indic_ear windows_ear` |
| `crates/secrets` | Logins, sealed by Windows in the same file format as before, new passwords, codes of authenticators | the store of `vault` |
| `crates/reading` | Reads words in pictures with two small networks | `reading` |
| `crates/chess`, `crates/board` | The rules and the next move; the board on the screen and the game on it | `chess stockfish`, `chessboard chesstable` |
| `crates/program`, `crates/reflex` | The small programs that the AI writes, in a safe part of Python; what they see and do sixty times a second | `program`, `reflex` |
| `crates/moving` | Takes over the things from the app before. It only copies | new |
| `crates/update` | Looks for new versions, and takes only signed ones | new |
| `crates/group` | Ends a process with everything that it has started | `service_group` |
| `crates/home` | The folder with the things of the user, notes such as `.env.local`, safe writing | |
| `crates/memory` | What the user has told it, and moves that worked | `memory habits` |
| `crates/cloud` | Lines to the AI: 47 providers, keys, answers word by word, the plan | `cloud openline foundry office cloud_worker` |
| `crates/glass` | Painting: shapes, light, letters as Qt sets them, the blossom | `glass colours`, and what Qt does |
| `crates/float` | What floats over everything: blossom, pill, field, answers, drawings, the pointer. A stage in memory for tests, and one with real windows | `status field caption overlay cursors` |
| `crates/kit` | Things for windows: buttons, switches, lists, the layout, use by keyboard and voice | `kit common` |
| `crates/desk` | The app: one thread, one clock, and `World`, behind which everything outside lies | the rest of `ffdesk` |
| `crates/fixtures` | Holds Rust against what Python did. Only for tests | |
| `src-tauri` | The program itself with its tasks: watch the app, be the app. Here lie the names and pictures for the installer | `FreefallDesk.pyw watch` |

Decisions

- **No web page.** The handoff suggested Tauri with React and said that the pictures decide. The window of Python is drawn by Qt: its letters, its light and its shapes can be had to the dot only by painting the same way. So Settings and Welcome are painted as well. The first window is there 50 ms after the start (measured in a debug build), and no browser is needed on the PC.
- **Tauri only packs.** Its command line builds the installer from `src-tauri/tauri.conf.json`. No code of Tauri runs in the app.
- **One thread.** The desk never waits. What takes time runs beside it and comes back as an errand. Its clock is told from outside, so tests let hours go by in a moment.
- **The name** stands in `src-tauri/tauri.conf.json` and nowhere else: the installer reads it there, and `mind::product` takes it from there for everything that is shown. Fixtures keep the name of the Python app; the texts are compared with it and get the new one when they are shown.
- Its own things lie in `%LOCALAPPDATA%\XenodeEase`, keys in the Credential Manager under `XenodeEase/`. The Python app and its folder are never written to.

## Stages

| Stage | What | State |
| --- | --- | --- |
| 0 | Baseline frozen, fixtures from the live code | Done |
| 1 | `lines` and `mind` | Done |
| 2 | Floating UI, Settings and Welcome | Done |
| 3 | `screen`: windows, UI Automation, capture | Done |
| 4 | `hands`, stop and take-over | Done |
| 5 | `cloud`, Codex and the agent loop | Done |
| 6 | `ear` with Sarvam, always listening | Done with recorded speech, simulated audio and local servers |
| 7 | Tabs, messages, dictation, research, reading, calendar | Done on the test desktop |
| 8 | Passwords and codes, memory, styles, languages, name, local speech model | Done with synthetic accounts and recorded speech |
| 9 | Reflexes, drawing, chess, numbers and grid | Done on the test desktop |
| 10 | Plan and credits, installer, signed updates, move of the user's data | Done with local test services and an install, renewal and removal on a hidden desktop |

## Every Python file

State: **done** is ported and tested, **part** says what is missing, **open** is not begun, **not ported** has its reason.

### `ffdrive`

| File | Lines | Rust | State |
| --- | --- | --- | --- |
| `a11y.py` | 144 | `screen::access` | done |
| `agent.py` | 2064 | `agent`, `lines::proof` | done, without the loop without eyes (`Agent.run`, its guide and its own lines), which nobody can choose any more |
| `bench.py` | 178 | | not ported: a switch for benchmark runs of the Python app |
| `browser_actions.py` | 300 | `mind::browser_actions`, `screen::browser` | done, without the older commands for tabs, which the app does not reach |
| `called.py` | 259 | `mind::called` | done |
| `chess.py` | 861 | `chess` | done: 63 whole games, texts and thoughts the same |
| `chessboard.py` | 488 | `board::{find, board, shape, follow}` | done on invented boards. Never tried on the board of a real site |
| `chesstable.py` | 524 | `board::{table, words}`, `agent::chess` | done, the same |
| `cloud.py` | 1454 | `cloud`, `mind::withheld` | done. Requests to a real provider were never sent from Rust |
| `cloud_drive.py` | 480 | `mind::privacy`, `thinker::model` | done, without `Provider` of the old planner loop |
| `cloud_worker.py` | 84 | `cloud::exchange` | done: the line lives in the process itself, so there is no worker |
| `consent.py` | 64 | `mind::consent` | done |
| `dictate.py` | 886 | `hands::dictate`, `mind::writing` | done, never in a real field |
| `documents.py` | 175 | | not ported: `request` and `draft_request` say no to everything that still arrives with eyes on, the rest belongs to the mode without eyes |
| `downloads.py` | 162 | | not ported: only the fixed commands of the router, not reachable with eyes on |
| `evidence.py` | 190 | | not ported: a second proof of the old planner loop. For the wheel the picture tells it |
| `eyes.py` | 5311 | `agent`, `lines::proof` | done, including private speech and codes, chess, quick programs and learned moves |
| `far_ear.py` | 401 | `ear::{server, away, here}` | done |
| `foundry.py` | 112 | `cloud::foundry` | done, never tried against Azure |
| `ground.py` | 122 | `hands::ground` | done |
| `habits.py` | 176 | `memory::habits`, `agent::fast` | done, including learning, replay, expiry after failures and tips |
| `host.py` | 2655 | `task` | done for what the app of today can reach: plain commands, steps, the agent. The planner loop without eyes (`run_drive`, `plan_and_do`, `documents`, `sequence`, `evidence`) is not ported. `.scratch/routes.py` has sent 7,348 requests through it: none gets there |
| `indic_ear.py` | 241 | `sound::indic`, `sound::transcribe` | done: 24 of 24 texts of the model |
| `intent.py` | 359 | `mind::intent` | done, without `State`, `Operation` and `Goal` of the planner without eyes |
| `launcher.py` | 346 | `mind::launcher`, `hands::launching`, `hands::startmenu` | done. The Start menu is asked directly and not through PowerShell: a third of a second instead of two, and new apps are known at once |
| `leftovers.py` | 26 | | not ported: the store it tidies up belongs to the old planner loop, and is never made |
| `likeness.py` | 230 | `mind::likeness` | done |
| `listed.py` | 1918 | `lines::listed`, `lines::guides` | done |
| `local_ear.py` | 636 | `ear::{ear, phrase, names, serve, pc}` | done |
| `media.py` | 244 | `screen::browser`, `hands::sound` | done for `address` and `control`; the rest only serves the router |
| `memory.py` | 282 | `memory` | done |
| `mind.py` | 1041 | `mind::mind` | done |
| `names.py` | 607 | `mind::names`, `hands::named` | done |
| `nowplaying.py` | 151 | `hands::sound` | done, never tried on the player of the user |
| `numerals.py` | 223 | `mind::numerals` | done |
| `office.py` | 218 | `cloud::office` | done, tested against an invented office only |
| `onpage.py` | 1279 | `mind::onpage`, `hands::playing` | done for what reaches the hands with eyes on: playing number N, a playlist, the video of the page |
| `openline.py` | 329 | `cloud::exchange`, `cloud::socket` | done |
| `parity.py` | 341 | `screen::capture` | done. `FrameGate`, `Tables`, `enable_layout` and the numbered snapshots belong to the old planner loop, which the app does not reach any more |
| `pointer.py` | 186 | `hands::pointer` | done, never tried on the real screen |
| `program.py` | 383 | `program` | done, including cancellation and interpreter limits |
| `reading.py` | 182 | `reading` | done: the same boxes and texts on 113 pictures. How sure a line is can differ in the third digit |
| `reflex.py` | 1410 | `reflex`, `hands::real`, `task::serve` | done, with OCR warm-up and whole programs on the test desktop |
| `research.py` | 220 | `lines::research` | done for the texts. Fetching from Wikipedia belongs to the planner without eyes |
| `router.py` | 1152 | `mind::router`, `hands::launching` | done: `parse`, and starting apps. The other routes belong to the mode without eyes, which nobody can choose |
| `sarvam_ear.py` | 265 | `ear::sarvam`, `ear::wire` | done, never against the real service |
| `selfmail.py` | 159 | | not ported: only the fixed command of the router, not reachable with eyes on |
| `sequence.py` | 92 | | not ported: only for the mode without eyes |
| `spelling.py` | 205 | `mind::spelling` | done |
| `spoken.py` | 321 | `mind::spoken` | done |
| `steps.py` | 480 | `hands::steps`, `hands::sound` | done, without `do_type`, which only the planner without eyes asked for |
| `stockfish.py` | 166 | `chess::stockfish` | done with a stand-in for Stockfish |
| `strokes.py` | 143 | `hands::strokes` | done |
| `styles.py` | 274 | `mind::styles` | done |
| `switching.py` | 286 | `hands::switching` | done |
| `tamil.py` | 292 | `mind::tamil` | done |
| `tongues.py` | 401 | `mind::tongues` | done |
| `uia.py` | 1059 | `screen::tree`, `mind::rows` | done, without what only the old planner loop used (`numbered`, the detailed walk, most verbs of `perform`) |
| `vault.py` | 950 | `secrets`, `hands::forms`, `screen::form` | done, never on a real page |
| `window_actions.py` | 2239 | `mind::window_actions`, `hands::runner`, `hands::windows` | done, without `move`, `snap`, `settings`, `full` and `select_tab`: fixed commands never lead there with eyes on, the agent does these things itself |
| `windows_ear.py`, `.ps1` | 196 | `sound::{windows, sapi, grammar}` | done: 188 of 188 phrases, without PowerShell |
| `winutil.py` | 1028 | `screen::windows`, `hands::body`, `hands::real`, `hands::watch` | done. Real keys and the real pointer were never tried |

### `ffdesk`

| File | Lines | Rust | State |
| --- | --- | --- | --- |
| `account.py` | 486 | `desk::account` | done, tested against an invented office only |
| `brain.py` | 638 | `desk::brain` | done |
| `caption.py` | 252 | `float::caption` | done |
| `codex.py` | 725 | `thinker::codex`, `thinker::server`, `thinker::bridge` | done, tested with the real Codex app and a stand-in model |
| `colours.py` | 172 | `glass::colours` | done |
| `common.py` | 246 | `kit::voice`, `desk::window` | done |
| `continuous.py` | 749 | `desk::listener`, `desk::ear`, `desk::hearing` | done, never with a real voice |
| `cursors.py` | 105 | `float::win` | done, never tried on the real pointer |
| `desk.py` | 374 | `desk`, `desk::tasks` | done |
| `dictation.py` | 707 | `desk::dictation` | done, never tried with a real voice |
| `field.py` | 328 | `float::field`, `float::entry` | done |
| `glass.py` | 529 | `glass::look` | done |
| `handsfree.py` | 8 | `float` | done |
| `journal.py` | 230 | `desk::log` | done |
| `kit.py` | 794 | `kit` | done |
| `microphone.py` | 330 | `sound::microphone`, `sound::ways` | done, the real microphone was not tried |
| `overlay.py` | 781 | `float::overlay`, `float::thing` | done |
| `own.py` | 273 | `desk::own` | done |
| `plan.py` | 2004 | `desk::plan`, `desk::place` | done, without what only runs with `eyes: false` (`think`, `apply`, `look`, the research steps) |
| `plans.py` | 264 | `desk::plans` | done |
| `private.py` | 1181 | `desk::private` | done |
| `reach.py` | 1106 | `desk::reach`, `float::badges` | done, never tried on the real screen |
| `remember.py` | 445 | `desk::remember` | done |
| `runtime.py` | 937 | `desk::store`, `desk::app`, `desk::tray`, `desk::tasks`, `task::worker` | done |
| `service_group.py` | 51 | `thinker::group` | done |
| `settings.py` | 1019 | `desk::settings` | done |
| `setup.py` | 525 | `desk::setup` | done |
| `signin.py` | 144 | `desk::signin` | done, never tried with a real finger or face |
| `silero.py` | 100 | `sound::silero` | done |
| `speech.py` | 47 | `sound::speech` | done: `stop_phrase`. The rest is not reachable |
| `spoken.py` | 191 | `desk::voice` | done |
| `status.py` | 448 | `float::pill` | done |
| `theme.py` | 111 | `desk::theme` | done |
| `watch.py` | 94 | `desk::watch` | done, 7 of 7 tests. One fault of Python is gone: after a crash it no longer names a task that was over |
| `welcome.py` | 284 | `desk::welcome` | done |
| `FreefallDesk.pyw` | 137 | `desk::app`, `src-tauri` | done |

## Proof so far

The numbers are those of the whole recording. A selection of it lies in `migration/fixtures`, so that the tests run without the Python app.

The final Windows run covered 134 test invocations plus seven timing-sensitive groups, with targeted reruns for the corrected interpreter and chess recording. Clippy with warnings denied, formatting and documentation tests passed. The x64 NSIS installer was rebuilt from the joined branch and tested on a hidden desktop through installation, startup, renewal and removal.

| Group | Functions | Cases | Same | Different |
| --- | --- | --- | --- | --- |
| `re` on all 1,210 patterns of the app, each as `search`, `match`, `fullmatch`, `finditer`, `sub` and `split` | 6 | 29,610 texts | 29,610 | 0 |
| Text, ratios, numbers, JSON | 40 | 72,918 checks | 72,918 | 0 |
| Languages, the name, numbers, spelling | 26 | 38,040 | 38,040 | 0 |
| What stays on the PC, names of apps and sites | 23 | 26,572 | 26,572 | 0 |
| Steps, commands, names on the screen, what is played, styles, what is read out | 104 | 82,319 | 82,319 | 0 |
| The list, the parser, who is meant, what is told | 56 | 29,246 | 29,246 | 0 |
| Guides, byte by byte | 17 texts | 17 | 17 | 0 |
| Memory and moves | 11 | 2,844 | 2,844 | 0 |
| What the voice says and does not say | 6 | 7,509 | 7,509 | 0 |
| What the log keeps back | 5 | 3,524 | 3,524 | 0 |
| Providers, addresses, questions to 47 of them, answers, costs | 25 | 3,071 | 3,071 | 0 |
| Settings and Welcome: place, size, words, way of Tab, what is read aloud, in 67 moments at 100, 125 and 150 % | | 1,854 things | 1,854 | 0 |
| Widths of texts | | 1,096 | 1,096 | 0 |
| Kinds of windows, the taskbar, who gets a click | | 7 moments | 7 | 0 |
| Pictures: grey, five ways to resize, cut, difference, mean | 9 | 16 pictures, 272 results of Pillow 13 | 272 | 0 |
| Pieces on the invented screen, played by both: every key, every step of the pointer, every word and every result | | 181 pieces | 181 | 0 |
| What is handed to `SendInput`, byte for byte | 7 | 50 | 50 | 0 |
| Tabs, the address and scrolling in a real Edge on a desktop that nobody sees | 5 | 34 steps | 34 | 0 |
| One window read by both at the same time: a page in Edge (113 controls) and a classic window (54) | 18 | 2 windows | 2 | 0 |
| The agent that sees the screen, on the invented one: each question with its guide, pictures and effort, each key, each event and each result | | 598 pieces | 598 | 0 |
| The task process: plain commands, single steps, tasks | | 66 pieces | 66 | 0 |
| Requests to the model through the real Codex app and without it | | 20 scenes, 56 requests | 56 | 0 |
| Conversations with the desk, including sign-in while a task waits | | 2,244 conversations | 2,243 | 1 intentional View mode refusal |
| Programs run by the Python and Rust interpreters | | 705 programs, 6,683 printed lines | 705 | 0 |
| Reflex senses and hands, and whole programs through the reflex engine | | 55 games, 78 programs | 133 | 0 in the tested comparisons |
| Quick programs and learned moves through whole tasks | | 21 tasks in 16 scenarios | 21 | 0 |
| Chess on invented boards and drawings at 100, 125 and 150% scale | | 63 games, 196 drawing scenarios | 259 | 0 |
| Taking over settings and data from the old app | | 36 synthetic profiles | 36 | 0 |
| Conversations made up by chance, the last run, not kept | | 1,200 | 1,193 | 7: five are equal times at the edge of a second of the test clock, two are a word that was read out as a password before and is covered in the log since then |

In the final run with real task processes, the last movement came within 54 ms and the process exited within 75 ms (`crates/desk/tests/stops.rs`). "Open Notepad and write …" goes from the field to the text on the paper in `crates/desk/tests/whole.rs`.

Conversations: `migration/talks.py` runs the desk of the live Python app with a clock of its own and writes down its state after each step. `crates/desk/tests/talks.rs` has the same conversations.

Pieces: `migration/play.py` gives the live Python app an invented Windows (`crates/theatre`, as a library) and writes down what it does with the pieces of `migration/plays`. The Rust tests play the same pieces in the same process and compare every line. A stop is measured in `crates/hands/tests/stop.rs` with a real clock.

`migration/screens.py` and `crates/screen/examples/look.rs` read the windows of a desktop that nobody sees; `examples/sample.rs` makes that desktop.

Pictures use `XENODE_PICTURES` and `XENODE_SHOW_IN` from `crates/fixtures/src/pictures.rs`. The 32 reference images matched in dimensions, and at most 0.24% of pixels in any image differed by more than 16 levels in an RGB channel. The comparison used the privately supplied reference typeface. The shareable installer uses the Windows fallback.

## Not the same as Python, on purpose

- The product has the name in `src-tauri/tauri.conf.json`. "Xenode Ease, ..." in front works like "Freefall, ...". "Freefall" as a word of the user stays.
- **A saved password is covered in later tasks as well.** When a page shows it after signing in, Python sends it to the AI with the next question.
- A word that was read out is covered in every question, picture, event and log line from the moment in which it is written.
- In view mode the plan itself begins nothing. In Python only the microphone and the field look at that.
- Keys and buttons are let go of after every end of a task process that nobody expected.
- After a crash no task is named that was over.
- When both apps run, only the old one has the shortcuts and the microphone.
- The buttons for yes and no go away at once after an answer. Python takes up to half a second.
- How sure a read line is can differ in the third digit, because Intel's library decides ties by its last bit.
- Quick programs have memory and recursion limits, and `finally` cannot swallow a stop or timeout. The interpreter implements the supported program language, with limited `bytes` methods and value comparison for float identity.
- Drawing immediately after an erase shows the new drawing. A drawing at the screen origin is kept.
- If a browser stops exposing its tabs after Ctrl+W, Rust reports that it could not verify closure.
- Where the live Python app crashes, Rust does what was meant: "ask first" in the middle of a task, "chess move" with only a sign behind it, a note of the last task that cannot be read.

## What only the user can try

On the real screen nothing has been pressed, typed or photographed yet.

0. The first start beside the Python app: does the line name everything that came over, do the logins open, are the shortcuts free after the Python app is closed.
1. **Black boxes over passwords.** `cargo run --release -p xenode-screen --example boxes`: a small window with an invented password opens for a second, one picture is taken of it, and the dots are looked at. It touches neither mouse nor keyboard.
2. Typing into Notepad, WhatsApp and the calculator; dragging; Escape and a click while a task runs.
3. Whether the pointer glides as it does now.
4. The microphone with Sarvam: a sentence with a pause in it, "Stop" in the middle of a task, a song from the loudspeaker meanwhile, "Hey" and the name after a rest, the lock screen, dictation into Notepad and WhatsApp.
5. "Show numbers" and "Show grid" in a real app, and a click by number. "Log me in" on a page of their own.
6. A chess site: is the board found, does the arrow lie right.
7. The plan against the real account, and an answer from the real AI.
8. A quick program on a real window, then the same task again to exercise learned moves and OCR.

The Python hook test for a synthetic active Qt modal has no direct Rust counterpart. Settings uses a modeless native sheet, and Welcome handles its own voice commands. The generic Qt modal fallback is outside the Rust test coverage.

## From the first Rust slices

The branch began as a rewrite of the original open-source project. Its web windows, its commands and `crates/core` are gone since stage 2 (last seen in `a94cb59`): nothing of the Python app used them.

The command line, the MCP server, protocol and brain of the original project and its clients for macOS and Linux (`src/xenode_ease`, `clients`, `app`, `protocol`) are not part of this port: the user's Windows app does not use them. Nothing there is changed or removed.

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

| Crate | What it is | Python |
| --- | --- | --- |
| `crates/py` | How Python reads text: `re`, `str`, `difflib`, `json`, `urllib.parse`, numbers. A small matcher of its own instead of `regex`, because the rules were measured with Python's `re` | standard library |
| `crates/mind` | What the user's words mean. Text rules only | `mind intent router(parse) names window_actions(parse) onpage(find) launcher(names) tongues tamil called numerals spelling spoken likeness styles`, the privacy rules of `cloud` and `cloud_drive` |
| `crates/lines` | What the model is shown and what it may answer: the list of the screen, the guides, the parser | `listed`, and the text parts of `agent`, `eyes`, `research` |
| `crates/fixtures` | Holds Rust against what Python did. Only for tests | |
| `crates/core` | Account, plan, provider requests and local records of the first Rust slices | |
| `src-tauri`, `src` | The desktop process and its web windows | `ffdesk` |

## Stages

| Stage | What | State |
| --- | --- | --- |
| 0 | Baseline frozen, fixtures from the live code | Done |
| 1 | `lines` and `mind` | Done |
| 2 | Floating UI, Settings and Welcome | Next |
| 3 | `screen`: windows, UI Automation, capture | Open |
| 4 | `hands`, stop and take-over | Open |
| 5 | `cloud`, Codex and the agent loop | Open |
| 6 | `ear` with Sarvam, always listening | Open |
| 7 | Tabs, messages, dictation, research, reading, calendar | Open |
| 8 | Passwords and codes, memory, styles, languages, name, local speech model | Open |
| 9 | Reflexes, drawing, chess, numbers and grid | Open |
| 10 | Plan and credits, installer, signed updates, move of the user's data | Open |

## Every Python file

State: **done** is ported and tested, **part** says what is missing, **open** is not begun, **not ported** has its reason.

### `ffdrive`

| File | Lines | Rust | State |
| --- | --- | --- | --- |
| `a11y.py` | 144 | | open, stage 3 |
| `agent.py` | 2064 | `lines::proof` | part: `worded`, `proof_of`, `looks`, `choice`. The agent itself is stage 5 |
| `bench.py` | 178 | | not ported: a switch for benchmark runs of the Python app |
| `browser_actions.py` | 300 | `mind::browser_actions` | part: `intent`, `host_in`. Tabs are stage 7 |
| `called.py` | 259 | `mind::called` | done |
| `chess.py` | 861 | | open, stage 9 |
| `chessboard.py` | 488 | | open, stage 9 |
| `chesstable.py` | 524 | | open, stage 9 |
| `cloud.py` | 1454 | `mind::withheld` | part: what must not leave the PC. Requests are stage 5 |
| `cloud_drive.py` | 480 | `mind::privacy` | part: covers and veils. The provider is stage 5 |
| `cloud_worker.py` | 84 | | open, stage 5 |
| `consent.py` | 64 | | open, stage 7 |
| `dictate.py` | 886 | | open, stage 7 |
| `documents.py` | 175 | | open, stage 7 |
| `downloads.py` | 162 | | open, stage 7 |
| `evidence.py` | 190 | | open, check the callers in `host.py` |
| `eyes.py` | 5311 | `lines::proof` | part: `told_of`, `pressable`, `wrong_length`. The rest is stages 5, 7 and 9 |
| `far_ear.py` | 401 | | open, stage 6 |
| `foundry.py` | 112 | | open, stage 5 |
| `ground.py` | 122 | | open, stage 4 |
| `habits.py` | 176 | | open, stage 9 |
| `host.py` | 2655 | | open, stage 5 |
| `indic_ear.py` | 241 | | open, stage 8 |
| `intent.py` | 359 | `mind::intent` | done, without `State`, `Operation` and `Goal` of the planner without eyes |
| `launcher.py` | 346 | `mind::launcher` | part: names and addresses. Starting apps is stage 4 |
| `leftovers.py` | 26 | | open, stage 5 |
| `likeness.py` | 230 | `mind::likeness` | done |
| `listed.py` | 1918 | `lines::listed`, `lines::guides` | done |
| `local_ear.py` | 636 | | open, stage 6 |
| `media.py` | 244 | | open, stage 7 |
| `memory.py` | 282 | | open, stage 8 |
| `mind.py` | 1041 | `mind::mind` | done |
| `names.py` | 607 | `mind::names` | part: finding by name. `click` is stage 4 |
| `nowplaying.py` | 151 | | open, stage 7 |
| `numerals.py` | 223 | `mind::numerals` | done |
| `office.py` | 218 | `core::account` | part, stage 10 |
| `onpage.py` | 1279 | `mind::onpage` | part: what is meant on a page. Pressing it is stage 7 |
| `openline.py` | 329 | | open, stage 5 |
| `parity.py` | 341 | | open, stage 3 |
| `pointer.py` | 186 | | open, stage 9 |
| `program.py` | 383 | | open, stage 9 |
| `reading.py` | 182 | | open, stage 9 |
| `reflex.py` | 1410 | | open, stage 9 |
| `research.py` | 220 | `lines::research` | part: texts. Fetching is stage 7 |
| `router.py` | 1152 | `mind::router` | part: `parse`. Carrying it out is stage 4 |
| `sarvam_ear.py` | 265 | | open, stage 6 |
| `selfmail.py` | 159 | | open, stage 7 |
| `sequence.py` | 92 | | open, check the callers in `host.py` |
| `spelling.py` | 205 | `mind::spelling` | done |
| `spoken.py` | 321 | `mind::spoken` | done |
| `steps.py` | 480 | | open, stage 4 |
| `stockfish.py` | 166 | | open, stage 9 |
| `strokes.py` | 143 | | open, stage 9 |
| `styles.py` | 274 | `mind::styles` | done |
| `switching.py` | 286 | | open, stage 4 |
| `tamil.py` | 292 | `mind::tamil` | done |
| `tongues.py` | 401 | `mind::tongues` | done |
| `uia.py` | 1059 | `mind::rows` | part: the row. The client is stage 3 |
| `vault.py` | 950 | | open, stage 8 |
| `window_actions.py` | 2239 | `mind::window_actions` | part: what is asked for. Doing it is stage 4 |
| `windows_ear.py`, `.ps1` | 196 | | open, stage 8 |
| `winutil.py` | 1028 | `mind::window` | part: the type. The calls are stage 3 |

### `ffdesk`

| File | Lines | Rust | State |
| --- | --- | --- | --- |
| `account.py` | 486 | | open, stage 10 |
| `brain.py` | 638 | | open, stage 2 |
| `caption.py` | 252 | | open, stage 2 |
| `codex.py` | 725 | | open, stage 5 |
| `colours.py` | 172 | | open, stage 2 |
| `common.py` | 246 | | open, stage 2 |
| `continuous.py` | 749 | | open, stage 6 |
| `cursors.py` | 105 | | open, stage 2 |
| `desk.py` | 374 | | open, stage 5 |
| `dictation.py` | 707 | | open, stage 7 |
| `field.py` | 328 | | open, stage 2 |
| `glass.py` | 529 | | open, stage 2 |
| `handsfree.py` | 8 | | open, stage 2 |
| `journal.py` | 230 | | open, stage 5 |
| `kit.py` | 794 | | open, stage 2 |
| `microphone.py` | 330 | | open, stage 6 |
| `overlay.py` | 781 | | open, stage 2 |
| `own.py` | 273 | | open, stage 6 |
| `plan.py` | 2004 | | open, stage 5 |
| `plans.py` | 264 | | open, stage 2 |
| `private.py` | 1181 | | open, stage 8 |
| `reach.py` | 1106 | | open, stage 9 |
| `remember.py` | 445 | | open, stage 8 |
| `runtime.py` | 937 | | open, stage 5 |
| `service_group.py` | 51 | | open, stage 5 |
| `settings.py` | 1019 | | open, stage 2 |
| `setup.py` | 525 | | open, stage 2 |
| `signin.py` | 144 | | open, stage 2 |
| `silero.py` | 100 | | open, stage 6 |
| `speech.py` | 47 | | open, stage 6 |
| `spoken.py` | 191 | | open, stage 8 |
| `status.py` | 448 | | open, stage 2 |
| `theme.py` | 111 | | open, stage 2 |
| `watch.py` | 94 | | open, stage 5 |
| `welcome.py` | 284 | | open, stage 2 |
| `FreefallDesk.pyw` | 137 | | open, stage 5 |

## Proof so far

The numbers are those of the whole recording. A selection of it lies in `migration/fixtures`, so that the tests run without the Python app.

| Group | Functions | Cases | Same | Different |
| --- | --- | --- | --- | --- |
| `re` on all 1,210 patterns of the app, each as `search`, `match`, `fullmatch`, `finditer`, `sub` and `split` | 6 | 29,610 texts | 29,610 | 0 |
| Text, ratios, numbers, JSON | 40 | 72,918 checks | 72,918 | 0 |
| Languages, the name, numbers, spelling | 26 | 38,040 | 38,040 | 0 |
| What stays on the PC, names of apps and sites | 23 | 26,572 | 26,572 | 0 |
| Steps, commands, names on the screen, what is played, styles, what is read out | 104 | 82,319 | 82,319 | 0 |
| The list, the parser, who is meant, what is told | 56 | 29,246 | 29,246 | 0 |
| Guides, byte by byte | 18 texts | 18 | 18 | 0 |

## From the first Rust slices

The branch began as a rewrite of the original open-source project. These parts of it stay:

| Part | Where | State |
| --- | --- | --- |
| Account, device link, plans, checkout, promo codes | `crates/core/src/account.rs` | Tested against invented answers, never against the real account. Goes into stage 10 |
| Requests to Fireworks, DeepSeek and a model on this PC | `crates/core/src/generation.rs` | Is replaced in stage 5 |
| Recorded speech to text with Sarvam | `crates/core/src/voice.rs` | Is replaced in stage 6 |
| Notes per app, read-only task history, command preview | `crates/core` | Not in the Python app of the user. Stays until stage 2 replaces the window, then it goes |
| Command line, MCP server, protocol and brain of the original project, macOS and Linux clients | `src/xenode_ease`, `clients`, `app`, `protocol` | Not part of this port: the user's Windows app does not use them. Nothing there is changed or removed |

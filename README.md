# Xenode Ease

Xenode Ease listens to you, looks at your screen, does what you ask on your PC, checks whether it worked, and writes the answer on the screen. It can be used with your voice alone.

It is one Windows program written in Rust. It paints its own windows, so no browser or web view is needed. Tauri only packs the installer.

## Build and test

You need Windows 11, stable Rust (1.89 or newer) for `x86_64-pc-windows-msvc` with `rustfmt` and `clippy`, and the Visual Studio C++ build tools.

```powershell
cargo run -p xenode-desktop
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

The tests use an invented screen, local servers and desktops that nobody sees. A few measure how fast a stop works. Set `XENODE_NO_CLOCK=1` to leave those out on a busy PC.

The installer also needs Node.js 24:

```powershell
npm ci
npm run pack
```

[src-tauri/README.md](src-tauri/README.md) explains the installer, the parts that are not in this repository, and signed updates.

## Where things are

| Folder | What it does |
| --- | --- |
| `src-tauri` | The program itself, its watcher, the installer and updates |
| `crates/desk` | The app: windows, settings, plan and tasks |
| `crates/task`, `crates/agent` | A task as its own process, and the AI that sees the screen |
| `crates/thinker`, `crates/cloud` | The way to the AI, through Codex or directly to a provider |
| `crates/mind`, `crates/lines` | What the user's words mean; what the AI is shown and may answer |
| `crates/screen`, `crates/hands` | Reading windows; mouse, keyboard, tabs and apps |
| `crates/ear`, `crates/sound` | Listening as its own process; microphone and speech models |
| `crates/glass`, `crates/kit`, `crates/float` | Painting, controls, and what floats over other apps |
| `crates/secrets`, `crates/memory`, `crates/home` | Logins, what the user has told it, and its files |
| `crates/program`, `crates/reflex`, `crates/reading` | Small programs written by the AI, quick reactions, reading text in pictures |
| `crates/chess`, `crates/board` | Chess, and the board on the screen |
| `crates/moving`, `crates/update`, `crates/group` | Taking over data from the older app, new versions, ending processes |
| `crates/py` | Text rules that behave like Python's, which the patterns were measured with |
| `crates/theatre`, `crates/fixtures` | Only for tests: the invented Windows, and the recorded results in `crates/fixtures/data` |

The name of the product stands in `src-tauri/tauri.conf.json` and nowhere else.

[MIT license](LICENSE)

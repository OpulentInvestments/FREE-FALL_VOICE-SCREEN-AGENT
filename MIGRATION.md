# Xenode Ease desktop rewrite

Baseline: `python-final` at `2f6a5c8444f10b2ba8e6f3a5b477111a828541c9`. The existing implementations remain available while their replacements are verified. This branch is a migration in progress.

The current desktop targets Windows x64, universal macOS, and Linux x64. It follows the custom Xenode Ease blossom, command bar and Settings in the newer local desktop. Billing and provider contracts were reconciled against that code and the existing Xenode account routes.

## Audit and source index

[The source inventory](migration/inventory.json) indexes every baseline tracked path, documented workflow heading, Python runtime declaration, launcher candidate, CLI option, environment variable, literal route, and Python background worker creation site found in the baseline. The inventory is static. Dynamic routes, plugins, usage by external consumers, and sites called through reflection remain review items. File presence or the absence of direct references is insufficient evidence for deletion.

| Area | Baseline implementation and entry points | Intended boundary |
| --- | --- | --- |
| Windows tray | `windows-local/Start.bat`, `XenodeEase.pyw`, `ffdesk/main.py`; tray, command field, status pill, captions, overlay, onboarding, AI model, General, Memory, Voice, Safety, About, sign-in, confirmation, dictation, diagnostics | Tauri tray and React screens; capture protection, system hotkeys, and native overlays owned by Rust |
| Windows workers | `ffdesk/runtime.py`, `plan.py`, `continuous.py`, `watch.py`, `ffdrive/host.py`, `cloud_worker.py`, local/remote/live ASR workers, Piper, `PanelHost.ps1`, `PanelBrain.py`, `Approve.py` | Rust task coordinator, process supervision, worker cancellation and typed UI events |
| CLI and protocol | `xenode-ease`, `python -m xenode_ease`, native Windows/Linux clients, macOS menu app, loopback brain, MCP and speech service | Retain external CLI commands and protocol endpoints. Replace old UI-only JSON lines with Tauri commands and events |
| Build and support | Test benches, package scripts, signed updates, source installer, docs site, GitHub workflows | Preserve existing support contracts. The rewrite targets Windows NSIS, Linux DEB and AppImage, and a universal macOS DMG |
| Non-Windows implementations | `app/`, `clients/linux/`, `scripts/build_dmg.sh`, Linux AppImage and Homebrew packaging | Review genuinely platform-specific behavior for Windows equivalents before removing packaging and old UI |

### External contracts

- CLI entry points are `run`, `doctor`, `models`, `replay`, `bench` (including `live`), `serve`, `speech-model`, `mcp`, `update check|download`, and `notes list|add|remove|clear`. Preserve flags, exit codes and machine-readable outputs. The native clients expose their own task, connect, probe and bench entry points. The inventory locates argument declarations and launcher sources.
- Brain WebSocket `/v1/session` defaults to loopback port 8765. Its [versioned schema](protocol/xenode-ease-protocol.v1.json) is the normative envelope and binary JPEG/PCM contract. Keep Windows owner-only control descriptor plus the JSON request/response shape in `server/__init__.py`. Local tokens and owner-proof domain labels must continue to interoperate.
- MCP uses stdio or loopback streamable HTTP (`/mcp`) and exposes run task, task status, tasks, act, point, decide, stop, and set mode. Keep the names, arguments, results and consent behavior. Windows speech service exposes `GET /`, `GET /health` and authenticated WebSocket `/hear` with binary audio and numbered partial/final replies in `windows-local/server/ear.py`.
- Input/output files include `xenode-ease.toml`, `xenode-ease.env`, `desk-settings.json`, `profiles.json`, model catalogs and picks, `app-notes.json` version 1, personal memory/word lists, encrypted vault, logs and benchmark JSONL, WAV fixtures, routines and release metadata. Preserve real user files and keep Windows Credential Manager/DPAPI data in their current security boundary. Configuration sources, direct env references and paths are indexed with their source locations.
- `tasks.sqlite` declares `tasks(id,title,status,created,updated)`, `notes(id,task_id,text,created)`, and `history(id,task_id,session,kind,text,created)`. The task states are active/queued/done, times are REAL epoch seconds, IDs are integer primary keys, and `notes_by_task` indexes the notes relation. Keep the schema and ID precision at client boundaries; validate older schemas before applying any migration.
- Per-app notes store `{"version":1,"apps":{"App":["text"]}}`, in file insertion order. A missing version means version 1. The original CLI also returns `ok/error/app/apps/enabled`. Storage parity does not complete CLI or prompt integration.
- Keep frame rounding, clamping, and wide integer behavior covered by the existing command/event parity fixtures. Inventory each arithmetic path before changing representation. Use explicit ties-to-even, checked arithmetic and Euclidean operations where the baseline requires them. No inference about Decimal or timezone parity is made without fixtures.

### Dependency mapping

These are candidates for the ports, with build and platform-only packages mapped to the owning tool or Windows API. No runtime Python exception has been approved.

| Python dependencies | Rust or build replacement |
| --- | --- |
| `mcp` | `rmcp`, with explicit schema parity checks |
| `anyio`, `uvicorn`, `starlette`, `sse-starlette`, `python-multipart` | `tokio`, `axum`, `tower-http`, `multer` |
| `httpx`, `httpcore`, `h11`, `httpx-sse`, `websockets`, `python-socks`, `certifi`, `idna` | `reqwest`, `hyper`, `eventsource-stream`, `tokio-tungstenite`, SOCKS connector support, `rustls-native-certs`, `idna` |
| `pydantic`, `pydantic-core`, `pydantic-settings`, `attrs`, `annotated-types`, `typing-inspection`, `typing-extensions` | typed Rust structs, `serde`, `validator`, `toml`, Rust type system |
| `jsonschema`, `jsonschema-specifications`, `referencing`, `rpds-py` | `jsonschema` and its reference resolver; verify validation output |
| `cryptography`, `pyjwt`, `msgpack`, `python-dotenv` | established `ring`/RustCrypto libraries, `jsonwebtoken`, `rmp-serde`, `dotenvy` |
| `pywin32`, `mss`, `pillow`, `sounddevice`, `PySide6` | `windows`, native Windows capture, `image`, `cpal`/WASAPI, Tauri/React |
| `pyobjc-core` and Cocoa, Quartz, ScreenCaptureKit, ApplicationServices, AVFoundation, CoreMedia, CoreAudio and CoreText bindings | Windows UI Automation, Graphics Capture, DWM, WASAPI, Media Foundation, SAPI and Tauri; platform-specific behavior needs review |
| `onnx-asr`, `onnxruntime`, `numpy`, `flatbuffers`, `protobuf`, `sympy`, `mpmath` | `ort`, `ndarray`, `flatbuffers`, `prost`, model export or tested numeric kernels |
| `transcribe-cpp`, `transcribe-cpp-native`, `piper-tts` | verified C/C++ binding or ONNX deployment at the same model settings |
| `cffi`, `pycparser`, `click`, `packaging`, `setuptools` | `windows`/FFI and `bindgen`, `clap`, `semver`, Cargo |
| `coloredlogs`, `humanfriendly` | `tracing-subscriber` and typed locale-aware formatting |
| `pytest`, `iniconfig`, `pluggy`, `pygments`, `coverage` | Cargo tests, Vitest, and `cargo-llvm-cov` |

### Cleanup decisions

- **No runtime feature removed.** The two old UI surfaces, non-Windows launchers, and native support tools still have documented callers or existing packaging/CI references. They will be removed after equivalent behavior is verified or their platform-only status is reviewed.
- The Rust command parser, protocol codec, safety rules, and Windows native client already exist under `clients/`. Reuse these as reference implementations instead of adding a second version. Existing Python-versus-Rust fixtures and active integrations show they cannot yet replace the entire brain.
- The potential duplicates (three native shell clients, multiple provider streams, OCR/accessibility capture and multiple speech workers) serve different contracts today. No dependency is marked unused solely from the static scan. No user data, model, vault or database is removed.

## Feature checklist

`Done` means implemented at the named boundary. `Verified` means the listed behavior passed its captured fixture or contract check. A partial screen does not verify the underlying full workflow.

| Feature | Target | Status |
| --- | --- | --- |
| Single-line command validation, normalization and structured rejection | Rust core, command preview screen | Verified in Rust against 27 captured inputs; Windows screen pending |
| Contextual element IDs and streaming planner parser | Existing Rust lines crate integrated with task state | Not started |
| Local per-app notes CRUD, limits, matching and v1 file format | Rust core and notes screen | Verified storage against 15 captured operations; Windows screen pending |
| Legacy per-app notes import without overwriting the source | Rust core and app-data setup | Verified portable import, preserving source bytes and existing destination; native Windows path pending |
| Notes CLI and scoped prompt integration | Rust CLI and planner | Not started |
| Desktop bundling, resizing, system themes and navigation | Tauri/React, NSIS, DMG, DEB and AppImage | Windows package and native WebView2 smoke checks. Linux DEB and AppImage startup on Debian 12 under Xvfb. macOS requires a native runner |
| First-run checks, walkthrough, provider choice and consent | Onboarding screen and Rust permission state | Setup walkthrough in General. First-run gating and native permission checks are open |
| Text command entry, task plan, results, stop and resume | Task screen, commands and progress events | Text entry and cancellable streaming answers work. Task plans, steps and resume are open |
| Tray, shortcuts, hidden status pill, target companion and captions | Tauri and native desktop surfaces | Tray, show/stop shortcuts and blossom status exist. Target companion and desktop captions are open |
| Dry-run planning and explain-only Guide | Rust planner and preview | Not started |
| Background and Drive execution, takeover, Esc twice, stale target checks | Windows Rust execution and safety | Not started |
| Instant commands, repeats, app/window/browser/media shortcuts | Rust local intent and dispatch | Not started |
| Visible window/screen capture, monitor mapping and frame filtering | Windows capture workers | Not started |
| Window selection, UI Automation, private scope, secure-desktop guards | Native Windows boundary | Not started |
| Provider configuration, discovery, validation and local endpoints | Rust adapters and AI model settings | Fireworks DeepSeek, DeepSeek API, paid gateway, and loopback OpenAI-compatible models. Other providers and discovery are open |
| Device linking, plans, payments, promo codes and credit balance | Rust client for Xenode account and gateway | Covered by offline route fixtures. Live Razorpay and account approval require a configured deployment |
| Usage and credit reporting | Existing gateway for paid usage and Rust SQLite for local device totals | Plan view and local day/month counters. A legacy settings snapshot can be imported once. Continuous listening budget and voice checkout are open |
| Codex sign-in, provider bridge and local/cloud planning | Rust coordinator and sign-in UI | Not started |
| Model decision and completion verification, retries and fallback | Rust decision layer | Not started |
| Named destination disclosure and consent | Rust policy plus consent screen | Not started |
| Sensitive text/audio handling, password and OTP entry, Windows vault | Windows Credential Manager and private flows | Not started |
| Reminder memory, preferences, aliases, spoken words and saved routines | Rust stores and Memory UI | Not started |
| Microphone permission, device switching, mute, push-to-talk | Native audio and Voice screen | Record, stop, cancel and edit a transcript using the default microphone. Hold-to-talk registered where global shortcuts are supported. Device selection and native shortcut verification are open |
| Continuous listening, wake/sleep phrases, multilingual ASR and dictation | Cancellable speech workers | Not started |
| Local/hosted speech, streamed partials, echo cancellation and VAD | Rust audio and inference | Sarvam direct and through the paid gateway. Optional Whisper transcription uses the existing loopback HTTP contract. Built-in speech models, live partials and echo cancellation are open |
| Full-duplex live voice, interruption, speech replies and playback | Rust live session and audio workers | Not started |
| On-device model install, selection and removal | Model store and Voice settings | Not started |
| Visual pointing, drawing, labels and accessibility readout | Overlay and native canvas | Not started |
| Research, documents, messages, handoff and chess | Rust workflows and task UI | Not started |
| Read legacy SQLite task history, notes and activity | Rust query layer and read-only history screen | Verified against captured tasks, notes, event ordering and timestamps, without changing the database; Windows screen pending |
| Active/queued task mutation and six-clock history | Rust state, storage, protocol and history detail | Not started |
| Diagnostics, individual clocks, replay, local benchmarks and logs | Diagnostics and compatible CLI | Not started |
| Automatic updates, signature checks, staging, restart and recovery | Rust updater and About screen | Not started |
| Loopback brain WebSocket, owner control and media framing | Rust service and protocol layer | Not started |
| External MCP tools and speech service | Rust services | Not started |
| Remaining CLI commands and native launch flags | Rust CLI and Windows launch settings | Not started |
| Remaining data, preferences and credential migration | Rust stores, Windows app-data and credential APIs | Not started |

## Baseline and fixtures

The baseline suite ran on Linux with temporary test data. It reported 5,206 passed, 49 skipped and one failure. The portable Windows benchmark subset reported 23 passed and 67 subtests passed. Windows-native GUI, WASAPI, Credential Manager, registry and real installer checks require Windows. The first captured fixtures use synthetic inputs and the actual pre-rewrite command parser and notes store, plus the task store and its SQLite schema. No provider keys or paid inference were used. See [fixtures](migration/fixtures).

Baseline bug: the existing speech stop test rejects “XenodeEase, stop.” in the shared voice path. Preserve the failing test and address the stop grammar in the voice migration. Linux has no Windows GUI or native NSIS runtime in this workspace. Existing background-worker and service integrations need verified Windows replacements before deleting their launch paths. No external behavior bug was changed during the audit.

## Verification and release status

- Portable rewrite checks run from the repository root. The desktop workflow exercises the Windows webview with temporary profile data and builds platform-specific artifacts on native Windows, macOS and Linux runners.
- Manual Windows checks for the current slices: launch the installed app, resize to the minimum window size, toggle system light and dark, and navigate by keyboard. Exercise accepted, rejected, and unrecognized command lines. Import synthetic app notes once, add and remove notes, clear notes, and confirm the original file stays intact. Open a synthetic task database, search and inspect a task, and verify that the database remains byte-for-byte unchanged. Exercise the missing/corrupt data and loading states.
- Remaining Python is the baseline implementation. It is retained pending parity, with no packaged Python sidecar. The requested `git ls-files` pattern lists 549 tracked paths. All still-unverified features remain open in the checklist.

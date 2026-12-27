# Xenode Ease

Xenode Ease is a voice and screen assistant. The Rust desktop uses Tauri and the custom Xenode Ease interface. This branch is an in-progress rewrite. See the [migration checklist](MIGRATION.md) for the status of the desktop automation, CLI, and service ports.

The desktop includes the command field, text answers through DeepSeek, editable Sarvam transcripts, Plan settings, per-app notes, command preview, and read-only legacy task history. The Plan page uses the existing account and payments service. The payment page opens in the system browser.

## Develop and build

Install Node.js 24, stable Rust with `rustfmt` and `clippy`, and the platform prerequisites below.

| Platform | Requirements | Release bundles |
| --- | --- | --- |
| Windows | Visual Studio C++ build tools and a Windows SDK, Microsoft Edge WebView2 | NSIS x64 |
| macOS | Xcode command-line tools, both Apple Rust targets for a universal build | Universal app and DMG |
| Linux | GTK and WebKitGTK 4.1 development packages, ALSA, D-Bus, appindicator, librsvg and libxdo. CI uses Ubuntu 22.04 | x64 AppImage and DEB |

```sh
npm ci
npm run tauri dev
npm run tauri build -- --locked
```

The workflow builds each platform on its corresponding runner. Packages land under the build target's `release/bundle` directory. Release distribution requires the publisher's signing credentials and macOS notarization. See the [Tauri distribution guide](https://v2.tauri.app/distribute/).

## Set up the plan and providers

A plan-enabled build needs both `XENODE_EASE_OFFICE` and `XENODE_EASE_GATE`, pointing to the existing Xenode account service and usage gateway. Supply them at build time, in the environment, or in `xenode-ease.env` in the desktop app config directory. The app also accepts the legacy names `FREEFALL_OFFICE` and `FREEFALL_GATE` at runtime. Use HTTPS for hosted services.

The account service still owns subscriptions, Razorpay checkout, promo codes, grants and usage. The gateway authorizes plan-funded DeepSeek and Sarvam requests and reports usage to the ledger. To use provider credentials directly, choose Fireworks, DeepSeek, or Sarvam in Settings and save the provider key in the system credential store. The process can also read `FIREWORKS_API_KEY`, `DEEPSEEK_API_KEY`, and `SARVAM_API_KEY` from its environment. Linux needs an unlocked Secret Service collection for saved keys.

For on-device transcription, choose Local Whisper in Voice settings and run an OpenAI-compatible Whisper server on the same machine. The default is `http://127.0.0.1:8178/v1`. Override it with `XENODE_EASE_WHISPER_LOCAL_BASE_URL` using a literal loopback address.

For on-device answers, choose Local model in AI model settings. Set `XENODE_EASE_LOCAL_MODEL` to the installed model ID at your OpenAI-compatible endpoint. The default base URL is `http://127.0.0.1:11434/v1`. Override it with `XENODE_EASE_LOCAL_MODEL_BASE_URL` using a literal loopback address.

## Verify

```sh
npm run lint
npm run test
npm run build
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

On Windows, `node scripts/test-desktop.mjs target/x86_64-pc-windows-msvc/release/xenode-desktop.exe` exercises the compiled app with temporary notes, usage, and task data. The Rust service tests use loopback fixtures for account and checkout routes, streaming generation, and speech recognition.

## Workspace

- `crates/core` contains the Rust logic and compatibility fixtures. `npm run generate:types` regenerates TypeScript contracts.
- `src-tauri` owns the desktop process, microphone, credential store, window and system tray.
- `src` contains the interface. It follows the custom Xenode Ease command bar, blossom, and Settings structure.

The notes screen imports the existing v1 per-app notes file on first use. Existing task history stays readable in place. The Plan page imports existing device usage from `desk-settings.json` when the file is available in the legacy directory. Set `XENODE_EASE_DATA_DIR` to override that directory and `XENODE_EASE_DESKTOP_DATA_DIR` to override the new desktop data directory.

[MIT license](LICENSE)

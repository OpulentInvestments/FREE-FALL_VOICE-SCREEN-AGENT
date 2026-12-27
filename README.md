# Xenode Ease

Xenode Ease is a desktop voice and screen assistant. This branch contains its Windows 10/11 x64 rewrite in Rust and Tauri v2.

The rewrite currently previews Windows command lines, manages per-app notes, and reads existing SQLite task history. The existing CLI, voice and agent workflows remain in the baseline source while their Rust replacements are verified. [Migration checklist and contracts](MIGRATION.md)

## Run the Windows rewrite

Use Node.js 24, stable Rust with `rustfmt` and `clippy`, the Visual Studio C++ build tools with a Windows SDK, and Microsoft Edge WebView2.

```powershell
npm ci
npm run tauri dev
```

Native installer build:

```powershell
npm run tauri build -- --target x86_64-pc-windows-msvc
```

The Windows workflow runs the same checks and uploads the NSIS installer under `xenode-ease-windows-x64` when the build succeeds. Local output is under `target/x86_64-pc-windows-msvc/release/bundle/nsis/`.

## Workspace

- `crates/core` contains Rust business logic and compatibility tests with no Tauri dependency.
- `src-tauri` owns the desktop window, the app-data path, and the Rust command bridge.
- `src` contains the React/TypeScript interface. `npm run generate:types` regenerates its contracts from Rust.
- `migration/fixtures` contains offline fixtures captured before the rewrite.

The notes screen imports the existing v1 per-app notes file into the Windows app-data folder on first use. The source is kept intact. The old and new notes stores are independent after import. Task history reads the legacy SQLite database in place without writing to it.

The original application and installation instructions are preserved at tag `python-final`.

[MIT license](LICENSE)

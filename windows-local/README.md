# Xenode Ease for Windows

Xenode Ease listens to you, looks at your screen, does what you ask on your PC,
checks whether it worked and writes the answer on the screen. It can be set up
and used with your voice alone.

One model gets your own words together with a picture of the window in front and
decides what they mean. There are no rules for single websites. A few commands
that mean the same everywhere, such as "stop", "scroll down" or "volume up",
need no model. What you say while it works changes what it does next.
It can write and draw over every app, and does longer research over several
pages. With Foundry and OpenAI the model may also use its own computer tool;
every action goes through the same checks.
[HANDS-FREE.md](HANDS-FREE.md) has everything you can say,
[PRIVACY.md](PRIVACY.md) says what leaves the PC, and
[TEST-RESULTS.md](TEST-RESULTS.md) says what works and what does not yet.

## Install

Close the tray app if it is running, then copy the contents of this directory or extract
`xenode-ease-windows.zip` into that folder. Keep Python 3.15 with PySide6
available and run `Start.bat` or open `XenodeEase.pyw` with `pythonw.exe`.
Say “Hey Xenode Ease” to address the app.

The desktop ZIP contains source only. It requires the Xenode Ease Windows
client and Python brain under `app/`. Build the MSI from this branch with
`clients/windows/packaging/build-msi.ps1`, then copy its installed `bin/` and
`brain/` directories into `app/` in the tray application's folder. For local models,
`PanelHost.ps1` uses llama.cpp under `llama/`, Whisper under `whisper/` and
the files named in the launcher under `models/`. On-device hands-free speech
can use a Vulkan llama.cpp build with `Qwen3-ASR-1.7B-Q8_0.gguf` and
`mmproj-Qwen3-ASR-1.7B-BF16.gguf` from `ggml-org/Qwen3-ASR-1.7B-GGUF`.
An optional `whisper-vulkan/` runtime enables GPU transcription.
See [CLOUD-SETUP.md](CLOUD-SETUP.md) for provider and speech server options.

## Updates

Choose **Check for updates** in the tray or **Settings → About**. To check
daily and download updates in the background, turn on **Automatically check
for updates** on the About page. When a download is ready, choose **Install
Xenode Ease** in the tray and the app restarts when no task is active. The app keeps using your existing settings, local models and credentials.
The launcher, service scripts and runtime dependencies are serviced through
the manual installation above.

Xenode Ease accepts stable, immutable GitHub releases from this repository
with the `xenode-ease-desktop-vMAJOR.MINOR.PATCH` tag and a matching SHA-256 digest.
It stages the desktop code alongside the installation and switches versions
on restart. For recovery, quit the tray app and run
`pythonw.exe XenodeEase.pyw --base` to start the original desktop code. To
keep using the original version, quit and remove the
`.xenode-updates/current` file.

### Publish a release

Enable **Settings → General → Releases → Enable release immutability** on
GitHub. Bump `xenode-version.txt`, commit the change on the release branch,
then push a matching tag such as `xenode-ease-desktop-v1.1.1`. The **Xenode Ease
Windows desktop release** workflow builds the ZIP and attaches it to a draft.
Review and publish the draft. The updater will see it once GitHub reports that
the release is immutable and provides the asset digest. The first Xenode Ease
build on this channel must be installed manually with its matching client and brain.

## Benchmark

See [tests/benchmark/README.md](tests/benchmark/README.md) for the cases and how to run them, and
[ARCHITECTURE-AUDIT.md](ARCHITECTURE-AUDIT.md) for the design review.

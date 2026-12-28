#!/bin/sh
# Build the standalone chart demo. It never starts the Freefall host or a screen share.
set -eu
cd "$(dirname "$0")/.."
case "${1-}" in
    --replay) exec swift run GazeDemo --replay ;;
    --mandarin|--build-only|--check-review|--check-movie|"") ;;
    --model)
        if [ "$#" -ne 2 ] || [ ! -d "$2" ] || [ "${2#/}" = "$2" ]; then
            echo "Supply an absolute path to a local .mlmodelc directory." >&2
            exit 2
        fi ;;
    *) echo "Usage: $0 [--mandarin | --replay | --check-review | --check-movie | --build-only | --model /path/to/encoder.mlmodelc]" >&2; exit 2 ;;
esac
swift build --product GazeDemo
bin="$(swift build --show-bin-path)"
bundle="$PWD/.build/Gaze Review.app"
mkdir -p "$bundle/Contents/MacOS"
cp "$bin/GazeDemo" "$bundle/Contents/MacOS/GazeDemo"
cat >"$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>ai.freefall.gaze-review</string>
    <key>CFBundleName</key><string>Gaze Review</string>
    <key>CFBundleExecutable</key><string>GazeDemo</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>NSCameraUsageDescription</key><string>Estimate gaze on the sample charts. Camera images stay on this Mac.</string>
    <key>NSMicrophoneUsageDescription</key><string>Speech is recognized on your Mac. Recording a take saves your voice in a local video.</string>
    <key>NSSpeechRecognitionUsageDescription</key><string>Use on-device speech recognition to find when you said “this”.</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
case "${1-}" in
    --check-movie) exec "$bundle/Contents/MacOS/GazeDemo" --check-movie ;;
    --check-review) exec "$bundle/Contents/MacOS/GazeDemo" --check-review ;;
    --mandarin) open -n "$bundle" --args --mandarin ;;
    --build-only) echo "$bundle" ;;
    --model) open -n "$bundle" --args --model "$2" ;;
    *) open -n "$bundle" ;;
esac

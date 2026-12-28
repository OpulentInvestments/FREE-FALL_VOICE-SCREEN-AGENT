# What was I looking at when I said “this”?

You look at the chart on the left, ask **“What’s this?”**, then glance right before finishing. Which chart should Freefall describe?

With gaze enabled, **Live** can use the location you were looking at when you said “this”. Say hello, ask about a chart, then follow up in the same conversation. Ordinary chat can proceed without a gaze match. This experimental mode is read-only and off by default.

## Try gaze in Live

1. [Build the Mac app](../README.md#the-macos-app) with `make app-debug` and let the app start its local brain from the same checkout. Use Gemini Live 1 and DeepSeek Flash at their default endpoints, save both keys, and share the built-in display. Ask by voice. As on the current Mac main branch, replies appear on screen as text.
2. In **Settings → Gaze**, enable **Use gaze in Live**. Check access and calibrate on nine dots. Freefall remembers the preference, language and fit. A compatible existing Freefall calibration carries over. If a matching [standalone demo](#standalone-chart-demo) fit is available, you can choose to copy it. Recalibrating keeps the old fit until the new one succeeds. Deleting the Freefall fit leaves the demo alone.
3. On the home screen turn **Live** on. Camera and microphone access are requested when needed. Try “Hello”, look at a chart and ask “What’s this?” or “这是啥？”, then ask the assistant to repeat the answer. Look at another chart when asking a new visual question. Turn **Live** off and back on to start a fresh session.

For a device-free check, run `app/scripts/gaze-demo.sh --replay`. The [scripted cases](#metadata-only-adapter-and-scripted-replay) test frame selection. Human tracking accuracy and cloud response times need separate testing.

### How the conversation works

[The Mac adapter](../app/Sources/FreefallApp/GazeLive.swift) shares Live’s microphone and the masked screen stream. Camera images stay local. When Apple on-device speech is available and authorized, it can estimate the timing of “this” or “这个”. Otherwise the system estimates timing from speech onset. A moving head, a long lead-in or a late frame can cause a miss. Recalibrate if your posture changes.

[The local timeline](../src/freefall/live/gaze.py) keeps confirmed observations and their associated frames in memory for up to 30 seconds, with a storage limit. [The router](../src/freefall/live/gaze_dual.py) sends Gemini Live the microphone stream and tool results. It disables video and desktop actions in this mode. Only matched visual questions go to DeepSeek Flash with one or two marked crops. Nearby content can be included. A request already sent cannot be recalled. Both services may charge for usage.

Outside Live, Ask and the Talk shortcut retain their ordinary behavior. The old one-question preference never opts you into continuous camera use. Ending Live normally restores the same built-in display in standby. A second manual start during reconnection waits for a new frame and checks permissions again. No camera starts just because a connection has returned.

If you look at A, ask “What’s this?” and glance at B while you finish speaking, the first question should keep A. A new question can use B. The Mac prepares a candidate at speech onset. A more precise word timestamp can revise the selection. The [turn selector](../src/freefall/live/gaze_target.py) prefers a confirmed look just before the reference, even when the next look is closer in time. It checks the masked screen, timeline and turn again before dispatch and when the answer returns.

A screen refresh can lag behind a camera reading. When both the current eye estimate and the recent cluster are inside the last confirmed ring, the Mac can report a brief gap with the previous frame number and eye timestamp. This signal adds no pixels or gaze coordinates and cannot renew the original observation. Loss at the reference still blocks the request. If a reported screen change overlaps the target before the reference, Freefall needs a matching new observation. A later scroll leaves an already identified target intact.

### How Live decides when to look

The app opts in to `gaze_dialogue: 2` for the read-only session. [Dialogue](../src/freefall/live/gaze_dialogue.py) gives Gemini a single blocking tool. Gemini can answer ordinary conversation directly without waiting for a visual match. For a visual question it quotes the current utterance, selects the target source, task and granularity, and can quote a phrase such as “this”. A tool call chooses neither pixels nor coordinates. Older clients retain their [compatibility path](../src/freefall/live/gaze_legacy.py).

- **Speech.** The tool must agree with the transcript. If the final marker is late, Freefall can also verify uninterrupted microphone packets with at least 115 ms of speech, 310 ms of quiet and 180 ms of unchanged text. It leaves 160 ms after the tool call for a correction. These checks overlap. A gap cannot count as silence. An explicit refusal, interruption, stale turn or sharing change revokes the pending read. For optional local voice activity detection, install the pinned `gaze-voice` extra. Without it, an adaptive signal filter runs locally.
- **Timing.** A manual start may ask for optional speech recognition on supported Macs. The local recognizer uses the existing microphone stream on device. Word timings go only to the local brain. A unique spoken phrase can update the selection before it is frozen. Without a reliable word time, the app uses speech onset as an estimate and asks if two distinct stable areas make the time uncertain.
- **Focus.** [Local detection](../app/Sources/FreefallGaze/GazeElements.swift) returns geometry from the same masked frame. [Element matching](../src/freefall/live/gaze_elements.py) generally limits corrections to half a radius. For a compact word whose center is inside the ring, a nearby raw gaze sample can justify moving to its center. The crop underlines the selected word. Competing words can require clarification. Missing geometry never holds up the audio stream.
- **Follow-ups.** If two words are equally plausible, Live can ask which side you mean. A reply within eight seconds resolves against the original frame if the target area is unchanged. A single isolated noise packet cannot consume or extend that choice. A new question after a stable shift should use the new target. The detector checks three or more observations spanning 150 ms without adding a fixed wait to every question.
- **Recovery.** If a settled turn has a candidate and Gemini stays silent or tries to repeat an earlier answer after a focus shift, Freefall can send one text-only reminder. The reminder contains no screenshot or repeated transcript. Only a confirmed visual request can send an image, at most once per turn. Gemini receives the result on the matching call. Live shows clarifying questions as text. The pointer shows transient status updates.

### Review a Live question on this Mac

Open **Settings → Gaze → 打开调试台**. The optional **记录本机问答** switch includes ordinary chat transcripts during gaze-enabled Live. It defaults to off. The Mac remembers this preference across restarts. Each verified session uses a fresh recording token. Closing the viewer leaves this setting unchanged. The viewer does not start Live.

- For a single target, review compares the final candidate with the request by frame number, eye timestamp and exact JPEG bytes. A new word timestamp or a snapped circle can replace the preliminary preview. Equality proves consistency within the app. It cannot establish where the user intended to look or prove that the service processed the image.
- **本机候选图** shows the marked crop prepared locally, including attempts that never reached the model. Its frame number and offset describe a prediction. While recording is on, the viewer keeps at most 24 candidate previews in memory, one per turn. Stopping Live leaves them available. Turning recording off, clearing the archive or quitting Freefall removes these previews. A later word timestamp can change the target, so compare it with **DeepSeek 请求图** to see what entered the request. A returned vision result and a reply shown in Live are separate steps.
- A row can exist without an image. Inspect voice detection, transcription, matching, timing and failure codes separately. An interrupted answer can have a partial transcript. Candidate coordinates can survive a restart even after the preview is gone.
- For a visual request, inspect the exact marked JPEG passed to the vision client. This proves local submission, not network delivery. Look for a separate response and a provider-reported citation. A missing citation does not identify a source.
- Select a turn to freeze it, step through comparison crops, or click a target to measure its distance from the ring. The click is local, ephemeral and never changes calibration.
- Review data is separate from the operational buffer. Marked crops can include nearby private text. Submitted crops, conversation transcripts, derived positions, timings and returned text are stored in Freefall’s local application support folder. The app prunes entries at seven days on launch and periodically while running. **清空** clears the archive. Camera frames, microphone recordings, full screenshots, request headers and raw error bodies are not archived.

### Check the handoff without a camera

From the repository root, run `python -m pytest tests/test_gaze_handoff.py tests/test_gaze_continuity.py` in the development environment. These tests simulate model events and verify target selection, marking, interruptions and direct chat. To try the interaction yourself, place two words in separate columns. Ask about the left word, then look right and repeat the question. Compare the second request crop with the second candidate. Finally, look left, say “this” and glance right while finishing. Check whether the timestamp still refers to the left word.

When masking is temporarily uncertain or the screen stream is interrupted, the Mac can signal **Voice only**. Freefall retries recognized transient capture errors up to three times on the same built-in display while access remains valid. Gemini continues to receive microphone audio. The local brain discards cached images and cancels pending visual work. A new safe frame enables visual questions again. Speech during the gap cannot use that new frame. Older clients pause audio too and may disconnect. Stopping sharing, locking the screen, losing access or losing the connection ends the gaze session. Reopening the app starts neither Live nor the camera. [Host tests](../app/Tests/FreefallAppTests/GazeLiveTests.swift) and [offline transport tests](../tests/test_gaze_live.py) exercise timing, cancellation and model routing without real devices or paid requests.

### Where the pieces meet

| Component | Responsibility |
| --- | --- |
| [FreefallGazeCore](../app/Sources/FreefallGazeCore) | A Foundation-only target for calibration, observation timing and word alignment. No app, device, network or provider dependency. |
| [SharedGazeWindow](../app/Sources/FreefallGaze/SharedGazeWindow.swift) | Joins samples to the host’s masked frames using the Mac session clock. Live keeps eight frame references on the Mac side of the connection. |
| [ClientSession](../app/Sources/FreefallClient/ClientSession.swift) | Owns sharing, masking and the Stop path. A dedicated Guide connection advertises `gaze.read_only` and keeps the host’s double-Esc listener. |
| [TurnTarget](../src/freefall/live/gaze_target.py) | Binds the turn, screen generation, reference time and original observations. Reuses the [marked crop cache](../src/freefall/live/gaze_crops.py) through the router. |
| [Live question routing](../src/freefall/live/gaze_dual.py) | Checks user intent, handles interruptions and returns a current answer to the matching tool call. The local control channel only accepts Stop on this connection. |

Live pairs an observation with a screen frame at most 220 ms older. The brain matches the observation to the estimated spoken reference. A question about the previous item looks before speech onset. A comparison can include a second confirmed area within 2.5 seconds on either side of the reference. The 30-second limit is an upper bound. Frame count and memory limits can evict evidence earlier.

When the microphone tap supplies a host timestamp, the app uses it with each packet’s sample offset. Otherwise it estimates the start from packet length and callback time. Lock, sleep and Stop invalidate pending evidence. A routine Listening status leaves the connection open. A detected refusal can prevent a pending upload. Already dispatched requests cannot be withdrawn.

## Standalone chart demo

Use macOS 14+, Swift 6 and the built-in display. From the repository root, run the standalone demo.

```sh
app/scripts/gaze-demo.sh
```

1. Try **Offline example** without any device permissions. For a spoken trial, choose **Calibrate** and follow the nine blue dots. Each dot turns green when captured. **Retry this dot later** moves just that dot to the end.
2. Choose **Ask without recording**. Allow camera, mic and on-device speech recognition. When you see **Speak now**, look at one chart and ask “What’s this?” Pause or click **Done speaking**. The charts stay still throughout the question. Mic input stops after eight seconds at most. US English is the default. For a Mandarin UI and speech recognition, run `app/scripts/gaze-demo.sh --mandarin` and ask “这个是什么？” There is no cloud speech fallback.
3. For a text answer, switch on **DeepSeek Flash answers** before you ask. This reads Freefall’s existing DeepSeek credential from the login Keychain and sends the transcript and one marked chart crop to [DeepSeek Flash](https://api-docs.deepseek.com/zh-cn/guides/vision/). Charges may apply. The answer panel shows the crop. Missing gaze, an off-chart center or a conflicting named side blocks the request. The model never receives the rest of the window, the gaze label, camera images, audio or the recording.
4. To keep a take, choose **Record locally** or **Record with AI**. The MOV captures the demo window and your voice. Avoid private speech. Four seconds after the result, the file is saved to **Movies/Freefall Gaze**. **Show video in Finder** reveals it. Escape during recording discards an unfinished take. An unsuccessful speech match opens a retry screen. Finished videos remain on your Mac until you remove them.
5. The selected frame appears by itself. **Show gaze** hides or restores the ring and tag together. **Compare timing** optionally shows the frame at the end of the question and the time offsets. A negative offset means the sample preceded the speech event. A missing end frame never blocks the selected frame.
6. Use **Fine-tune** for a five-point adjustment, **Undo** to reverse it and **Delete** to remove calibration. The default tracker saves only fitted coefficients, display dimensions and adjustments. The demo saves no camera images or eye measurements. This demo runs independently of the Freefall session.

## How the standalone trial works

- [GazeCamera](../app/Sources/FreefallGaze/GazeCamera.swift) timestamps the image before Vision processes it. [StableDot](../app/Sources/FreefallGaze/StableDot.swift) skips 550 ms after each cue, checks a moving window for eye and pose drift and takes a median. A nine-point linear fit maps those features to the display.
- [QuestionSpeech](../app/Sources/FreefallGaze/QuestionSpeech.swift) places speech on the same clock using the first mic buffer. [WordReview](../app/Sources/FreefallGazeCore/WordReview.swift) and [EnglishReference](../app/Sources/FreefallGazeCore/EnglishReference.swift) locate a single reference. With missing word timing, a short English question can use an estimate from its voiced interval. A Mandarin phrase starting with a supported reference can use speech onset. The review labels those estimates. Multiple targets and general conversation are outside the spoken demo.
- The app samples its own unmarked view at about 10 Hz. For each speech time it chooses the latest image at or before that time, at most 200 ms earlier. Gaze uses nearby measurements captured before the speech time, allowing up to 420 ms of processing delay. Each question has its own buffer. The marker is a separate layer.
- Posture, head motion, lighting and neighboring objects can shift the estimate. Word timestamps and window sampling are approximate. The demo does not measure display scanout or prove that a model understood a target.

## Metadata-only adapter and scripted replay

The detachable [GazeTimeline](../app/Sources/FreefallGaze/GazeTimeline.swift) adapter stores frame metadata only. A host can supply its own tracker. The standalone spoken trial above keeps its own short-lived window images for inspection.

```sh
app/scripts/gaze-demo.sh --replay
```

The terminal replay uses predefined events, no camera or microphone. Expect #11 for “this”, #11 then #12 for a pair, #11 for “previous” and no hint after signal loss. The two-target example is scripted.

### Minimal host example

Use a single queue and one opt-in full-display session. Keep the original events for detaching. Feed normalized top-left coordinates from the calibrated display. Use client session seconds throughout. In particular, never substitute transcript arrival time for the word time.

```swift
let original = session.events
let timeline = GazeTimeline(display: selectedDisplay)
session.events = timeline.observing(original)

// On a sample from a calibrated source, or nil on tracking loss
timeline.observe(point, captured: exposureTime, received: session.clock.now())

// When an estimate of the word time is available
let hints = timeline.resolve(.this, at: wordTime, now: session.clock.now())

// On detach, stop the source and discard all session state
camera.stop()
timeline.reset()
session.events = original
```

The adapter forwards the original callback unchanged. It ignores JPEG bytes and resets on a crop, app-window metadata, a missing capture time or display changes. The host must also reset on a hold, sharing change, interruption or session end and discard callbacks from the old source. Do not use this experiment for Private mode. Frame and fixation lookups are bounded to three seconds and 128 entries each. A delayed or sparse frame stream can yield no match. No hint authorizes an action or changes a safety decision.

## Optional local encoder and upstream terms

The research prototype tried [NVIDIA FAZE](https://github.com/NVlabs/few_shot_gaze) with the [demo](https://github.com/NVlabs/few_shot_gaze/blob/master/demo/README.md) DT-ED encoder and the 09 MAML head. It kept the weights fixed, used approximate 2D eye alignment and fitted a separate personal readout. This differs from the paper’s calibrated camera setup and adaptation procedure.

This contribution contains no NVIDIA source, weights or converted models. There is no automatic download. NVIDIA’s [license, sections 3.1–3.3](https://github.com/NVlabs/few_shot_gaze/blob/master/LICENSE) limits covered work and derivatives for ordinary users to noncommercial research or evaluation. Redistribution requires the original terms, full license and notices. Additional terms must preserve the use restriction and identify the relevant derivatives. Check the terms for any separately acquired weights as well. Freefall’s MIT license does not grant rights to third-party models.

If you already have an authorized, trusted local Core ML conversion, run `app/scripts/gaze-demo.sh --model /absolute/path/to/encoder.mlmodelc`. It must accept a float32 RGB tensor named `eyes`, shape 1 × 3 × 64 × 256, normalized to [−1, 1], and return nine values named `direction` (three direction components and six latent features). The adapter uses the first two components and the six features. It never mixes native and model features during a trial.

## Reproduce and extend

Run `app/scripts/test.sh --filter GazeLiveTests` and `python -m pytest -q tests/test_gaze_turn.py` from a checkout with its test dependencies installed. The single-reference tests use synthetic pixels and local transports. They check which frame enters a request after the original leaves the eight-frame cache, including with review disabled. They do not measure human tracking accuracy or cloud latency.

```sh
app/scripts/test.sh --filter 'FreefallGazeTests|GazeCalibrationTests|GazeIntegrationTests|LiveWindowTests|GazeLiveTests|GazeReviewTests|CaptureRestartTests|SecureFieldMaskTests'
.venv/bin/python -m pytest tests/test_gaze_live.py tests/test_protocol_spec.py
app/scripts/gaze-demo.sh --check-review
app/scripts/gaze-demo.sh --check-movie
```

The tests cover calibration, a synthetic image buffer, attachment and release, delayed input, different sampling rates, movement, ambiguous references and scope resets. No camera access is required. The [replay inputs](../app/Sources/GazeDemo/Replay.swift) are short enough to edit.

Useful follow-ups include measuring drift under natural head movement, evaluating timestamp error against human labels and investigating nearby element ambiguity.

## Related work

[Issue #379](https://github.com/walidboulanouar/freefall/issues/379) asks how voice and gaze could work together for hands-free control. [PR #380](https://github.com/walidboulanouar/freefall/pull/380) explores opt-in gaze hints on the shared display with Beam, Fovea and local UDP input. Both approaches use gaze to help identify an on-screen target.

This independent experiment asks which moment to use when attention changes during a question. It pairs a spoken reference with a masked frame and lets you inspect what went to the vision model. A future integration could accept timestamped observations from another tracker at the same boundary.

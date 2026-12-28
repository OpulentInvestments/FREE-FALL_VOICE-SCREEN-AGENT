import AVFoundation
import AppKit
import FreefallCore
import Speech
import SwiftUI

struct GazeSettingsView: View {
    @ObservedObject var state: AppState
    @ObservedObject var calibration: GazeCalibrationController
    @ViewState private var confirmingDelete = false

    private var paused: Bool { state.live || state.wantsLive || state.gazeStarting }

    var body: some View {
        Form {
            Section {
                Toggle("Use gaze in Live", isOn: $state.gazeLiveEnabled)
                    .disabled(paused || state.listening || calibration.active)
                Text("Look at an item and ask “What’s this?” Live uses the camera locally. Gemini hears your voice. DeepSeek Flash receives visual questions and marked crops of the shared built-in display. Charges may apply.")
                    .font(T.callout).foregroundStyle(P.ink2).fixedSize(horizontal: false, vertical: true)
                LabeledContent("Speech language") {
                    Picker("Speech language", selection: $calibration.chinese) {
                        Text("English").tag(false)
                        Text("中文").tag(true)
                    }.labelsHidden().pickerStyle(.segmented).frame(width: 150).disabled(calibration.active || paused)
                }
            }
            Section(header: FormHeader("Nine-point calibration")) {
                HStack {
                    Text(calibration.calibrationStatus)
                    Spacer()
                    if calibration.active {
                        Button("Cancel") { calibration.cancel() }
                    } else {
                        CalibrationButtons(calibration: calibration).disabled(!state.gazeLiveEnabled || paused)
                        if calibration.profile != nil && !paused {
                            Button("Delete…", role: .destructive) { confirmingDelete = true }.controlSize(.small)
                        }
                    }
                }
                if !state.gazeLiveEnabled {
                    Text("Turn on gaze to calibrate. Your saved calibration stays on this Mac.")
                        .font(T.callout).foregroundStyle(P.ink2)
                } else if !calibration.message.isEmpty {
                    Text(calibration.message).font(T.callout).foregroundStyle(P.ink2)
                } else {
                    Text("Only fitted calibration values stay on this Mac. No camera images are saved.")
                        .font(T.callout).foregroundStyle(P.ink2)
                }
            }
            Section(header: FormHeader("调试台")) {
                GazeReviewSettings(review: state.gazeReview)
            }
            Section(header: FormHeader("Access on this Mac")) {
                TimelineView(.periodic(from: .now, by: 2)) { _ in
                    VStack(spacing: 5) {
                        let grants = state.currentPermissions()
                        let screen = grants.screenRecordingWorks
                        access("Screen Recording", screen ? (grants.screenFramesSeen ? "Receiving frames" : "Allowed") : "Required",
                               pane: screen ? nil : "Privacy_ScreenCapture")
                        Divider()
                        access("Accessibility", grants.accessibility ? "Allowed" : "Needed to mask passwords",
                               pane: grants.accessibility ? nil : "Privacy_Accessibility")
                        Divider()
                        device("Camera", .video, pane: "Privacy_Camera")
                        Divider()
                        device("Microphone", .audio, pane: "Privacy_Microphone")
                        Divider()
                        let speech = SFSpeechRecognizer.authorizationStatus()
                        access("Speech Recognition", speech == .authorized ? "On-device timing if available" : "Optional · Uses speech onset",
                               pane: speech == .denied || speech == .restricted ? "Privacy_SpeechRecognition" : nil)
                    }
                }
            }
        }
        .alert("Delete Freefall’s calibration?", isPresented: $confirmingDelete) {
            Button("Cancel", role: .cancel) {}
            Button("Delete", role: .destructive) { calibration.delete() }
        } message: {
            Text("The standalone demo keeps its own calibration.")
        }
    }

    private func device(_ name: String, _ media: AVMediaType, pane: String) -> some View {
        let status = AVCaptureDevice.authorizationStatus(for: media)
        return access(name, status == .authorized ? "Allowed" : status == .notDetermined ? "Ask on first use" : "Blocked",
                      pane: status == .denied || status == .restricted ? pane : nil)
    }

    private func access(_ name: String, _ status: String, pane: String?) -> some View {
        HStack {
            Text(name)
            Spacer()
            Text(status).font(T.callout).foregroundStyle(pane == nil ? P.ink2 : P.hold)
            if let pane {
                Button("Open") { PermissionsModel.open(pane) }.buttonStyle(LinkButton())
                    .accessibilityLabel("Open " + name)
            }
        }
    }
}

import SwiftUI

/// The conversation, kept on screen: what the user said and what Freefall
/// answered, newest at the bottom, while the session lasts. Settings > Buddy
/// ("Keep what was said and answered on screen") turns it off.
///
/// The column is width-capped (the overlay caps it at 360 pt) so a long
/// transcript cannot stretch it across the screen; rows fold to two lines
/// and a tap on a row opens it back up. The close button sits pinned to the
/// column's top-right and stays on screen at any length.
struct ConversationLogView: View {
    @ObservedObject var model: BuddyModel

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Spacer()
                Button {
                    model.onCloseLog?()
                } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 9, weight: .semibold))
                        .foregroundStyle(Theme.Palette.ink3)
                        .frame(width: 16, height: 16)
                        .floatingSurface(Circle(), material: .regularMaterial)
                }
                .buttonStyle(.plain)
                .background(GeometryReader { g in
                    Color.clear.preference(key: LogCloseFrameKey.self, value: g.frame(in: .named("overlay")))
                })
            }
            ForEach(model.log.suffix(7)) { entry in
                HStack(alignment: .top, spacing: 6) {
                    Circle()
                        .fill(entry.style == .transcript ? Theme.Palette.canopy : Theme.Palette.ink3)
                        .frame(width: 6, height: 6)
                        .padding(.top, 6)
                    Text(entry.text)
                        .font(Theme.Typography.bubble)
                        .foregroundStyle(entry.style == .transcript ? Theme.Palette.ink2 : Theme.Palette.ink)
                        .lineLimit(model.expandedLog.contains(entry.id) ? nil : 2)
                        .truncationMode(.tail)
                        .multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.vertical, 5)
                .padding(.horizontal, 10)
                .floatingSurface(RoundedRectangle(cornerRadius: 12, style: .continuous), material: .regularMaterial)
                .background(GeometryReader { g in
                    Color.clear.preference(key: LogRowFrameKey.self, value: [entry.id: g.frame(in: .named("overlay"))])
                })
                .accessibilityHidden(true)
            }
        }
        .background(GeometryReader { g in
            Color.clear.preference(key: LogFrameKey.self, value: g.frame(in: .named("overlay")))
        })
        .onPreferenceChange(LogRowFrameKey.self) { model.logRowRects = $0 }
    }
}

/// Global (overlay-space) frames of the log rows, for click routing.
struct LogRowFrameKey: PreferenceKey {
    static var defaultValue: [UUID: CGRect] = [:]
    static func reduce(value: inout [UUID: CGRect], nextValue: () -> [UUID: CGRect]) {
        for (k, v) in nextValue() { value[k] = v }
    }
}

import SwiftUI

/// The conversation, kept on screen: what the user said and what Freefall
/// answered, newest at the bottom, while the session lasts. Settings > Buddy
/// ("Keep what was said and answered on screen") turns it off.
///
/// The column is width-capped (the overlay caps it at 360 pt) so a long
/// transcript cannot stretch it across the screen; rows fold to two lines
/// and the header's chevron button opens them all back up. The column itself
/// is click-through except for its two header buttons, so the dock and the
/// windows behind it keep taking clicks. The close button sits pinned to the
/// column's top-right and stays on screen at any length.
struct ConversationLogView: View {
    @ObservedObject var model: BuddyModel

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Spacer()
                Button {
                    model.toggleExpandAll()
                } label: {
                    Image(systemName: model.expandedLog.isEmpty ? "chevron.down.square" : "chevron.up.square")
                        .font(.system(size: 9, weight: .semibold))
                        .foregroundStyle(Theme.Palette.ink3)
                        .frame(width: 16, height: 16)
                        .floatingSurface(Circle(), material: .regularMaterial)
                }
                .buttonStyle(.plain)
                .background(GeometryReader { g in
                    Color.clear.preference(key: LogExpandFrameKey.self, value: g.frame(in: .named("overlay")))
                })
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
                .accessibilityHidden(true)
            }
        }
        .background(GeometryReader { g in
            Color.clear.preference(key: LogFrameKey.self, value: g.frame(in: .named("overlay")))
        })
    }
}

/// Global (overlay-space) frame of the log header's expand/collapse button.
struct LogExpandFrameKey: PreferenceKey {
    static var defaultValue: CGRect = .null
    static func reduce(value: inout CGRect, nextValue: () -> CGRect) { value = nextValue() }
}

import SwiftUI
import StrataKit

/// Bottom bar of the sidebar (glass): General fixed on the left, one dot per project in the
/// middle (the current one as its icon), and ＋ for a new project on the right.
struct SpaceSelector: View {
    static let height: CGFloat = 44

    @Bindable var spaces: SpacesModel
    var onNewProject: () -> Void
    var onChangeIcon: (ProjectRecord) -> Void
    var onCustomize: () -> Void
    var onArchive: (ProjectRecord) -> Void

    var body: some View {
        HStack(spacing: 6) {
            let home = spaces.current == .general
            Button { spaces.select(.general) } label: {
                Image(systemName: home ? "house.fill" : "house")
                    .frame(width: 28, height: 28)
                    .contentShape(Rectangle())
                    .hoverHighlight(cornerRadius: 6)
            }
            .buttonStyle(.plain)
            .foregroundStyle(home ? .primary : .secondary)
            .help(spaces.name(of: .general))
            .accessibilityLabel(spaces.name(of: .general))
            .accessibilityAddTraits(home ? .isSelected : [])

            SpaceDots(spaces: spaces, onChangeIcon: onChangeIcon, onCustomize: onCustomize, onArchive: onArchive)

            Button(action: onNewProject) {
                Image(systemName: "plus")
                    .frame(width: 28, height: 28)
                    .contentShape(Rectangle())
                    .hoverHighlight(cornerRadius: 6)
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
            .help(L("New project…"))
            .accessibilityLabel(L("New project…"))
        }
        .padding(.horizontal, 8)
        .frame(height: Self.height - 8)
        .glassEffect(.regular, in: Capsule())
        .padding(.horizontal, 8)
        .padding(.bottom, 8)
    }
}

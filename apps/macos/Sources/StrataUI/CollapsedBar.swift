import SwiftUI
import StrataKit

/// Narrow bar shown while the sidebar is collapsed.
struct CollapsedBar: View {
    static let width: CGFloat = 52

    @Bindable var model: AppModel
    @Bindable var spaces: SpacesModel
    var onExpand: () -> Void

    var body: some View {
        VStack(spacing: 14) {
            // Below the title bar's row, where the traffic lights and the sidebar button sit.
            Color.clear.frame(height: SidebarMetrics.titleBarHeight)

            let space = spaces.current
            let selected = model.currentView(for: space)
            ForEach(SpaceView.views(for: space)) { view in
                Button { model.setView(view, for: space) } label: {
                    Image(systemName: view.symbol)
                        .foregroundStyle(view == selected ? Color.primary : Color.secondary)
                        .frame(width: 28, height: 28)
                        .contentShape(Rectangle())
                        .hoverHighlight(cornerRadius: 7, isActive: view == selected)
                }
                .buttonStyle(.plain)
                .help(view.title)
                .accessibilityLabel(view.title)
                .accessibilityAddTraits(view == selected ? .isSelected : [])
            }

            Spacer(minLength: 0)

            // Only the current space's icon; swiping or ⌃⌘←/→ changes it.
            Image(systemName: spaces.project(for: spaces.current).map { SpaceSymbol.name($0.symbol) } ?? "house")
                .help(spaces.name(of: spaces.current))
                .accessibilityLabel(spaces.name(of: spaces.current))
                .padding(.bottom, 14)
        }
        .foregroundStyle(.secondary)
        .frame(width: Self.width - 8)
        .frame(maxHeight: .infinity)
        .glassEffect(.regular, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .padding(.vertical, 8)
        .padding(.leading, 8)
        .background(SwipeCatcher(makePager: { SidebarRail<EmptyView>.pager(for: spaces) }, onStep: { spaces.handle($0) }))
    }
}

import SwiftUI
import StrataKit

/// Narrow bar shown while the sidebar is collapsed: the current space's views as icons, on the
/// gradient. The floating sidebar (pointer at the edge) is the one that looks like a panel.
struct CollapsedBar: View {
    static let width: CGFloat = 52

    @Bindable var model: AppModel
    @Bindable var spaces: SpacesModel
    var onExpand: () -> Void
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        VStack(spacing: 14) {
            // Below the title bar's row, where the traffic lights and the sidebar button sit.
            Color.clear.frame(height: SidebarMetrics.titleBarHeight)

            let space = spaces.current
            let selected = model.currentView(for: space)
            VStack(spacing: 14) {
            ForEach(SpaceView.views(for: space)) { view in
                Button {
                    model.setView(view, for: space)
                    if space == .general { spaces.closeHomeSummary() }
                } label: {
                    Image(systemName: view.symbol)
                        .foregroundStyle(view == selected ? Color.primary : Color.secondary)
                        .frame(width: 28, height: 28)
                        // The current view: the same fill as the sidebar's selected row.
                        .background(view == selected ? Color.white.opacity(scheme == .light ? 0.55 : 0.20) : .clear,
                                    in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                        .contentShape(Rectangle())
                        .hoverHighlight(cornerRadius: 7, isActive: view == selected)
                }
                .buttonStyle(.plain)
                .help(view.title)
                .accessibilityLabel(view.title)
                .accessibilityAddTraits(view == selected ? .isSelected : [])
            }
            }
            .id(space)
            .transition(.opacity)

            Spacer(minLength: 0)

            // Only the current space's icon; swiping or ⌃⌘←/→ changes it.
            Image(systemName: spaces.project(for: spaces.current).map { SpaceSymbol.name($0.symbol) } ?? "house")
                .help(spaces.name(of: spaces.current))
                .accessibilityLabel(spaces.name(of: spaces.current))
                .padding(.bottom, 14)
        }
        .foregroundStyle(.secondary)
        // Straight on the window's gradient, like a narrow strip of the sidebar: no card.
        .animation(Motion.spaceSwitch, value: spaces.current)
        .frame(width: Self.width)
        .frame(maxHeight: .infinity)
        .ignoresSafeArea(.container, edges: .top)
        .background(SwipeCatcher(makePager: { SidebarRail<EmptyView>.pager(for: spaces) }, onStep: { spaces.handle($0) }))
    }
}

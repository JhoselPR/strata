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
            Button(action: onExpand) {
                Image(systemName: "sidebar.left")
            }
            .buttonStyle(.plain)
            .help("Mostrar barra lateral")
            .padding(.top, SidebarMetrics.topInset)

            let space = spaces.current
            let selected = model.currentView(for: space)
            ForEach(SpaceView.views(for: space)) { view in
                Button { model.setView(view, for: space) } label: {
                    Image(systemName: view.symbol)
                        .foregroundStyle(view == selected ? Color.primary : Color.secondary)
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
        .frame(width: Self.width)
        .frame(maxHeight: .infinity)
        .background(SwipeCatcher { spaces.handle($0) })
    }
}

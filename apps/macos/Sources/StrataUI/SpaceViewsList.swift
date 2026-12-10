import SwiftUI
import StrataKit

/// The current space's views at the top of the sidebar. ⌘1–4 drive the first four.
struct SpaceViewsList: View {
    @Bindable var model: AppModel
    @Bindable var spaces: SpacesModel
    /// The space whose views to list (a neighbour during a swipe); the current one by default.
    var space: Space? = nil
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let space = self.space ?? spaces.current
        let selected = model.currentView(for: space)
        let shortcuts = SpaceView.shortcutViews(for: space)
        VStack(alignment: .leading, spacing: 2) {
            ForEach(SpaceView.views(for: space)) { view in
                let isSelected = view == selected
                Button { model.setView(view, for: space) } label: {
                    HStack {
                        Label(view.title, systemImage: view.symbol)
                        Spacer()
                        if let i = shortcuts.firstIndex(of: view) {
                            Text("⌘\(i + 1)").font(.caption).foregroundStyle(.tertiary)
                        }
                    }
                    .padding(.horizontal, 8)
                    .padding(.vertical, 5)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(isSelected ? Color.white.opacity(scheme == .light ? 0.55 : 0.20) : .clear,
                                in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(view.title)
                .accessibilityAddTraits(isSelected ? .isSelected : [])
            }
        }
    }
}

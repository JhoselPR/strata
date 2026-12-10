import SwiftUI
import StrataKit

/// Arc-style window: sidebar (pinned, collapsed or peeking) beside a rounded work card.
struct MainWindow: View {
    @Bindable var model: AppModel
    @Bindable var sidebar: SidebarModel
    @Bindable var spaces: SpacesModel
    let collections: CollectionsModel
    @Bindable var theme: ThemeEditor

    @State private var sheet: GeneralSheet?

    private let inset: CGFloat = 8
    private let edgeZone: CGFloat = 8

    var body: some View {
        ZStack(alignment: .leading) {
            ThemeBackground(theme: theme.draft)

            HStack(spacing: 0) {
                switch sidebar.mode {
                case .pinned:
                    sidebarView
                case .collapsed:
                    CollapsedBar(model: model, spaces: spaces, onExpand: { sidebar.toggle() })
                        .onHover { inside in if inside { sidebar.hoverEntered() } }
                }
                WorkArea(background: theme.draft.background, imagePath: theme.backgroundImagePath) {
                    if let project = spaces.project(for: spaces.current) {
                        ProjectSpace(model: model, project: project)
                    } else {
                        GeneralWorkArea(model: collections, view: model.currentView(for: .general), sheet: $sheet)
                    }
                }
                .padding(.trailing, inset)
                .padding(.vertical, inset)
                .padding(.leading, sidebar.mode == .pinned ? 0 : inset / 2)
            }

            if sidebar.mode == .collapsed {
                Color.clear
                    .frame(width: edgeZone)
                    .frame(maxHeight: .infinity)
                    .contentShape(Rectangle())
                    .onHover { inside in if inside { sidebar.hoverEntered() } }
            }

            if sidebar.isPeeking {
                sidebarView
                    .background(ThemeBackground(theme: theme.draft))
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .shadow(color: .black.opacity(0.25), radius: 14, x: 2, y: 0)
                    .onHover { inside in if !inside { sidebar.hoverExited() } }
                    .transition(.move(edge: .leading))
            }
        }
        .animation(.easeOut(duration: 0.15), value: sidebar.isPeeking)
        .frame(minWidth: 640, minHeight: 400)
        .preferredColorScheme(colorScheme)
        .onAppear { theme.show(spaces.current) }
        .onChange(of: spaces.current) { _, space in theme.show(space) }
        .sheet(item: $sheet) { GeneralSheetView(sheet: $0, model: collections) }
    }

    /// nil follows the system (Auto).
    private var colorScheme: ColorScheme? {
        switch theme.draft.mode {
        case .auto: nil
        case .light: .light
        case .dark: .dark
        }
    }

    private var sidebarView: some View {
        Sidebar(spaces: spaces, theme: theme, onPickerChange: { sidebar.holdPeek($0) }) {
            SpaceViewsList(model: model, spaces: spaces)
        } content: {
            if spaces.current == .general {
                CollectionTree(model: collections, spaces: spaces, sheet: $sheet)
            }
        }
    }
}

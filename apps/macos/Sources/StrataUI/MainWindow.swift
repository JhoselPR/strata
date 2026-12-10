import SwiftUI
import StrataKit

/// Arc-style window: sidebar (pinned, collapsed or peeking) beside a rounded work card.
struct MainWindow: View {
    @Bindable var model: AppModel
    @Bindable var sidebar: SidebarModel
    @Bindable var spaces: SpacesModel
    let collections: CollectionsModel

    @State private var sheet: GeneralSheet?

    /// Fixed for now; replaced by the space's colour later.
    private let background = Color(red: 0.90, green: 0.91, blue: 0.94)
    private let inset: CGFloat = 8
    private let edgeZone: CGFloat = 8

    var body: some View {
        ZStack(alignment: .leading) {
            background.ignoresSafeArea()

            HStack(spacing: 0) {
                switch sidebar.mode {
                case .pinned:
                    sidebarView
                case .collapsed:
                    CollapsedBar(model: model, spaces: spaces, onExpand: { sidebar.toggle() })
                        .onHover { inside in if inside { sidebar.hoverEntered() } }
                }
                WorkArea {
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
                    .background(background)
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .shadow(color: .black.opacity(0.25), radius: 14, x: 2, y: 0)
                    .onHover { inside in if !inside { sidebar.hoverExited() } }
                    .transition(.move(edge: .leading))
            }
        }
        .animation(.easeOut(duration: 0.15), value: sidebar.isPeeking)
        .frame(minWidth: 640, minHeight: 400)
        .sheet(item: $sheet) { GeneralSheetView(sheet: $0, model: collections) }
    }

    private var sidebarView: some View {
        Sidebar(spaces: spaces) {
            SpaceViewsList(model: model, spaces: spaces)
        } content: {
            if spaces.current == .general {
                CollectionTree(model: collections, spaces: spaces, sheet: $sheet)
            }
        }
    }
}

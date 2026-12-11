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
    @State private var searchTaps = 0
    /// Where the window backdrop is drawn, in global coordinates: the task panel shows its slice of it.
    @State private var backdropFrame: CGRect = .zero
    /// Owned by the app so the session can restore the open task before the first frame.
    let panel: TaskPanelModel
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var reduce

    private let inset: CGFloat = 8
    private let edgeZone: CGFloat = 8

    var body: some View {
        ZStack(alignment: .leading) {
            ThemeBackground(theme: theme.draft)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { backdropFrame = $0 }
                // Between spaces only: editing the theme has no extra animation.
                .animation(Motion.spaceSwitch, value: theme.space)
            // During a space swipe the neighbour's gradient fades in as it slides over.
            if let neighbor = swipeNeighbor {
                ThemeBackground(theme: theme.preview(of: neighbor))
                    .opacity(Double(abs(spaces.pageProgress)))
            }

            HStack(spacing: 0) {
                switch sidebar.mode {
                case .pinned:
                    sidebarView
                        .transition(Motion.slide(from: .leading, reduce: reduce))
                case .collapsed:
                    CollapsedBar(model: model, spaces: spaces, onExpand: { sidebar.toggle() })
                        .environment(\.colorScheme, sidebarScheme)
                        .onHover { inside in if inside { sidebar.hoverEntered() } }
                        .transition(.opacity)
                }
                WorkArea(background: theme.draft.background, imagePath: theme.backgroundImagePath) {
                    Group {
                        if let project = spaces.project(for: spaces.current) {
                            ProjectSpace(model: model, project: project, translucent: isImageBackground)
                        } else {
                            GeneralWorkArea(model: collections, view: model.currentView(for: .general),
                                            summary: homeSummary, app: model, translucent: isImageBackground,
                                            onOpenSummary: { if let id = spaces.homeProject { spaces.select(.project(id: id)) } },
                                            sheet: $sheet)
                        }
                    }
                    // Crossfade between spaces.
                    .id(spaces.current)
                    .transition(.opacity)
                    // The open task slides over the right of the card (or fills it in full screen).
                    .overlay {
                        TaskPanelOverlay(panel: panel, app: model, theme: theme.draft, dark: scheme == .dark,
                                         backdropFrame: backdropFrame)
                    }
                }
                .animation(Motion.spaceSwitch, value: spaces.current)
                .padding(.trailing, inset)
                .padding(.vertical, inset)
                .padding(.leading, sidebar.mode == .pinned ? 0 : inset / 2)
                // Hidden sidebar: the title-bar controls sit over the card's header row.
                .environment(\.titleBarLeading, sidebar.mode == .pinned ? 0 : 40)
            }

            if sidebar.mode == .collapsed {
                Color.clear
                    .frame(width: edgeZone)
                    .frame(maxHeight: .infinity)
                    .contentShape(Rectangle())
                    .onHover { inside in if inside { sidebar.hoverEntered() } }
            }

            if sidebar.isPeeking {
                // Its own copy of the gradient under the glass, so the text stays on the gradient.
                sidebarView
                    .background(ThemeBackground(theme: theme.draft).opacity(0.88))
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .glassEffect(.regular, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .shadow(color: .black.opacity(0.2), radius: 14, x: 2, y: 0)
                    .padding(.vertical, 8)
                    .padding(.leading, 8)
                    .onHover { inside in if !inside { sidebar.hoverExited() } }
                    .transition(Motion.slide(from: .leading, reduce: reduce))
            }
        }
        // The sidebar button: one, fixed next to the traffic lights, above every sidebar mode.
        .overlay(alignment: .topLeading) {
            SidebarToggleButton(action: { sidebar.toggle() })
                .environment(\.colorScheme, toggleScheme)
                .position(SidebarMetrics.togglePosition)
                .ignoresSafeArea(.container, edges: .top)
        }
        .animation(Motion.peek, value: sidebar.isPeeking)
        .animation(Motion.move(Motion.sidebarToggle, reduce: reduce), value: sidebar.mode)
        .toast(L("Coming soon"), trigger: searchTaps)
        .background {
            // ⌘K: search arrives with plan 4.
            Button("") { searchTaps += 1 }.keyboardShortcut("k").hidden()
        }
        .frame(minWidth: 640, minHeight: 400)
        .preferredColorScheme(colorScheme)
        .environment(panel)
        .onChange(of: spaces.current) { panel.close() }
        .onAppear {
            theme.show(spaces.current)
            // The theme follows the space in the same update (a swipe's landing never shows
            // the old gradient for a frame).
            spaces.onShow = { [theme] in theme.show($0) }
        }
        .sheet(item: $sheet) { GeneralSheetView(sheet: $0, model: collections) }
    }

    /// The project Home shows as a summary, if any.
    private var isImageBackground: Bool {
        if case .image = theme.draft.background { true } else { false }
    }

    private var homeSummary: ProjectRecord? {
        spaces.homeProject.flatMap { id in model.projects.first { $0.id == id } }
    }

    /// The space a swipe in progress is pulling in, if any.
    private var swipeNeighbor: Space? {
        let p = spaces.pageProgress
        return p < 0 ? spaces.neighbor(.next) : p > 0 ? spaces.neighbor(.previous) : nil
    }

    /// nil follows the system (Auto).
    private var colorScheme: ColorScheme? {
        switch theme.draft.mode {
        case .auto: nil
        case .light: .light
        case .dark: .dark
        }
    }

    /// The sidebar block takes the scheme its text needs on the gradient (spec §5.10).
    private var sidebarScheme: ColorScheme {
        theme.rendered(dark: scheme == .dark).darkText ? .light : .dark
    }

    /// Hidden sidebar without a peek: the button sits on the card, so it reads on the card.
    private var toggleScheme: ColorScheme {
        Legibility.toggleDarkText(sidebarDarkText: sidebarScheme == .light,
                                  overCard: sidebar.mode == .collapsed && !sidebar.isPeeking,
                                  cardBackground: theme.draft.background, dark: scheme == .dark) ? .light : .dark
    }

    private var sidebarView: some View {
        Sidebar(spaces: spaces, theme: theme, dark: scheme == .dark,
                onToggle: { sidebar.toggle() }, onSearch: { searchTaps += 1 },
                onNewProject: { sheet = .newProject(collectionId: nil) },
                onChangeIcon: { sheet = .projectSymbol($0) },
                onArchive: { collections.archiveProject(id: $0.id) },
                onPickerChange: { sidebar.holdPeek($0) }) { space in
            VStack(alignment: .leading, spacing: 0) {
                SpaceViewsList(model: model, spaces: spaces, space: space)
                    .padding(.horizontal, 6)
                // The space's own content. The clear layer keeps the zone filling the height.
                ZStack(alignment: .top) {
                    Color.clear
                    if space == .general {
                        CollectionTree(model: collections, spaces: spaces, sheet: $sheet)
                    }
                }
            }
        }
        .environment(\.colorScheme, sidebarScheme)
    }
}

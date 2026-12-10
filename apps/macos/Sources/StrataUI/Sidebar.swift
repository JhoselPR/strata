import SwiftUI
import StrataKit

/// Sidebar measures, shared with the collapsed bar.
enum SidebarMetrics {
    static let width: CGFloat = 260
    /// Room for the traffic lights, which sit over the top of the sidebar.
    static let topInset: CGFloat = 28
    /// Height of the traffic lights' row when content runs up into the title bar.
    static let titleBarHeight: CGFloat = 32
}

/// Full sidebar: header, the space's page (title, views, own content) on a rail, and the
/// space selector.
struct Sidebar<Page: View>: View {
    @Bindable var spaces: SpacesModel
    @Bindable var theme: ThemeEditor
    /// The mode on screen (the picker draws the field for it, whatever the sidebar's scheme).
    var dark: Bool
    var onToggle: () -> Void
    var onSearch: () -> Void
    var onNewProject: () -> Void = {}
    var onChangeIcon: (ProjectRecord) -> Void = { _ in }
    var onArchive: (ProjectRecord) -> Void = { _ in }
    /// Told when the theme popover opens or closes (the peeked sidebar must stay open meanwhile).
    var onPickerChange: (Bool) -> Void = { _ in }
    @State private var pickerOpen = false
    @Environment(\.accessibilityReduceMotion) private var reduce
    /// A space's views and own content (collection tree in General), below its title.
    @ViewBuilder var page: (Space) -> Page

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                GlassEffectContainer(spacing: 8) {
                    VStack(spacing: 10) {
                        // Right of the traffic lights.
                        HStack {
                            Spacer()
                            SidebarToggleButton(action: onToggle)
                        }
                        .frame(height: SidebarMetrics.titleBarHeight)
                        SearchField(onActivate: onSearch)
                    }
                }
                .padding(.horizontal, 10)

                SidebarRail(spaces: spaces) { space, isCurrent in
                    VStack(alignment: .leading, spacing: 0) {
                        title(of: space, isCurrent: isCurrent)
                        page(space)
                    }
                }
            }
            // Swipes are caught above the selector only, so its own row can scroll.
            .background(SwipeCatcher(makePager: { spaces.settle(); return SidebarRail<EmptyView>.pager(for: spaces) },
                                     onProgress: { spaces.pageProgress = $0 },
                                     onEnd: { SidebarRail<EmptyView>.finish($0, spaces: spaces, reduce: reduce) }))

            SpaceSelector(spaces: spaces, onNewProject: onNewProject, onChangeIcon: onChangeIcon,
                          onCustomize: { pickerOpen = true }, onArchive: onArchive)
        }
        .frame(width: SidebarMetrics.width)
        .frame(maxHeight: .infinity)
        // Up into the title bar, so the toggle sits on the traffic lights' row.
        .ignoresSafeArea(.container, edges: .top)
    }

    @ViewBuilder
    private func title(of space: Space, isCurrent: Bool) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            // Same order as the work area's breadcrumb: collection, then project.
            if let collection = spaces.collectionName(of: space) {
                Text(collection)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            if isCurrent {
                Button { pickerOpen.toggle() } label: { name(of: space) }
                    .buttonStyle(.plain)
                    .help(L("Customize this space"))
                    .popover(isPresented: $pickerOpen, arrowEdge: .trailing) {
                        ThemePicker(editor: theme)
                            .environment(\.colorScheme, dark ? .dark : .light)
                    }
                    .onChange(of: pickerOpen) { _, open in onPickerChange(open) }
                    // The view can go away with the popover open; release the peek hold.
                    .onDisappear { if pickerOpen { onPickerChange(false) } }
            } else {
                name(of: space)
            }
        }
        .padding(.horizontal, 14)
        .padding(.top, 14)
        .padding(.bottom, 10)
    }

    private func name(of space: Space) -> some View {
        HStack(spacing: 4) {
            Text(spaces.name(of: space))
                .font(.headline)
            Image(systemName: "paintpalette")
                .font(.caption)
                .foregroundStyle(.secondary)
        }
        .contentShape(Rectangle())
    }
}

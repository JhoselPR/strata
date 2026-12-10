import SwiftUI
import StrataKit

/// One dot per project, laid out by `DotLayout`; the current project shows its icon.
struct SpaceDots: View {
    @Bindable var spaces: SpacesModel
    var onChangeIcon: (ProjectRecord) -> Void
    var onCustomize: () -> Void
    var onArchive: (ProjectRecord) -> Void

    private static let dot: CGFloat = 6, icon: CGFloat = 18

    @State private var scroll = ScrollPosition()

    var body: some View {
        let projects = Array(spaces.ordered.dropFirst())
        let current = projects.firstIndex(of: spaces.current)
        GeometryReader { geo in
            let layout = DotLayout.make(count: projects.count, current: current, width: geo.size.width,
                                        dot: Self.dot, icon: Self.icon)
            if layout.scrolls {
                // More than fit even at 4 pt: a horizontal scroll that follows the current space.
                ScrollView(.horizontal, showsIndicators: false) {
                    row(projects, current: current, layout: layout, start: 0, height: geo.size.height)
                        .frame(width: layout.totalWidth, height: geo.size.height)
                }
                .scrollPosition($scroll)
                .onAppear { scroll.scrollTo(x: layout.offset) }
                .onChange(of: layout.offset) { _, x in withAnimation(.smooth(duration: 0.3)) { scroll.scrollTo(x: x) } }
            } else {
                row(projects, current: current, layout: layout,
                    start: (geo.size.width - layout.totalWidth) / 2, height: geo.size.height)
            }
        }
        .clipped()
        .frame(height: 28)
    }

    private func row(_ projects: [Space], current: Int?, layout: DotLayout, start: CGFloat, height: CGFloat) -> some View {
        ZStack(alignment: .leading) {
            ForEach(Array(projects.enumerated()), id: \.element) { index, space in
                item(space, isCurrent: index == current)
                    .position(x: start + layout.center(of: index), y: height / 2)
            }
        }
        .animation(.spring(duration: 0.3, bounce: 0.15), value: spaces.current)
    }

    @ViewBuilder
    private func item(_ space: Space, isCurrent: Bool) -> some View {
        let project = spaces.project(for: space)
        Button { spaces.select(space) } label: {
            ZStack {
                if isCurrent, let project {
                    Image(systemName: SpaceSymbol.name(project.symbol))
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.primary)
                        .frame(width: Self.icon, height: Self.icon)
                        .transition(.scale.combined(with: .opacity))
                } else {
                    Circle()
                        .fill(Color.primary.opacity(0.4))
                        .frame(width: Self.dot, height: Self.dot)
                }
            }
            // A bigger hit area than the dot itself.
            .frame(width: max(Self.icon, Self.dot + 8), height: 28)
            .contentShape(Rectangle())
            .hoverHighlight(cornerRadius: 6)
        }
        .buttonStyle(.plain)
        .help(spaces.name(of: space))
        .accessibilityLabel(spaces.name(of: space))
        .accessibilityAddTraits(isCurrent ? .isSelected : [])
        .contextMenu {
            if isCurrent, let project {
                Button(L("Change icon…")) { onChangeIcon(project) }
                Button(L("Customize…")) { onCustomize() }
                Divider()
                Button(L("Archive")) { onArchive(project) }
            }
        }
    }
}

import SwiftUI
import StrataKit

/// Bottom row of the sidebar: General fixed on the left, projects in a horizontal scroll.
struct SpaceSelector: View {
    static let height: CGFloat = 44

    @Bindable var spaces: SpacesModel

    var body: some View {
        HStack(spacing: 4) {
            chip(.general)
            Divider().frame(height: 20)
            ScrollViewReader { proxy in
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 4) {
                        ForEach(spaces.ordered.dropFirst(), id: \.self) { chip($0).id($0) }
                    }
                }
                .onChange(of: spaces.current) { _, space in
                    withAnimation { proxy.scrollTo(space) }
                }
            }
        }
        .padding(.horizontal, 8)
        .frame(height: Self.height - 8)
        .glassEffect(.regular, in: Capsule())
        .padding(.horizontal, 8)
        .padding(.bottom, 8)
    }

    private func chip(_ space: Space) -> some View {
        let isCurrent = spaces.current == space
        let project = spaces.project(for: space)
        return Button { spaces.select(space) } label: {
            HStack(spacing: 4) {
                Image(systemName: project.map { SpaceSymbol.name($0.symbol) } ?? "house")
                if let project { Text(project.key).font(.caption) }
            }
            .padding(.horizontal, 8)
            .frame(height: 28)
            .background(isCurrent ? Color.primary.opacity(0.12) : .clear, in: RoundedRectangle(cornerRadius: 7))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(spaces.name(of: space))
        .accessibilityLabel(spaces.name(of: space))
        .accessibilityAddTraits(isCurrent ? .isSelected : [])
    }
}

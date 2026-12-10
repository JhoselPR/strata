import SwiftUI

/// Narrow bar shown while the sidebar is collapsed.
struct CollapsedBar: View {
    static let width: CGFloat = 52

    var onExpand: () -> Void

    var body: some View {
        VStack(spacing: 14) {
            Button(action: onExpand) {
                Image(systemName: "sidebar.left")
            }
            .buttonStyle(.plain)
            .help("Mostrar barra lateral")
            .padding(.top, Sidebar.topInset)

            Image(systemName: "sun.max")
            Image(systemName: "calendar")
            Image(systemName: "tray")

            Spacer(minLength: 0)
        }
        .foregroundStyle(.secondary)
        .frame(width: Self.width)
        .frame(maxHeight: .infinity)
    }
}

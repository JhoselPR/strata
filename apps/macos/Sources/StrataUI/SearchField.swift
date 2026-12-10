import SwiftUI
import StrataKit

/// Glass search field at the top of the sidebar. Search arrives with plan 4; until then a
/// click (or ⌘K) only says so.
struct SearchField: View {
    var onActivate: () -> Void

    var body: some View {
        Button(action: onActivate) {
            HStack(spacing: 6) {
                Image(systemName: "magnifyingglass")
                Text(L("Search"))
                Spacer(minLength: 0)
                Text(verbatim: "⌘K").font(.caption).foregroundStyle(.tertiary)
            }
            .foregroundStyle(.secondary)
            .padding(.horizontal, 10)
            .frame(height: 30)
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .glassEffect(.regular.interactive(), in: Capsule())
        .accessibilityLabel(L("Search"))
    }
}

/// The glass round button that shows or hides the sidebar (same as ⌘\).
struct SidebarToggleButton: View {
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "sidebar.left")
                .frame(width: 28, height: 28)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .glassEffect(.regular.interactive(), in: Circle())
        .help(L("Show/Hide Sidebar"))
        .accessibilityLabel(L("Show/Hide Sidebar"))
    }
}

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
            .hoverHighlight(cornerRadius: 15)
        }
        .buttonStyle(.plain)
        .glassEffect(.regular.interactive(), in: Capsule())
        .accessibilityLabel(L("Search"))
    }
}

/// The button that shows or hides the sidebar (same as ⌘\): just the icon, fixed next to the
/// traffic lights in every sidebar mode, with a soft background under the pointer.
struct SidebarToggleButton: View {
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "sidebar.left")
                .font(.system(size: 14))
                .frame(width: 28, height: 28)
                .contentShape(Rectangle())
                .hoverHighlight(cornerRadius: 6)
        }
        .buttonStyle(.plain)
        .foregroundStyle(.secondary)
        .help(L("Show/Hide Sidebar"))
        .accessibilityLabel(L("Show/Hide Sidebar"))
    }
}

import SwiftUI

/// The soft background every control shows under the pointer (round 2, §2).
private struct HoverHighlight: ViewModifier {
    let cornerRadius: CGFloat
    let isActive: Bool
    @State private var hovering = false
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        content
            .background {
                if hovering && !isActive {
                    RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                        .fill(Color.primary.opacity(scheme == .dark ? 0.10 : 0.08))
                }
            }
            .onHover { hovering = $0 }
    }
}

extension View {
    /// A soft background while the pointer is over the view; none when `isActive` (the row
    /// keeps its own selected fill).
    func hoverHighlight(cornerRadius: CGFloat = 7, isActive: Bool = false) -> some View {
        modifier(HoverHighlight(cornerRadius: cornerRadius, isActive: isActive))
    }
}

/// Extra leading room for the work card's first header row while the title-bar controls
/// (traffic lights and the sidebar button) sit over the card.
private struct TitleBarLeadingKey: EnvironmentKey {
    static let defaultValue: CGFloat = 0
}

extension EnvironmentValues {
    var titleBarLeading: CGFloat {
        get { self[TitleBarLeadingKey.self] }
        set { self[TitleBarLeadingKey.self] = newValue }
    }
}

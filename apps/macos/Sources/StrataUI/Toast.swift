import SwiftUI
import StrataKit

/// A short note that fades in at the bottom of the window and goes away by itself.
struct Toast: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.callout)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .background(.regularMaterial, in: Capsule())
            .shadow(color: .black.opacity(0.12), radius: 8, y: 2)
            .accessibilityAddTraits(.isStaticText)
    }
}

/// Shows a `Toast` with `text` for 1.5 s each time `trigger` changes.
struct ToastHost: ViewModifier {
    let text: String
    let trigger: Int
    @State private var visible = false

    func body(content: Content) -> some View {
        content.overlay(alignment: .bottom) {
            if visible {
                Toast(text: text)
                    .padding(.bottom, 24)
                    .transition(.opacity.combined(with: .move(edge: .bottom)))
            }
        }
        .animation(.easeOut(duration: 0.2), value: visible)
        .task(id: trigger) {
            guard trigger > 0 else { return }
            visible = true
            try? await Task.sleep(for: .seconds(1.5))
            if !Task.isCancelled { visible = false }
        }
    }
}

extension View {
    func toast(_ text: String, trigger: Int) -> some View {
        modifier(ToastHost(text: text, trigger: trigger))
    }
}

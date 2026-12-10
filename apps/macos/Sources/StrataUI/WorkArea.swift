import SwiftUI
import StrataKit

/// The rounded card that holds the main content, floating over the window background.
struct WorkArea<Content: View>: View {
    var background: BackgroundRecord = .none
    var imagePath: String?
    @ViewBuilder var content: Content

    @Environment(\.colorScheme) private var scheme

    var body: some View {
        content
            .environment(\.colorScheme, contentScheme)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(WorkBackground(background: background, imagePath: imagePath))
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .shadow(color: .black.opacity(0.08), radius: 10)
    }

    /// With a colour background the card's text follows that colour (spec §5.10); otherwise the mode.
    private var contentScheme: ColorScheme {
        guard case .color(let stored) = background, let c = ThemeColor(stored: stored) else { return scheme }
        return Legibility.resolve([c], intensity: 1, dark: scheme == .dark).darkText ? .light : .dark
    }
}

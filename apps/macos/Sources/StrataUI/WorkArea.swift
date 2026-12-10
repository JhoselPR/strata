import SwiftUI
import StrataKit

/// The rounded card that holds the main content, floating over the window background.
struct WorkArea<Content: View>: View {
    var background: BackgroundRecord = .none
    var imagePath: String?
    @ViewBuilder var content: Content

    var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(WorkBackground(background: background, imagePath: imagePath))
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .strokeBorder(Color.primary.opacity(0.08))
            )
    }
}

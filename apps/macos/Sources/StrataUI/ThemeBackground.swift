import SwiftUI
import AppKit
import StrataKit

/// Window backdrop: the theme's gradient over the system background, plus grain.
struct ThemeBackground: View {
    let theme: ThemeRecord

    var body: some View {
        ZStack {
            Color(nsColor: .windowBackgroundColor)
            LinearGradient(
                colors: gradientColors,
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
            .opacity(0.35 + 0.65 * Double(theme.intensity))
            Image(decorative: GrainTexture.image, scale: 1)
                .resizable(resizingMode: .tile)
                .blendMode(.overlay)
                .opacity(Double(theme.grain) * 0.25)
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
    }

    private var gradientColors: [Color] {
        let colors = theme.colors.compactMap { Color(hex: $0) }
        switch colors.count {
        case 0: return [.clear, .clear]
        case 1: return [colors[0], colors[0]]
        default: return colors
        }
    }
}

/// Fill of the work card: nothing, a colour, or an image under a material veil.
struct WorkBackground: View {
    let background: BackgroundRecord
    /// Absolute path of the image, when the background is one.
    let imagePath: String?

    var body: some View {
        switch background {
        case .none:
            Color(nsColor: .windowBackgroundColor)
        case .color(let hex):
            Color(hex: hex) ?? Color(nsColor: .windowBackgroundColor)
        case .image:
            ImageBackground(path: imagePath)
        }
    }
}

private struct ImageBackground: View {
    let path: String?
    @State private var image: NSImage?

    var body: some View {
        ZStack {
            Color(nsColor: .windowBackgroundColor)
            if let image {
                // Fill without letting the image's size drive the layout.
                Color.clear.overlay(
                    Image(nsImage: image).resizable().scaledToFill()
                )
                .clipped()
                Rectangle().fill(.regularMaterial)
            }
        }
        .task(id: path) {
            image = path.flatMap { NSImage(contentsOfFile: $0) }
        }
    }
}

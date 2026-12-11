import SwiftUI
import AppKit
import ImageIO
import StrataKit

/// Window backdrop: the theme's gradient over the system background, plus grain.
struct ThemeBackground: View {
    let theme: ThemeRecord
    /// Off when the backdrop is drawn at an explicit frame (a slice of it, behind the task panel).
    var ignoresSafeArea = true
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        ZStack {
            Color(nsColor: .windowBackgroundColor)
            LinearGradient(
                colors: gradientColors,
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
            Image(decorative: GrainTexture.image, scale: 1)
                .resizable(resizingMode: .tile)
                .blendMode(.overlay)
                .opacity(Double(theme.grain) * 0.25)
        }
        .ignoresSafeArea(edges: ignoresSafeArea ? .all : [])
        .allowsHitTesting(false)
    }

    private var gradientColors: [Color] {
        // Intensity and the contrast push are already in `shown` (spec §5.6.7).
        let colors = Self.rendered(theme, dark: scheme == .dark).shown.map { Color($0) }
        switch colors.count {
        case 0: return [.clear, .clear]
        case 1: return [colors[0], colors[0]]
        default: return colors
        }
    }
}

extension ThemeBackground {
    /// The theme as drawn in `dark` or light (what `ThemeEditor.rendered` gives for its own draft).
    static func rendered(_ theme: ThemeRecord, dark: Bool) -> Legibility.Result {
        let colors = theme.colors.compactMap(ThemeColor.init(stored:))
        return Legibility.resolve(colors.isEmpty ? [.field(hue: 232, vividness: 0.55)] : colors,
                                  intensity: Double(theme.intensity), dark: dark)
    }

    /// The mode text takes to read on the theme drawn in `dark` or light (spec §5.10).
    static func textScheme(_ theme: ThemeRecord, dark: Bool) -> ColorScheme {
        rendered(theme, dark: dark).darkText ? .light : .dark
    }
}

/// Fill of the work card: nothing, a colour, or an image under a material veil.
struct WorkBackground: View {
    let background: BackgroundRecord
    @Environment(\.colorScheme) private var scheme
    /// Absolute path of the image, when the background is one.
    let imagePath: String?

    var body: some View {
        switch background {
        case .none:
            Color(nsColor: .windowBackgroundColor)
        case .color(let stored):
            // Pushed for contrast like the sidebar, so the card's text stays readable.
            ThemeColor(stored: stored).flatMap { Legibility.resolve([$0], intensity: 1, dark: scheme == .dark).shown.first }
                .map { Color($0) } ?? Color(nsColor: .windowBackgroundColor)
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
            // Decoded and downsampled off the main thread; the previous image stays
            // until the new one is ready.
            guard let path else { image = nil; return }
            let decoded = await Task.detached(priority: .userInitiated) { Self.thumbnail(path: path) }.value
            guard !Task.isCancelled else { return }
            image = decoded.map { NSImage(cgImage: $0, size: NSSize(width: $0.width, height: $0.height)) }
        }
    }

    /// Longest side kept, enough for a large window on a retina display.
    private nonisolated static let maxPixelSize = 2560

    private nonisolated static func thumbnail(path: String) -> CGImage? {
        let url = URL(fileURLWithPath: path) as CFURL
        guard let source = CGImageSourceCreateWithURL(url, nil) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: maxPixelSize,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }
}

extension Color {
    /// A colour from 0...255 components, in sRGB.
    init(_ rgb: RGB) {
        self.init(.sRGB, red: rgb.r / 255, green: rgb.g / 255, blue: rgb.b / 255)
    }
}

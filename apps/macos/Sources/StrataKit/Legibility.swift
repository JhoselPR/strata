import Foundation

/// Text contrast over a theme (spec §5.6.7): the text picks dark or light, and when even
/// that falls under 4.5:1 the colours are pushed away from the text only for display.
public enum Legibility {
    /// Whether the card's text is dark: a colour background decides, otherwise the mode.
    public static func cardDarkText(background: BackgroundRecord, dark: Bool) -> Bool {
        guard case .color(let stored) = background, let c = ThemeColor(stored: stored) else { return !dark }
        return resolve([c], intensity: 1, dark: dark).darkText
    }

    /// Whether the fixed sidebar button draws dark: over the card when the sidebar is hidden
    /// (no peek), over the sidebar's gradient otherwise.
    public static func toggleDarkText(sidebarDarkText: Bool, overCard: Bool,
                                      cardBackground: BackgroundRecord, dark: Bool) -> Bool {
        overCard ? cardDarkText(background: cardBackground, dark: dark) : sidebarDarkText
    }

    public static let minimum = 4.5
    /// Secondary text (macOS's secondary label) is the ink at about half opacity; it needs 3:1.
    public static let secondaryAlpha = 0.5
    public static let secondaryMinimum = 3.0
    static let lightBase = RGB(r: 246, g: 245, b: 249)
    static let darkBase = RGB(r: 28, g: 28, b: 32)
    static let darkInk = RGB(r: 29, g: 29, b: 31)
    static let white = RGB(r: 255, g: 255, b: 255)
    static let black = RGB(r: 0, g: 0, b: 0)

    /// WCAG 2.x contrast ratio, 1...21.
    public static func ratio(_ a: RGB, _ b: RGB) -> Double {
        let la = luminance(a), lb = luminance(b)
        return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)
    }

    /// WCAG relative luminance, 0...1.
    public static func luminance(_ c: RGB) -> Double {
        func lin(_ v: Double) -> Double {
            let s = min(1, max(0, v / 255))
            return s <= 0.03928 ? s / 12.92 : pow((s + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    public struct Result: Equatable, Sendable {
        /// True for dark text, false for white.
        public var darkText: Bool
        /// The colours to draw, one per theme colour, after intensity and any contrast push.
        public var shown: [RGB]
        /// True when the colours had to be pushed to reach 4.5:1.
        public var adjusted: Bool
    }

    /// The text colour for `darkText`.
    public static func text(darkText: Bool) -> RGB { darkText ? darkInk : white }

    /// Mean of the colours (the gradient's overall tone).
    public static func average(_ colors: [RGB]) -> RGB {
        guard !colors.isEmpty else { return black }
        let n = Double(colors.count)
        return RGB(r: colors.map(\.r).reduce(0, +) / n,
                   g: colors.map(\.g).reduce(0, +) / n,
                   b: colors.map(\.b).reduce(0, +) / n)
    }

    /// Colours as drawn with intensity `k` over the mode's base, and the text that reads on them.
    public static func resolve(_ colors: [ThemeColor], intensity: Double, dark: Bool) -> Result {
        let k = min(1, max(0, intensity))
        let base = dark ? darkBase : lightBase
        var shown = colors.map { $0.rgb(dark: dark).mixed(with: base, 1 - k) }
        let avg = average(shown)
        let darkText = ratio(avg, darkInk) >= ratio(avg, white)
        let ink = text(darkText: darkText), away = darkText ? white : black
        var adjusted = false
        // Text runs over every part of the gradient: each stop is pushed on its own until it
        // reads for primary and secondary text.
        shown = shown.map { stop in
            var stop = stop
            var steps = 0
            while !reads(stop, ink: ink), steps < 60 {
                stop = stop.mixed(with: away, 0.05)
                adjusted = true
                steps += 1
            }
            return stop
        }
        return Result(darkText: darkText, shown: shown, adjusted: adjusted)
    }

    /// Primary text at 4.5:1 and secondary text (the ink at half opacity) at 3:1.
    static func reads(_ stop: RGB, ink: RGB) -> Bool {
        ratio(stop, ink) >= minimum && ratio(stop, stop.mixed(with: ink, secondaryAlpha)) >= secondaryMinimum
    }

    /// An exact colour outside the mode's comfortable range: luminance under 0.25 in light
    /// or over 0.35 in dark. Field colours always fit their mode.
    public static func isOutOfRange(_ c: ThemeColor, dark: Bool) -> Bool {
        guard case .exact = c else { return false }
        let l = luminance(c.rgb(dark: dark))
        return dark ? l > 0.35 : l < 0.25
    }
}

import Foundation

/// A colour as red, green and blue in 0...255.
public struct RGB: Equatable, Sendable {
    public var r, g, b: Double
    public init(r: Double, g: Double, b: Double) { self.r = r; self.g = g; self.b = b }

    /// `"#RRGGBB"` or `"#RGB"`, case-insensitive; nil for anything else.
    public init?(hex: String) {
        guard hex.hasPrefix("#") else { return nil }
        var digits = String(hex.dropFirst())
        if digits.count == 3 { digits = digits.map { "\($0)\($0)" }.joined() }
        guard digits.count == 6, let v = UInt32(digits, radix: 16) else { return nil }
        self.init(r: Double(v >> 16 & 0xFF), g: Double(v >> 8 & 0xFF), b: Double(v & 0xFF))
    }

    public var hex: String {
        func c(_ x: Double) -> Int { Int(min(255, max(0, x)).rounded()) }
        return String(format: "#%02X%02X%02X", c(r), c(g), c(b))
    }

    /// Straight blend: `t` = 0 is `self`, 1 is `other`.
    public func mixed(with other: RGB, _ t: Double) -> RGB {
        RGB(r: r + (other.r - r) * t, g: g + (other.g - g) * t, b: b + (other.b - b) * t)
    }
}

/// One colour of a space's theme (spec §5.6): a position in the colour field,
/// drawn with the lightness range of the mode on screen, or an exact hex that never changes.
public enum ThemeColor: Equatable, Sendable {
    /// `hue` 0..<360; `vividness` 0...1, where 0 is vivid and 1 soft.
    case field(hue: Double, vividness: Double)
    /// `"#RRGGBB"`.
    case exact(hex: String)

    /// Reads the stored form (as the core validates it): `"field:H,V"`, `"exact:#RRGGBB"`,
    /// or a bare `"#RRGGBB"` / `"#RGB"`, which reads as the field colour at its position (§5.10).
    public init?(stored: String) {
        if stored.hasPrefix("field:") {
            let parts = stored.dropFirst(6).split(separator: ",", omittingEmptySubsequences: false)
            guard parts.count == 2, let h = Int(parts[0]), (0..<360).contains(h),
                  let v = Double(parts[1]), (0...1).contains(v),
                  parts[1].split(separator: ".").dropFirst().first.map({ $0.count <= 2 }) ?? true
            else { return nil }
            self = .field(hue: Double(h), vividness: v)
        } else if stored.hasPrefix("exact:") {
            guard let rgb = RGB(hex: String(stored.dropFirst(6))) else { return nil }
            self = .exact(hex: rgb.hex)
        } else if let rgb = RGB(hex: stored) {
            self = .legacy(hex: rgb.hex)
        } else {
            return nil
        }
    }

    /// The form the core stores: `"field:220,0.30"` or `"exact:#3FA7D6"`.
    public var stored: String {
        switch self {
        case .field(let h, let v):
            return "field:\(Int(h.rounded()) % 360),\(String(format: "%.2f", min(1, max(0, v))))"
        case .exact(let hex):
            return "exact:" + (RGB(hex: hex)?.hex ?? hex)
        }
    }

    /// The colour as drawn. A field colour takes the lightness range of the mode; an exact one ignores it.
    public func rgb(dark: Bool) -> RGB {
        switch self {
        case .field(let h, let v):
            let s = (90 - v * 55) / 100
            let l = (dark ? 46 - v * 16 : 62 + v * 22) / 100
            return Self.hsl(h, s, l)
        case .exact(let hex):
            return RGB(hex: hex) ?? RGB(r: 0, g: 0, b: 0)
        }
    }

    /// Where the colour sits in the field. For an exact colour: its HSL hue and 1 − saturation,
    /// with vividness kept to 0.03…0.97 so the marker stays inside the field.
    public var fieldPosition: (hue: Double, vividness: Double) {
        switch self {
        case .field(let h, let v): return (h, v)
        case .exact:
            let (h, s, _) = Self.toHSL(rgb(dark: false))
            return (h, min(0.97, max(0.03, 1 - s)))
        }
    }

    /// A hex saved before field colours existed: read as the field colour at its position (§5.10).
    public static func legacy(hex: String) -> ThemeColor {
        let p = ThemeColor.exact(hex: hex).fieldPosition
        return .field(hue: p.hue, vividness: (p.vividness * 100).rounded() / 100)
    }

    // MARK: HSL

    static func hsl(_ h: Double, _ s: Double, _ l: Double) -> RGB {
        let c = (1 - abs(2 * l - 1)) * s
        let hp = (h.truncatingRemainder(dividingBy: 360) + 360).truncatingRemainder(dividingBy: 360) / 60
        let x = c * (1 - abs(hp.truncatingRemainder(dividingBy: 2) - 1))
        let (r, g, b): (Double, Double, Double) = switch hp {
        case ..<1: (c, x, 0)
        case ..<2: (x, c, 0)
        case ..<3: (0, c, x)
        case ..<4: (0, x, c)
        case ..<5: (x, 0, c)
        default: (c, 0, x)
        }
        let m = l - c / 2
        return RGB(r: (r + m) * 255, g: (g + m) * 255, b: (b + m) * 255)
    }

    /// Hue in degrees, saturation and lightness in 0...1.
    static func toHSL(_ c: RGB) -> (Double, Double, Double) {
        let r = c.r / 255, g = c.g / 255, b = c.b / 255
        let mx = max(r, g, b), mn = min(r, g, b), d = mx - mn
        let l = (mx + mn) / 2
        guard d > 0 else { return (0, 0, l) }
        let s = d / (1 - abs(2 * l - 1))
        var h: Double
        if mx == r { h = ((g - b) / d).truncatingRemainder(dividingBy: 6) }
        else if mx == g { h = (b - r) / d + 2 }
        else { h = (r - g) / d + 4 }
        h *= 60
        if h < 0 { h += 360 }
        return (h, min(1, s), l)
    }
}

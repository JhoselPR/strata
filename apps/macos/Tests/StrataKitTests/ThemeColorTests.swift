import Testing
@testable import StrataKit

/// HSL lightness in percent.
func hslLightness(_ c: RGB) -> Double {
    (max(c.r, c.g, c.b) + min(c.r, c.g, c.b)) / 2 / 255 * 100
}

@Test func stored_round_trip() {
    #expect(ThemeColor(stored: "field:220,0.3")?.stored == "field:220,0.30")
    #expect(ThemeColor(stored: "exact:#3fa7d6")?.stored == "exact:#3FA7D6")
    #expect(ThemeColor(stored: "exact:#abc")?.stored == "exact:#AABBCC")
    #expect(ThemeColor(stored: "#abc") == .legacy(hex: "#AABBCC")) // bare hex: field colour
    #expect(ThemeColor(stored: "exact:3fa7d6") == nil)
    #expect(ThemeColor(stored: "field:400,0.2") == nil)
    #expect(ThemeColor(stored: "field:20,1.5") == nil)
    #expect(ThemeColor(stored: "blue") == nil)
}

@Test func field_ranges_follow_mode() {
    for h in stride(from: 0.0, through: 350, by: 10) {
        for v in stride(from: 0.0, through: 1.0001, by: 0.1) {
            let c = ThemeColor.field(hue: h, vividness: v)
            let light = hslLightness(c.rgb(dark: false)), dark = hslLightness(c.rgb(dark: true))
            #expect(light >= 61.5 && light <= 84.5, "light \(h),\(v): \(light)")
            #expect(dark >= 29.5 && dark <= 46.5, "dark \(h),\(v): \(dark)")
        }
    }
}

@Test func exact_ignores_mode() {
    let c = ThemeColor.exact(hex: "#3FA7D6")
    #expect(c.rgb(dark: true) == c.rgb(dark: false))
    #expect(c.rgb(dark: true) == RGB(r: 0x3F, g: 0xA7, b: 0xD6))
}

@Test func legacy_hex_becomes_field_position() {
    guard case .field(let h, let v) = ThemeColor.legacy(hex: "#1E3A5F") else {
        Issue.record("legacy must be a field color"); return
    }
    #expect(abs(h - 214) < 1)
    #expect(v >= 0.03 && v <= 0.97)
}

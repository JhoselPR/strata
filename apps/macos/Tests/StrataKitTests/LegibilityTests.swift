import Testing
@testable import StrataKit

private let black = RGB(r: 0, g: 0, b: 0), white = RGB(r: 255, g: 255, b: 255)

@Test func ratio_extremes() {
    #expect(abs(Legibility.ratio(black, white) - 21) < 0.01)
    #expect(abs(Legibility.ratio(white, black) - 21) < 0.01)
    let x = RGB(r: 120, g: 80, b: 200)
    #expect(abs(Legibility.ratio(x, x) - 1) < 0.0001)
}

@Test func legibility_holds_for_every_stored_form() {
    var colors: [ThemeColor] = [.exact(hex: "#000000"), .exact(hex: "#FFFFFF"), .exact(hex: "#4A4E69"),
                                .exact(hex: "#F2E6D0"), .legacy(hex: "#1E3A5F")]
    for h in stride(from: 0.0, through: 350, by: 30) {
        for v in stride(from: 0.0, through: 1.0001, by: 0.25) { colors.append(.field(hue: h, vividness: v)) }
    }
    let sets = colors.map { [$0] } + [[colors[0], colors[1]], [colors[2], colors[3], colors[4]]]
    for set in sets {
        for k in [0.0, 0.5, 1.0] {
            for dark in [false, true] {
                let r = Legibility.resolve(set, intensity: k, dark: dark)
                let ratio = Legibility.ratio(Legibility.average(r.shown), Legibility.text(darkText: r.darkText))
                #expect(ratio >= 4.5, "\(set.map(\.stored)) k=\(k) dark=\(dark): \(ratio)")
                #expect(r.shown.count == set.count)
            }
        }
    }
}

@Test func pastel_in_light_gets_dark_text() {
    let color = ThemeColor.field(hue: 220, vividness: 0.3)
    let r = Legibility.resolve([color], intensity: 0.6, dark: false)
    #expect(r.darkText == true)
    // Pushed lighter for the secondary text's 3:1, but it keeps its hue (still blue).
    let before = color.rgb(dark: false).mixed(with: Legibility.lightBase, 0.4)
    #expect(Legibility.luminance(r.shown[0]) >= Legibility.luminance(before))
    #expect(r.shown[0].b > r.shown[0].r && r.shown[0].b > r.shown[0].g)
}

@Test func out_of_range_flags() {
    #expect(Legibility.isOutOfRange(.exact(hex: "#1E3A5F"), dark: false) == true)
    #expect(Legibility.isOutOfRange(.exact(hex: "#1E3A5F"), dark: true) == false)
    #expect(Legibility.isOutOfRange(.field(hue: 10, vividness: 0.5), dark: false) == false)
}

/// The text runs over every part of the gradient, not over its average: each stop must read
/// at 4.5:1 for primary text and 3:1 for secondary text (spec §5.6.7).
@Test func every_stop_reads_for_primary_and_secondary_text() {
    var colors: [ThemeColor] = [.exact(hex: "#000000"), .exact(hex: "#FFFFFF"), .exact(hex: "#4A4E69"),
                                .exact(hex: "#F2E6D0"), .legacy(hex: "#1E3A5F")]
    for h in stride(from: 0.0, through: 350, by: 30) {
        for v in stride(from: 0.0, through: 1.0001, by: 0.25) { colors.append(.field(hue: h, vividness: v)) }
    }
    let pastel = ThemeColor.field(hue: 60, vividness: 0)
    let sets = colors.map { [$0] } + [[colors[0], pastel], [colors[0], colors[1]], [colors[2], colors[3], colors[4]]]
    for set in sets {
        for k in [0.0, 0.5, 1.0] {
            for dark in [false, true] {
                let r = Legibility.resolve(set, intensity: k, dark: dark)
                let ink = Legibility.text(darkText: r.darkText)
                for stop in r.shown {
                    let primary = Legibility.ratio(stop, ink)
                    let secondary = Legibility.ratio(stop, stop.mixed(with: ink, Legibility.secondaryAlpha))
                    #expect(primary >= 4.5, "\(set.map(\.stored)) k=\(k) dark=\(dark): primary \(primary)")
                    #expect(secondary >= 3, "\(set.map(\.stored)) k=\(k) dark=\(dark): secondary \(secondary)")
                }
            }
        }
    }
}

@Test func toggle_follows_the_card_when_the_sidebar_is_hidden() {
    // Dark gradient (light sidebar text) over a light card: the button reads on the card.
    #expect(Legibility.toggleDarkText(sidebarDarkText: false, overCard: true, cardBackground: .none, dark: false))
    #expect(!Legibility.toggleDarkText(sidebarDarkText: true, overCard: true, cardBackground: .none, dark: true))
    // Pinned or peeking: the button sits on the sidebar.
    #expect(!Legibility.toggleDarkText(sidebarDarkText: false, overCard: false, cardBackground: .none, dark: false))
}

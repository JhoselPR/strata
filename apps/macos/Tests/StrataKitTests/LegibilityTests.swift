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
    let r = Legibility.resolve([.field(hue: 220, vividness: 0.3)], intensity: 0.6, dark: false)
    #expect(r.darkText == true)
    #expect(r.adjusted == false)
}

@Test func out_of_range_flags() {
    #expect(Legibility.isOutOfRange(.exact(hex: "#1E3A5F"), dark: false) == true)
    #expect(Legibility.isOutOfRange(.exact(hex: "#1E3A5F"), dark: true) == false)
    #expect(Legibility.isOutOfRange(.field(hue: 10, vividness: 0.5), dark: false) == false)
}

import Foundation
import Testing
@testable import StrataKit

private func december() -> Date {
    var c = DateComponents(); c.year = 2026; c.month = 12; c.day = 1
    return Calendar(identifier: .gregorian).date(from: c)!
}

@Test func month_title_in_spanish_capitalizes_only_the_first_letter() {
    #expect(MonthTitle.string(for: december(), locale: Locale(identifier: "es")) == "Diciembre de 2026")
}

@Test func month_title_in_english() {
    #expect(MonthTitle.string(for: december(), locale: Locale(identifier: "en")) == "December 2026")
}

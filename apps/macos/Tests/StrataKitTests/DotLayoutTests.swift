import CoreGraphics
import Testing
@testable import StrataKit

@Test func few_dots_use_ideal_spacing() {
    let l = DotLayout.make(count: 5, current: 2, width: 160)
    #expect(l.spacing == 10)
    #expect(l.scrolls == false)
    #expect(l.offset == 0)
    #expect(l.totalWidth <= 160)
}

@Test func crowded_dots_shrink_spacing() {
    let l = DotLayout.make(count: 14, current: 0, width: 160)
    #expect(l.spacing >= 4 && l.spacing < 10)
    #expect(l.scrolls == false)
    #expect(abs(l.totalWidth - 160) < 0.001)
}

@Test func many_dots_scroll_and_keep_current_visible() {
    for current in [0, 25, 49] {
        let l = DotLayout.make(count: 50, current: current, width: 160)
        #expect(l.scrolls == true)
        #expect(l.spacing == 4)
        let x = l.center(of: current) - l.offset
        #expect(x >= 0 && x <= 160, "current \(current): \(x)")
        #expect(l.offset >= 0 && l.offset <= l.totalWidth - 160)
    }
}

@Test func no_dots_in_general_only() {
    let l = DotLayout.make(count: 0, current: nil, width: 160)
    #expect(l.totalWidth == 0)
    #expect(l.scrolls == false)
}

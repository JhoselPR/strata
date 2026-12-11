import Testing
@testable import StrataKit

@Test func first_unused_color() {
    #expect(AutoColor.next(used: []) == "#E5484D")
    #expect(AutoColor.next(used: ["#E5484D", "#F76B15"]) == "#FFC53D")
    #expect(AutoColor.next(used: ["#F76B15"]) == "#E5484D")
}

@Test func least_used_when_full() {
    let all = AutoColor.palette
    #expect(AutoColor.next(used: all) == all[0])
    #expect(AutoColor.next(used: all + [all[0], all[1], all[2]]) == all[3])
    #expect(AutoColor.next(used: all + all.filter { $0 != "#12A594" }) == "#12A594")
}

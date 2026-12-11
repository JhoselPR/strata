import Testing
@testable import StrataKit

@Test func start_after_due_pushes_due() {
    let r = DateOrder.withStart("2026-12-15", due: "2026-12-10")
    #expect(r.start == "2026-12-15" && r.due == "2026-12-15")
}

@Test func start_before_due_keeps_due() {
    let r = DateOrder.withStart("2026-12-05", due: "2026-12-10")
    #expect(r.start == "2026-12-05" && r.due == "2026-12-10")
}

@Test func due_before_start_pulls_start() {
    let r = DateOrder.withDue("2026-12-01", start: "2026-12-08")
    #expect(r.start == "2026-12-01" && r.due == "2026-12-01")
}

@Test func clearing_a_date_leaves_the_other() {
    let a = DateOrder.withStart(nil, due: "2026-12-10")
    #expect(a.start == nil && a.due == "2026-12-10")
    let b = DateOrder.withDue(nil, start: "2026-12-08")
    #expect(b.start == "2026-12-08" && b.due == nil)
}

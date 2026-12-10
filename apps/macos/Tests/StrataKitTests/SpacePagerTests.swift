import CoreGraphics
import Testing
@testable import StrataKit

private func pager(previous: Bool = true, next: Bool = true) -> SpacePager {
    var p = SpacePager(width: 260, canPrevious: previous, canNext: next)
    p.begin()
    return p
}

@Test func past_threshold_commits() {
    var p = pager()
    p.drag(deltaX: -90, deltaY: 0)
    #expect(p.progress < -SpacePager.commitFraction)
    #expect(p.end(velocityX: 0) == .next)
    #expect(p.progress == 0)
}

@Test func short_drag_cancels() {
    var p = pager()
    p.drag(deltaX: -40, deltaY: 0)
    #expect(p.end(velocityX: 0) == nil)
    #expect(p.progress == 0)
}

@Test func flick_commits() {
    var p = pager()
    p.drag(deltaX: -30, deltaY: 0)
    #expect(p.end(velocityX: -800) == .next)
    var q = pager()
    q.drag(deltaX: 30, deltaY: 0)
    #expect(q.end(velocityX: 800) == .previous)
}

@Test func back_and_forth_cancels() {
    var p = pager()
    p.drag(deltaX: -120, deltaY: 0)
    p.drag(deltaX: 110, deltaY: 0)
    #expect(p.end(velocityX: 0) == nil)
}

@Test func edges_resist_and_never_step() {
    var p = pager(previous: false)
    p.drag(deltaX: 200, deltaY: 0)
    #expect(p.progress > 0)
    #expect(p.progress <= 200 / 260 / 3 + 0.001)
    #expect(p.end(velocityX: 2000) == nil)
}

@Test func vertical_start_is_ignored() {
    var p = pager()
    p.drag(deltaX: 2, deltaY: 30)
    p.drag(deltaX: -200, deltaY: 0)
    #expect(p.progress == 0)
    #expect(p.end(velocityX: 0) == nil)
}

@Test func progress_stays_within_one() {
    var p = pager()
    p.drag(deltaX: -900, deltaY: 0)
    #expect(p.progress == -1)
}

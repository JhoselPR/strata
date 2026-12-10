import Testing
@testable import StrataKit

@Test func swipe_emits_once_per_gesture() {
    var acc = SwipeAccumulator()
    #expect(acc.feed(deltaX: -40, deltaY: 0, phase: .began) == nil)
    #expect(acc.feed(deltaX: -40, deltaY: 0, phase: .changed) == nil)
    #expect(acc.feed(deltaX: -40, deltaY: 0, phase: .changed) == .next)
    #expect(acc.feed(deltaX: -40, deltaY: 0, phase: .changed) == nil)
    #expect(acc.feed(deltaX: 0, deltaY: 0, phase: .ended) == nil)
    // A new gesture can emit again, in the other direction too.
    #expect(acc.feed(deltaX: 50, deltaY: 0, phase: .began) == nil)
    #expect(acc.feed(deltaX: 50, deltaY: 0, phase: .changed) == .previous)
}

@Test func swipe_ignores_vertical_and_momentum() {
    var acc = SwipeAccumulator()
    #expect(acc.feed(deltaX: -30, deltaY: 100, phase: .began) == nil)
    #expect(acc.feed(deltaX: -30, deltaY: 100, phase: .changed) == nil)
    #expect(acc.feed(deltaX: 0, deltaY: 0, phase: .ended) == nil)
    #expect(acc.feed(deltaX: -200, deltaY: 0, phase: .momentum) == nil)
    #expect(acc.feed(deltaX: -50, deltaY: 0, phase: .began) == nil)
    #expect(acc.feed(deltaX: -200, deltaY: 0, phase: .momentum) == nil)
}

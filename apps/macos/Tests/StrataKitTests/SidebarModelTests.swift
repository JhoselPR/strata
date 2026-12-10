import Testing
@testable import StrataKit

@MainActor
@Test func toggle_switches_mode_and_clears_peek() {
    let model = SidebarModel()
    #expect(model.mode == .pinned)
    model.toggle()
    #expect(model.mode == .collapsed)
    model.hoverEntered()
    #expect(model.isPeeking)
    model.toggle()
    #expect(model.mode == .pinned)
    #expect(!model.isPeeking)
}

@MainActor
@Test func hover_peeks_only_when_collapsed() {
    let model = SidebarModel()
    model.hoverEntered()
    #expect(!model.isPeeking)
    model.toggle()
    model.hoverEntered()
    #expect(model.isPeeking)
    model.hoverExited()
    #expect(!model.isPeeking)
}

@MainActor
@Test func peek_stays_while_held() {
    let model = SidebarModel()
    model.toggle()
    model.hoverEntered()
    model.holdPeek(true)
    model.hoverExited() // e.g. the pointer moved into a popover
    #expect(model.isPeeking)
    model.holdPeek(false) // released after the pointer already left
    #expect(!model.isPeeking)

    // Released while the pointer is still over the sidebar: the peek stays.
    model.hoverEntered()
    model.holdPeek(true)
    model.holdPeek(false)
    #expect(model.isPeeking)
    model.hoverExited()
    #expect(!model.isPeeking)
}

@MainActor
@Test func toggle_clears_the_hold() {
    let model = SidebarModel()
    model.toggle()
    model.hoverEntered()
    model.holdPeek(true) // popover open, then the sidebar view is torn down
    model.toggle()
    model.toggle()
    model.hoverEntered()
    model.hoverExited()
    #expect(!model.isPeeking)
}

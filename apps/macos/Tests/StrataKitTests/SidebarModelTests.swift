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

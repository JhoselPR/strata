import Testing
@testable import StrataKit

@Test func plain_arrows_select() {
    #expect(BoardKeyAction.resolve(.left, modifiers: []) == .select(.left))
    #expect(BoardKeyAction.resolve(.down, modifiers: []) == .select(.down))
}

@Test func option_arrows_shift_phase_and_reorder() {
    #expect(BoardKeyAction.resolve(.left, modifiers: [.option]) == .shiftPhase(-1))
    #expect(BoardKeyAction.resolve(.right, modifiers: [.option]) == .shiftPhase(1))
    #expect(BoardKeyAction.resolve(.up, modifiers: [.option]) == .reorder(-1))
    #expect(BoardKeyAction.resolve(.down, modifiers: [.option]) == .reorder(1))
}

@Test func return_opens_and_command_delete_archives() {
    #expect(BoardKeyAction.resolve(.return, modifiers: []) == .open)
    #expect(BoardKeyAction.resolve(.delete, modifiers: [.command]) == .archive)
    #expect(BoardKeyAction.resolve(.delete, modifiers: []) == nil)
}

@Test func other_combinations_are_not_the_boards() {
    #expect(BoardKeyAction.resolve(.left, modifiers: [.command]) == nil)
    #expect(BoardKeyAction.resolve(.left, modifiers: [.option, .shift]) == nil)
    #expect(BoardKeyAction.resolve(.return, modifiers: [.command]) == nil)
}

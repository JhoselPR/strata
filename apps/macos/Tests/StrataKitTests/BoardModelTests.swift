import Foundation
import SQLite3
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-board-\(UUID().uuidString)")
}

/// The bridge has no phase-rule or hidden setters, so tests write them with a second
/// connection and reload (the same path another process would take).
@MainActor
private func sql(_ dir: URL, _ statement: String, _ app: AppModel) {
    var db: OpaquePointer?
    #expect(sqlite3_open(dir.appendingPathComponent("strata.db").path, &db) == SQLITE_OK)
    #expect(sqlite3_exec(db, statement, nil, nil, nil) == SQLITE_OK)
    sqlite3_close(db)
    app.reload()
}

@MainActor
private func newTask(_ app: AppModel, _ title: String, phase: String) throws -> TaskRecord {
    try app.store.createTask(scope: nil, title: title, phaseId: phase, description: "")
}

@MainActor
private func general(_ dir: URL) throws -> (AppModel, BoardModel, [PhaseRecord]) {
    let app = try AppModel(dataDir: dir)
    let board = BoardModel(app: app, scope: nil)
    return (app, board, board.phases)
}

@MainActor
@Test func columns_follow_phases_and_hide_hidden() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    #expect(phases.count == 3)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    app.reload()
    #expect(board.tasks(in: phases[0].id).map(\.id) == [a.id, b.id])
    #expect(board.tasks(in: phases[1].id).isEmpty)
    sql(dir, "UPDATE phases SET hidden = 1 WHERE id = '\(phases[1].id)'", app)
    #expect(board.phases.map(\.id) == [phases[0].id, phases[2].id])
}

@MainActor
@Test func move_between_columns_and_within() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    let c = try newTask(app, "C", phase: phases[0].id)
    app.reload()
    board.move(c.id, to: phases[0].id, before: a.id)
    #expect(board.tasks(in: phases[0].id).map(\.id) == [c.id, a.id, b.id])
    board.move(a.id, to: phases[1].id, before: nil)
    #expect(board.tasks(in: phases[0].id).map(\.id) == [c.id, b.id])
    #expect(board.tasks(in: phases[1].id).map(\.id) == [a.id])
    board.move(b.id, to: phases[1].id, before: a.id)
    #expect(board.tasks(in: phases[1].id).map(\.id) == [b.id, a.id])
}

@MainActor
@Test func move_to_same_place_writes_nothing() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    app.reload()
    let label = app.undoLabel
    let sortA = try app.store.task(id: a.id).sort
    board.move(a.id, to: phases[0].id, before: b.id)
    board.move(b.id, to: phases[0].id, before: nil)
    board.move(a.id, to: phases[0].id, before: a.id)
    #expect(app.undoLabel == label)
    #expect(try app.store.task(id: a.id).sort == sortA)
    board.select(.down)
    #expect(board.selection == a.id)
    board.shiftPhase(-1)
    board.reorder(-1)
    #expect(app.undoLabel == label)
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
    #expect(try app.store.task(id: a.id).sort == sortA)
    #expect(app.alert == nil)
}

@MainActor
@Test func rule_violation_asks_then_forces() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[1].id)
    app.reload()
    sql(dir, "UPDATE phases SET rules = '{\"wip_limit\":1}' WHERE id = '\(phases[1].id)'", app)
    board.move(a.id, to: phases[1].id, before: b.id)
    let pending = try #require(board.pendingMove)
    #expect(pending.taskId == a.id && pending.phaseId == phases[1].id && pending.before == b.id)
    #expect(!pending.message.isEmpty)
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
    #expect(app.alert == nil)
    board.confirmMove()
    #expect(board.pendingMove == nil)
    #expect(board.tasks(in: phases[1].id).map(\.id) == [a.id, b.id])

    let d = try newTask(app, "D", phase: phases[0].id)
    app.reload()
    board.move(d.id, to: phases[1].id, before: nil)
    #expect(board.pendingMove != nil)
    board.cancelMove()
    #expect(board.pendingMove == nil)
    #expect(try app.store.task(id: d.id).phaseId == phases[0].id)
}

@MainActor
@Test func create_selects_new_task_at_column_end() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    _ = try newTask(app, "A", phase: phases[0].id)
    app.reload()
    let created = try #require(board.create(title: "  Nueva  ", in: phases[0].id))
    #expect(created.title == "Nueva")
    #expect(board.selection == created.id)
    #expect(board.tasks(in: phases[0].id).last?.id == created.id)
}

@MainActor
@Test func empty_title_creates_nothing() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let label = app.undoLabel
    #expect(board.create(title: "", in: phases[0].id) == nil)
    #expect(board.create(title: "   ", in: phases[0].id) == nil)
    #expect(board.tasks(in: phases[0].id).isEmpty)
    #expect(app.undoLabel == label)
    #expect(app.alert == nil)
    #expect(board.selection == nil)
}

@MainActor
@Test func archive_with_dependents_asks() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    _ = try app.store.addDependency(taskId: b.id, new: .task(taskId: a.id))
    app.reload()
    board.archive(a.id)
    let pending = try #require(board.pendingArchive)
    #expect(pending.taskId == a.id)
    #expect(pending.dependents == ["\(b.displayId) B"])
    #expect(b.displayId == "GEN-2")
    #expect(board.tasks(in: phases[0].id).count == 2)
    #expect(app.alert == nil)
    board.confirmArchive()
    #expect(board.pendingArchive == nil)
    #expect(board.tasks(in: phases[0].id).map(\.id) == [b.id])

    board.archive(b.id)
    #expect(board.pendingArchive == nil)
    #expect(board.tasks(in: phases[0].id).isEmpty)
}

@MainActor
@Test func arrow_selection_moves_across_columns() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    let c = try newTask(app, "C", phase: phases[0].id)
    let d = try newTask(app, "D", phase: phases[1].id)
    app.reload()
    board.select(.down)
    #expect(board.selection == a.id)
    board.select(.down)
    board.select(.down)
    #expect(board.selection == c.id)
    board.select(.down)
    #expect(board.selection == c.id)
    board.select(.right)
    #expect(board.selection == d.id)
    board.select(.left)
    #expect(board.selection == b.id || board.selection == a.id)
    board.select(.up)
    board.select(.up)
    #expect(board.selection == a.id)
    board.select(.left)
    #expect(board.selection == a.id)
    board.select(.right)
    #expect(board.selection == d.id)
    board.select(.right)
    #expect(board.selection == d.id)
    board.select(.up)
    #expect(board.selection == d.id)
}

@MainActor
@Test func shift_and_reorder_move_the_selection() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    app.reload()
    board.select(.down)
    board.reorder(1)
    #expect(board.tasks(in: phases[0].id).map(\.id) == [b.id, a.id])
    board.reorder(-1)
    #expect(board.tasks(in: phases[0].id).map(\.id) == [a.id, b.id])
    board.shiftPhase(1)
    #expect(try app.store.task(id: a.id).phaseId == phases[1].id)
    #expect(board.selection == a.id)
}

@MainActor
@Test func reload_keeps_selection_and_drops_vanished() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    app.reload()
    board.select(.down)
    app.reload()
    #expect(board.selection == a.id)
    app.perform { _ = try $0.archiveTask(id: a.id, force: false) }
    #expect(board.selection == nil)
}

@MainActor
@Test func hidden_phase_tasks_are_not_on_the_board() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try #require(board.create(title: "A", in: phases[1].id))
    #expect(board.selection == a.id)
    sql(dir, "UPDATE phases SET hidden = 1 WHERE id = '\(phases[1].id)'", app)
    #expect(board.tasks(in: phases[1].id).isEmpty)
    #expect(board.selection == nil)
    board.select(.down)
    #expect(board.selection == nil)
}

@MainActor
@Test func select_by_id_picks_a_visible_task_only() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[1].id)
    app.reload()
    board.select(taskId: b.id)
    #expect(board.selection == b.id)
    board.select(taskId: "missing")
    #expect(board.selection == b.id)
    board.select(taskId: a.id)
    #expect(board.selection == a.id)
}

@Test func initials_use_the_first_two_words() {
    #expect(PersonInitials.of("Ana García") == "AG")
    #expect(PersonInitials.of("  maría   del mar ") == "MD")
    #expect(PersonInitials.of("Zoe") == "Z")
    #expect(PersonInitials.of("") == "")
}

@MainActor
@Test func own_move_updates_board_without_full_reload() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    let c = try newTask(app, "C", phase: phases[1].id)
    app.reload()
    let loads = board.loadCount
    board.move(b.id, to: phases[1].id, before: c.id)
    #expect(board.tasks(in: phases[0].id).map(\.id) == [a.id])
    #expect(board.tasks(in: phases[1].id).map(\.id) == [b.id, c.id])
    board.move(a.id, to: phases[0].id, before: nil)   // same column: no write at all
    board.move(c.id, to: phases[0].id, before: a.id)
    #expect(board.tasks(in: phases[0].id).map(\.id) == [c.id, a.id])
    #expect(board.loadCount == loads)
    // The patched board is what a full read would show.
    let patched = board.phases.map { board.tasks(in: $0.id).map(\.id) }
    board.load()
    #expect(board.phases.map { board.tasks(in: $0.id).map(\.id) } == patched)
    let stored = try app.store.task(id: b.id).sort
    #expect(board.tasks(in: phases[1].id).first { $0.id == b.id }?.sort == stored)
}

@MainActor
@Test func external_change_after_own_move_still_reloads() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    app.reload()
    board.move(a.id, to: phases[1].id, before: nil)
    let loads = board.loadCount
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.setTaskTitle(id: b.id, title: "Agent title")
    app.refreshIfChanged()
    #expect(board.loadCount == loads + 1)
    #expect(board.tasks(in: phases[0].id).first?.title == "Agent title")
    // An external write that lands during our own move is not hidden by the skip.
    let c = try other.createTask(scope: nil, title: "C", phaseId: phases[0].id, description: "")
    board.move(a.id, to: phases[0].id, before: nil)
    #expect(board.tasks(in: phases[0].id).map(\.id).contains(c.id))
}

@MainActor
@Test func move_into_or_out_of_done_phase_reloads_fully() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let done = try #require(phases.first { $0.done })
    let a = try newTask(app, "A", phase: phases[0].id)
    app.reload()
    var loads = board.loadCount
    board.move(a.id, to: done.id, before: nil)
    #expect(board.loadCount == loads + 1)
    #expect(board.tasks(in: done.id).map(\.id) == [a.id])
    loads = board.loadCount
    board.move(a.id, to: phases[0].id, before: nil)
    #expect(board.loadCount == loads + 1)
}

@MainActor
@Test func create_archive_and_undo_still_reload_fully() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    app.reload()
    board.move(a.id, to: phases[1].id, before: nil)
    var loads = board.loadCount
    app.undo()
    #expect(board.loadCount == loads + 1)
    #expect(board.tasks(in: phases[0].id).map(\.id) == [a.id, b.id])
    #expect(board.tasks(in: phases[1].id).isEmpty)
    loads = board.loadCount
    board.create(title: "N", in: phases[0].id)
    board.archive(b.id)
    #expect(board.loadCount == loads + 2)
}

@MainActor
@Test func confirmed_forced_move_is_patched_too() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    sql(dir, "UPDATE phases SET rules = '{\"wip_limit\":1}' WHERE id = '\(phases[1].id)'", app)
    _ = try newTask(app, "B", phase: phases[1].id)
    app.reload()
    board.move(a.id, to: phases[1].id, before: nil)
    _ = try #require(board.pendingMove)
    let loads = board.loadCount
    board.confirmMove()
    #expect(board.tasks(in: phases[1].id).map(\.title) == ["B", "A"])
    #expect(board.loadCount == loads)
}

// MARK: Pending dependencies when completing

/// A (phase 0) depends on B (phase 1, open). Returns the label the core gives the dependency.
@MainActor
private func dependent(_ app: AppModel, _ phases: [PhaseRecord]) throws -> (TaskRecord, TaskRecord, String) {
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[1].id)
    _ = try app.store.addDependency(taskId: a.id, new: .task(taskId: b.id))
    app.reload()
    let label = try #require(app.store.dependencies(taskId: a.id).first).label
    return (a, b, label)
}

@MainActor
@Test func moving_to_done_with_pending_dependency_asks() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let (a, _, label) = try dependent(app, phases)
    board.move(a.id, to: phases[2].id, before: nil)
    #expect(board.pendingMove?.kind == .dependencies([label]))
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
    #expect(app.alert == nil)
}

@MainActor
@Test func no_warning_between_done_phases() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    sql(dir, "UPDATE phases SET done = 1 WHERE id = '\(phases[1].id)'", app)
    let a = try newTask(app, "A", phase: phases[1].id)
    let b = try newTask(app, "B", phase: phases[0].id)
    _ = try app.store.addDependency(taskId: a.id, new: .task(taskId: b.id))
    app.reload()
    board.move(a.id, to: phases[2].id, before: nil)
    #expect(board.pendingMove == nil)
    #expect(try app.store.task(id: a.id).phaseId == phases[2].id)
}

@MainActor
@Test func no_warning_without_pending() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let a = try newTask(app, "A", phase: phases[0].id)
    let b = try newTask(app, "B", phase: phases[2].id)
    _ = try app.store.addDependency(taskId: a.id, new: .task(taskId: b.id))
    app.reload()
    board.move(a.id, to: phases[2].id, before: nil)
    #expect(board.pendingMove == nil)
    #expect(try app.store.task(id: a.id).phaseId == phases[2].id)
}

@MainActor
@Test func rule_phase_shows_only_rule_alert() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let (a, _, _) = try dependent(app, phases)
    sql(dir, "UPDATE phases SET rules = '{\"block_pending_deps\":true}' WHERE id = '\(phases[2].id)'", app)
    board.move(a.id, to: phases[2].id, before: nil)
    #expect(board.pendingMove?.kind == .rule)
}

@MainActor
@Test func confirming_dependency_warning_still_checks_rules() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let (a, _, _) = try dependent(app, phases)
    _ = try newTask(app, "C", phase: phases[2].id)
    sql(dir, "UPDATE phases SET rules = '{\"wip_limit\":1}' WHERE id = '\(phases[2].id)'", app)
    board.move(a.id, to: phases[2].id, before: nil)
    #expect(board.pendingMove?.kind != .rule)
    board.confirmMove()
    #expect(board.pendingMove?.kind == .rule)
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
}

@MainActor
@Test func confirming_dependency_warning_moves_once() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let (a, _, _) = try dependent(app, phases)
    board.move(a.id, to: phases[2].id, before: nil)
    board.confirmMove()
    #expect(board.pendingMove == nil)
    #expect(try app.store.task(id: a.id).phaseId == phases[2].id)
    app.undo()
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
}

/// The alert's dismissal runs after its button: it must cancel only the move it was showing,
/// so "Complete anyway" landing on a full WIP limit still leaves the rule alert to show.
@MainActor
@Test func dismissing_a_shown_move_keeps_the_rule_move_that_followed() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, board, phases) = try general(dir)
    let (a, _, _) = try dependent(app, phases)
    _ = try newTask(app, "C", phase: phases[2].id)
    sql(dir, "UPDATE phases SET rules = '{\"wip_limit\":1}' WHERE id = '\(phases[2].id)'", app)
    board.move(a.id, to: phases[2].id, before: nil)
    let shown = try #require(board.pendingMove)
    // As the alert runs it: the dismissal, then the deferred confirm, then a late dismissal.
    board.cancelMove(shown)
    #expect(board.pendingMove == nil)
    board.confirmMove(shown)
    #expect(board.pendingMove?.kind == .rule)
    board.cancelMove(shown)
    #expect(board.pendingMove?.kind == .rule)
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
}

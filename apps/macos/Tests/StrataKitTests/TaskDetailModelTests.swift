import Foundation
import SQLite3
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-detail-\(UUID().uuidString)")
}

@MainActor
private func setup(_ dir: URL) throws -> (AppModel, [PhaseRecord], TaskRecord) {
    let app = try AppModel(dataDir: dir)
    let phases = try app.store.phases(scope: nil)
    let task = try app.store.createTask(scope: nil, title: "Alpha", phaseId: phases[0].id, description: "First")
    app.reload()
    return (app, phases, task)
}

@MainActor
@Test func loads_task_children_and_history() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, phases, task) = try setup(dir)
    let other = try app.store.createTask(scope: nil, title: "Beta", phaseId: phases[0].id, description: "")
    _ = try app.store.addChecklistItem(taskId: task.id, text: "Step")
    _ = try app.store.addDependency(taskId: task.id, new: .task(taskId: other.id))
    _ = try app.store.moveTask(id: task.id, phaseId: phases[1].id, before: nil, force: false)
    app.reload()
    let model = TaskDetailModel(app: app, taskId: task.id)
    #expect(model.task?.title == "Alpha")
    #expect(!model.isReadOnly)
    #expect(model.phases.map(\.id) == phases.map(\.id))
    #expect(model.checklist.map(\.text) == ["Step"])
    #expect(model.dependencies.count == 1)
    #expect(!model.history.isEmpty)
    #expect(model.history.contains { $0.text.contains(phases[1].name) })
    #expect(!model.history.contains { $0.text.contains(task.id) })
    // follows reloads
    _ = try app.store.setTaskTitle(id: task.id, title: "Alpha 2")
    app.reload()
    #expect(model.task?.title == "Alpha 2")
    // gone
    _ = try app.store.archiveTask(id: task.id, force: true)
    try app.store.deleteTaskPermanently(id: task.id)
    app.reload()
    #expect(model.task == nil)
}

@MainActor
@Test func editing_field_is_not_overwritten_by_reload() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _, task) = try setup(dir)
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.beginEditing(.description)
    #expect(model.editingField == .description)
    model.draft = "my draft"
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.setTaskDescription(id: task.id, text: "agent text")
    _ = try other.setTaskTitle(id: task.id, title: "Agent title")
    app.reload()
    #expect(model.task?.title == "Agent title")
    #expect(model.draft == "my draft")
    #expect(model.task?.descriptionMd == "First")
    model.commit(.description, text: model.draft)
    #expect(model.editingField == nil)
    #expect(model.task?.descriptionMd == "my draft")
}

@MainActor
@Test func commit_writes_once() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _, task) = try setup(dir)
    let model = TaskDetailModel(app: app, taskId: task.id)
    let before = app.undoLabel
    model.commit(.title, text: "Alpha")
    model.commit(.description, text: "First")
    #expect(app.undoLabel == before)
    model.commit(.title, text: "  ")
    #expect(model.task?.title == "Alpha")
    #expect(app.undoLabel == before)
    model.commit(.title, text: "Gamma")
    #expect(model.task?.title == "Gamma")
    #expect(app.undoLabel != before)
    let after = app.undoLabel
    model.commit(.title, text: "Gamma")
    #expect(app.undoLabel == after)
    app.undo()
    #expect(model.task?.title == "Alpha")
}

@MainActor
@Test func create_label_picks_unused_color() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _, task) = try setup(dir)
    let model = TaskDetailModel(app: app, taskId: task.id)
    let first = model.createLabel(named: "Bug")
    #expect(first?.color == AutoColor.palette[0])
    let second = model.createLabel(named: "Docs")
    #expect(second?.color == AutoColor.palette[1])
    #expect(model.labels.map(\.name).contains("Docs"))
    #expect(model.createLabel(named: "   ") == nil)
    let person = model.createPerson(named: "Ana")
    #expect(person?.name == "Ana")
    #expect(model.people.contains { $0.id == person?.id })
    model.setLabels([first!.id, second!.id])
    model.setAssignee(person?.id)
    #expect(model.task?.labelIds == [first!.id, second!.id])
    #expect(model.task?.assigneeId == person?.id)
}

@MainActor
@Test func dependency_kinds() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, phases, task) = try setup(dir)
    let target = try app.store.createTask(scope: nil, title: "Target", phaseId: phases[0].id, description: "")
    let person = try app.store.createPerson(name: "Ana", color: "#E5484D")
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.addDependency(.task(taskId: target.id))
    model.addDependency(.person(personId: person.id, note: "review"))
    model.addDependency(.external(text: "Vendor"))
    #expect(model.dependencies.count == 3)
    let byKind = Dictionary(uniqueKeysWithValues: model.dependencies.map { ($0.kind, $0) })
    #expect(byKind[.task]?.resolved == false)
    model.setDependencyResolved(byKind[.external]!.id, true)
    model.setDependencyResolved(byKind[.person]!.id, true)
    #expect(model.dependencies.filter(\.resolved).count == 2)
    model.removeDependency(byKind[.person]!.id)
    #expect(model.dependencies.count == 2)
    let done = phases.first { $0.done }!
    _ = try app.store.moveTask(id: target.id, phaseId: done.id, before: nil, force: true)
    app.reload()
    #expect(model.dependencies.first { $0.kind == .task }?.resolved == true)
    // history names the target task
    #expect(model.history.contains { $0.text.contains(target.title) })
}

@MainActor
@Test func cycle_is_reported_in_words() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, phases, a) = try setup(dir)
    let b = try app.store.createTask(scope: nil, title: "Beta", phaseId: phases[0].id, description: "")
    let modelA = TaskDetailModel(app: app, taskId: a.id)
    let modelB = TaskDetailModel(app: app, taskId: b.id)
    modelA.addDependency(.task(taskId: b.id))
    #expect(app.alert == nil)
    modelB.addDependency(.task(taskId: a.id))
    #expect(app.alert?.message == ErrorText.message(StrataError.DependencyCycle))
    #expect(modelB.dependencies.isEmpty)
}

@MainActor
@Test func archived_task_is_read_only() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _, task) = try setup(dir)
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.archive()
    #expect(model.isReadOnly)
    let label = app.undoLabel
    model.commit(.title, text: "Nope")
    model.setPriority(3)
    model.setPinned(true)
    model.addChecklistItem("x")
    model.addDependency(.external(text: "x"))
    #expect(model.task?.title == "Alpha")
    #expect(model.task?.priority == 0)
    #expect(model.checklist.isEmpty && model.dependencies.isEmpty)
    #expect(app.undoLabel == label)
    model.restore()
    #expect(!model.isReadOnly)
    model.archive()
    model.deletePermanently()
    #expect(model.task == nil)
}

@MainActor
@Test func archive_with_dependents_asks_first() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, phases, task) = try setup(dir)
    let dependent = try app.store.createTask(scope: nil, title: "Dep", phaseId: phases[0].id, description: "")
    _ = try app.store.addDependency(taskId: dependent.id, new: .task(taskId: task.id))
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.archive()
    #expect(model.pendingArchive?.isEmpty == false)
    #expect(!model.isReadOnly)
    model.confirmArchive()
    #expect(model.pendingArchive == nil)
    #expect(model.isReadOnly)
}

@MainActor
@Test func phase_rule_asks_before_forcing() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, phases, task) = try setup(dir)
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.setPhase(phases[1].id)
    #expect(model.task?.phaseId == phases[1].id)
    model.setPhase(phases[1].id)
    #expect(model.pendingMove == nil)
    // a WIP limit of 1 on the third phase: the second task is refused until forced
    let other = try app.store.createTask(scope: nil, title: "Other", phaseId: phases[2].id, description: "")
    _ = other
    var db: OpaquePointer?
    #expect(sqlite3_open(dir.appendingPathComponent("strata.db").path, &db) == SQLITE_OK)
    #expect(sqlite3_exec(db, "UPDATE phases SET rules = '{\"wip_limit\":1}' WHERE id = '\(phases[2].id)'", nil, nil, nil) == SQLITE_OK)
    sqlite3_close(db)
    app.reload()
    model.setPhase(phases[2].id)
    #expect(model.pendingMove?.phaseId == phases[2].id)
    #expect(model.task?.phaseId == phases[1].id)
    model.cancelMove()
    #expect(model.pendingMove == nil)
    model.setPhase(phases[2].id)
    model.confirmMove()
    #expect(model.pendingMove == nil)
    #expect(model.task?.phaseId == phases[2].id)
}

@MainActor
@Test func detail_moving_to_done_with_pending_dependency_asks() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, phases, task) = try setup(dir)
    let other = try app.store.createTask(scope: nil, title: "Beta", phaseId: phases[1].id, description: "")
    _ = try app.store.addDependency(taskId: task.id, new: .task(taskId: other.id))
    app.reload()
    let label = try #require(app.store.dependencies(taskId: task.id).first).label
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.setPhase(phases[2].id)
    #expect(model.pendingMove?.kind == .dependencies([label]))
    #expect(model.task?.phaseId == phases[0].id)
    model.confirmMove()
    #expect(model.pendingMove == nil)
    #expect(model.task?.phaseId == phases[2].id)
}

@MainActor
@Test func checklist_operations() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _, task) = try setup(dir)
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.addChecklistItem("one")
    model.addChecklistItem("two")
    model.addChecklistItem("  ")
    #expect(model.checklist.map(\.text) == ["one", "two"])
    let two = model.checklist[1].id
    model.moveChecklistItem(two, to: 0)
    #expect(model.checklist.map(\.text) == ["two", "one"])
    model.setChecklistDone(two, true)
    #expect(model.checklist[0].done)
    model.commit(.checklist(two), text: "deux")
    #expect(model.checklist[0].text == "deux")
    model.removeChecklistItem(two)
    #expect(model.checklist.map(\.text) == ["one"])
}

@MainActor
@Test func move_to_general_and_back() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _, task) = try setup(dir)
    let project = try app.store.createProject(
        collectionId: try app.store.createCollection(name: "C", symbol: "folder", color: "#0090FF").id,
        name: "P", key: "PP", symbol: "folder")
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.moveToScope(project.id, phaseId: nil)
    #expect(model.task?.scope == project.id)
    #expect(model.phases.map(\.id) == (try app.store.phases(scope: project.id)).map(\.id))
    model.moveToScope(nil, phaseId: nil)
    #expect(model.task?.scope == nil)
    #expect(model.phases.map(\.id) == (try app.store.phases(scope: nil)).map(\.id))
}

@MainActor
@Test func history_names_phases_after_scope_move() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _, task) = try setup(dir)
    let project = try app.store.createProject(
        collectionId: try app.store.createCollection(name: "C", symbol: "folder", color: "#0090FF").id,
        name: "P", key: "PP", symbol: "folder")
    let projectPhases = try app.store.phases(scope: project.id).sorted { $0.sort < $1.sort }
    let label = try app.store.createLabel(scope: project.id, name: "ProjLabel", color: "#E5484D")
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.moveToScope(project.id, phaseId: projectPhases[0].id)
    model.setPhase(projectPhases[1].id)
    model.setLabels([label.id])
    model.moveToScope(nil, phaseId: nil)
    #expect(model.task?.scope == nil)
    let text = model.history.map(\.text).joined(separator: "\n")
    #expect(text.contains(projectPhases[1].name))
    #expect(text.contains("ProjLabel"))
    #expect(!text.contains(projectPhases[1].id))
    #expect(!text.contains(label.id))
}

/// The panel shows `history` as is, so the model must hold it newest first.
@MainActor
@Test func history_is_newest_first() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, phases, task) = try setup(dir)
    _ = try app.store.moveTask(id: task.id, phaseId: phases[1].id, before: nil, force: false)
    app.reload()
    let model = TaskDetailModel(app: app, taskId: task.id)
    #expect(model.history.count >= 2)
    #expect(model.history.last?.text == "Created")
    #expect(model.history.first?.text != "Created")
    #expect(model.history.map(\.date) == model.history.map(\.date).sorted(by: >))
}

@Test func display_ids_sort_by_key_then_number() {
    let ids = ["AA-10", "AA-2", "BB-1", "AA-1", "AA-11"]
    #expect(ids.sorted(by: DisplayId.precedes) == ["AA-1", "AA-2", "AA-10", "AA-11", "BB-1"])
}

@MainActor
@Test func setting_start_after_due_moves_due() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _, task) = try setup(dir)
    _ = try app.store.setTaskDates(id: task.id, start: nil, due: "2026-12-10")
    app.reload()
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.setStart("2026-12-15")
    #expect(model.task?.startDate == "2026-12-15")
    #expect(model.task?.dueDate == "2026-12-15")
    app.undo()
    #expect(model.task?.startDate == nil)
    #expect(model.task?.dueDate == "2026-12-10")
}

@MainActor
@Test func detail_dismissing_a_shown_move_keeps_the_rule_move_that_followed() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, phases, task) = try setup(dir)
    let other = try app.store.createTask(scope: nil, title: "Beta", phaseId: phases[1].id, description: "")
    _ = try app.store.createTask(scope: nil, title: "Gamma", phaseId: phases[2].id, description: "")
    _ = try app.store.addDependency(taskId: task.id, new: .task(taskId: other.id))
    var db: OpaquePointer?
    #expect(sqlite3_open(dir.appendingPathComponent("strata.db").path, &db) == SQLITE_OK)
    #expect(sqlite3_exec(db, "UPDATE phases SET rules = '{\"wip_limit\":1}' WHERE id = '\(phases[2].id)'", nil, nil, nil) == SQLITE_OK)
    sqlite3_close(db)
    app.reload()
    let model = TaskDetailModel(app: app, taskId: task.id)
    model.setPhase(phases[2].id)
    let shown = try #require(model.pendingMove)
    model.cancelMove(shown)
    #expect(model.pendingMove == nil)
    model.confirmMove(shown)
    #expect(model.pendingMove?.kind == .rule)
    model.cancelMove(shown)
    #expect(model.pendingMove?.kind == .rule)
    #expect(model.task?.phaseId == phases[0].id)
}

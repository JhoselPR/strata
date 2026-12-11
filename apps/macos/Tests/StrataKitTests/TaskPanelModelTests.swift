import Foundation
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-panel-\(UUID().uuidString)")
}

@MainActor
private func setup(_ dir: URL, count: Int = 3) throws -> (AppModel, [TaskRecord]) {
    let app = try AppModel(dataDir: dir)
    let phase = try app.store.phases(scope: nil)[0]
    var tasks: [TaskRecord] = []
    for i in 0..<count {
        tasks.append(try app.store.createTask(scope: nil, title: "T\(i)", phaseId: phase.id, description: ""))
    }
    app.reload()
    return (app, tasks)
}

@MainActor
@Test func open_next_previous_stay_in_list() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let ids = tasks.map(\.id)
    let panel = TaskPanelModel(app: app)
    #expect(panel.openTaskId == nil)
    panel.open(ids[0], siblings: ids)
    #expect(panel.openTaskId == ids[0])
    #expect(panel.detail?.task?.title == "T0")
    panel.showPrevious()
    #expect(panel.openTaskId == ids[0])
    panel.showNext()
    #expect(panel.openTaskId == ids[1])
    #expect(panel.detail?.task?.title == "T1")
    panel.showNext()
    panel.showNext()
    #expect(panel.openTaskId == ids[2])
    panel.showPrevious()
    #expect(panel.openTaskId == ids[1])
    panel.close()
    #expect(panel.openTaskId == nil)
    #expect(panel.detail == nil)
    #expect(!panel.fullScreen)
}

@MainActor
@Test func panel_closes_when_task_vanishes() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let panel = TaskPanelModel(app: app)
    panel.open(tasks[0].id, siblings: tasks.map(\.id))
    // Archived tasks stay open (read-only).
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.archiveTask(id: tasks[0].id, force: true)
    app.reload()
    #expect(panel.openTaskId == tasks[0].id)
    #expect(panel.detail?.isReadOnly == true)
    // Deleted for good: the panel closes.
    try other.deleteTaskPermanently(id: tasks[0].id)
    app.reload()
    #expect(panel.openTaskId == nil)
    #expect(panel.detail == nil)
}

@MainActor
@Test func full_screen_toggle_keeps_task() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let panel = TaskPanelModel(app: app)
    panel.toggleFullScreen()
    #expect(!panel.fullScreen) // nothing open
    panel.open(tasks[1].id, siblings: tasks.map(\.id))
    panel.toggleFullScreen()
    #expect(panel.fullScreen)
    #expect(panel.openTaskId == tasks[1].id)
    panel.toggleFullScreen()
    #expect(!panel.fullScreen)
    #expect(panel.openTaskId == tasks[1].id)
    panel.toggleFullScreen()
    panel.close()
    #expect(!panel.fullScreen)
}

@MainActor
@Test func beginning_another_field_commits_the_one_being_edited() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let detail = TaskDetailModel(app: app, taskId: tasks[0].id)
    detail.beginEditing(.title)
    detail.draft = "Renamed"
    detail.beginEditing(.description)
    #expect(detail.editingField == .description)
    #expect(try app.store.task(id: tasks[0].id).title == "Renamed")
    #expect(detail.draft == "")
}

@Test func checklist_target_stays_inside_the_list() {
    #expect(ChecklistOrder.target(index: 0, count: 3, delta: -1) == nil)
    #expect(ChecklistOrder.target(index: 2, count: 3, delta: 1) == nil)
    #expect(ChecklistOrder.target(index: 1, count: 3, delta: -1) == 0)
    #expect(ChecklistOrder.target(index: 1, count: 3, delta: 1) == 2)
}

@MainActor
@Test func close_commits_field_being_edited() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let panel = TaskPanelModel(app: app)
    panel.open(tasks[0].id, siblings: tasks.map(\.id))
    panel.detail?.beginEditing(.title)
    panel.detail?.draft = "Nuevo"
    panel.close()
    #expect(try app.store.task(id: tasks[0].id).title == "Nuevo")
}

@MainActor
@Test func opening_another_task_commits_field_being_edited() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let panel = TaskPanelModel(app: app)
    let ids = tasks.map(\.id)
    panel.open(ids[0], siblings: ids)
    panel.detail?.beginEditing(.title)
    panel.detail?.draft = "Nuevo"
    panel.open(ids[1], siblings: ids)
    #expect(try app.store.task(id: ids[0]).title == "Nuevo")
    #expect(panel.openCount == 2)
}

@Test func outside_click_closes_only_when_clean() {
    let panel = CGRect(x: 100, y: 0, width: 200, height: 400)
    // Screen points sit 1000 points away from the window's, as a window placed on screen would.
    func close(down: CGPoint = CGPoint(x: 10, y: 10), up: CGPoint = CGPoint(x: 12, y: 10),
               windowMoved: CGFloat = 0, before: Int = 1, now: Int = 1, blocked: Bool = false) -> Bool {
        OutsideClick.shouldClose(down: down, up: up, panel: panel,
                                 downOnScreen: CGPoint(x: down.x + 1000, y: down.y + 1000),
                                 upOnScreen: CGPoint(x: up.x + 1000 + windowMoved, y: up.y + 1000),
                                 openCountAtDown: before, openCountNow: now, blocked: blocked)
    }
    #expect(close())
    #expect(!close(down: CGPoint(x: 150, y: 10)))
    #expect(!close(up: CGPoint(x: 150, y: 10)))
    #expect(!close(up: CGPoint(x: 40, y: 10)))   // a drag
    // Dragging the window by its top strip: the same point in the window, far apart on screen.
    #expect(!close(up: CGPoint(x: 10, y: 10), windowMoved: 60))
    #expect(!close(now: 2))                       // a card opened
    #expect(!close(blocked: true))                // popover open / not key
}

// MARK: - New-task draft

@MainActor
@Test func draft_writes_nothing_until_titled() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let phase = try app.store.phases(scope: nil)[0]
    let panel = TaskPanelModel(app: app)
    panel.openDraft(scope: nil, phaseId: phase.id)
    #expect(panel.newTask == TaskDraft(scope: nil, phaseId: phase.id))
    #expect(panel.openTaskId == nil)
    #expect(panel.isOpen)
    panel.newTaskTitle = "   "
    #expect(panel.commitDraft() == nil)
    #expect(try app.store.listTasks(scope: nil, everywhere: false, pinnedOnly: false).count == tasks.count)
    #expect(panel.newTask != nil)
}

@MainActor
@Test func commit_draft_creates_task_in_phase() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let phase = try app.store.phases(scope: nil)[1]
    let panel = TaskPanelModel(app: app)
    panel.openDraft(scope: nil, phaseId: phase.id)
    panel.newTaskTitle = "  Comprar pan "
    let id = try #require(panel.commitDraft())
    let task = try app.store.task(id: id)
    #expect(task.title == "Comprar pan")
    #expect(task.phaseId == phase.id)
    #expect(task.scope == nil)
    #expect(panel.openTaskId == id)
    #expect(panel.detail?.task?.id == id)
    #expect(panel.newTask == nil)
    #expect(panel.newTaskTitle == "")
    // One undo step removes it.
    app.undo()
    #expect(throws: StrataError.self) { try app.store.task(id: id) }
    #expect(try app.store.listTasks(scope: nil, everywhere: false, pinnedOnly: false).count == tasks.count)
}

@MainActor
@Test func close_creates_draft_with_title() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let phase = try app.store.phases(scope: nil)[0]
    let panel = TaskPanelModel(app: app)
    panel.openDraft(scope: nil, phaseId: phase.id)
    panel.newTaskTitle = "X"
    panel.close()
    let all = try app.store.listTasks(scope: nil, everywhere: false, pinnedOnly: false)
    #expect(all.count == tasks.count + 1)
    #expect(all.contains { $0.title == "X" && $0.phaseId == phase.id })
    #expect(!panel.isOpen)
    #expect(panel.openTaskId == nil)
    #expect(panel.newTask == nil)
}

@MainActor
@Test func close_discards_blank_draft() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _) = try setup(dir, count: 0)
    let phase = try app.store.phases(scope: nil)[0]
    let label = app.undoLabel
    let panel = TaskPanelModel(app: app)
    panel.openDraft(scope: nil, phaseId: phase.id)
    panel.newTaskTitle = "   "
    panel.close()
    #expect(try app.store.listTasks(scope: nil, everywhere: false, pinnedOnly: false).isEmpty)
    #expect(try app.store.undoLabel() == label)
    #expect(!panel.isOpen)
    #expect(panel.newTask == nil)
    #expect(panel.newTaskTitle == "")
}

@MainActor
@Test func opening_task_over_draft_keeps_titled_draft() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let phase = try app.store.phases(scope: nil)[0]
    let panel = TaskPanelModel(app: app)
    panel.openDraft(scope: nil, phaseId: phase.id)
    panel.newTaskTitle = "Borrador"
    panel.open(tasks[2].id, siblings: tasks.map(\.id))
    #expect(panel.openTaskId == tasks[2].id)
    #expect(panel.newTask == nil)
    let all = try app.store.listTasks(scope: nil, everywhere: false, pinnedOnly: false)
    #expect(all.contains { $0.title == "Borrador" })
    // ↑/↓ walk the list just opened, not the draft's.
    panel.showPrevious()
    #expect(panel.openTaskId == tasks[1].id)
}

@MainActor
@Test func opening_a_draft_bumps_open_count() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, _) = try setup(dir, count: 0)
    let phase = try app.store.phases(scope: nil)[0]
    let panel = TaskPanelModel(app: app)
    let before = panel.openCount
    panel.openDraft(scope: nil, phaseId: phase.id)
    // The click on "+" must not read as a click on nothing, or the monitor closes the draft.
    #expect(panel.openCount > before)
    // The draft turning into its task is not a click opening something: a click outside
    // that took the focus (and so created the task) still closes the panel.
    let afterDraft = panel.openCount
    panel.newTaskTitle = "Nueva"
    #expect(panel.commitDraft() != nil)
    #expect(panel.openCount == afterDraft)
}

@MainActor
@Test func failed_create_keeps_draft_and_its_title() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let phase = try app.store.phases(scope: nil)[0]
    let panel = TaskPanelModel(app: app)
    // An unknown phase makes the write fail.
    panel.openDraft(scope: nil, phaseId: "no-such-phase")
    panel.newTaskTitle = "Keep me"
    panel.close()
    #expect(panel.newTask == TaskDraft(scope: nil, phaseId: "no-such-phase"))
    #expect(panel.newTaskTitle == "Keep me")
    #expect(panel.isOpen)
    #expect(app.alert != nil)
    panel.open(tasks[0].id, siblings: tasks.map(\.id))
    #expect(panel.openTaskId == nil)
    #expect(panel.newTaskTitle == "Keep me")
    panel.openDraft(scope: nil, phaseId: phase.id)
    #expect(panel.newTask?.phaseId == "no-such-phase")
    #expect(panel.newTaskTitle == "Keep me")
    #expect(try app.store.listTasks(scope: nil, everywhere: false, pinnedOnly: false).count == tasks.count)
}

/// The details view adds a half-typed checklist item when it disappears, through the model it was
/// showing. After a switch that model is no longer the panel's, and the item must still land on its task.
@MainActor
@Test func a_left_tasks_detail_still_adds_its_checklist_item_to_that_task() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let (app, tasks) = try setup(dir)
    let ids = tasks.map(\.id)
    let panel = TaskPanelModel(app: app)
    panel.open(ids[0], siblings: ids)
    let left = try #require(panel.detail)
    panel.open(ids[1], siblings: ids)
    left.addChecklistItem("Llamar al proveedor")
    #expect(try app.store.checklist(taskId: ids[0]).map(\.text) == ["Llamar al proveedor"])
    #expect(try app.store.checklist(taskId: ids[1]).isEmpty)
    // Closing works the same way: the closed panel's model still writes to its task.
    let shown = try #require(panel.detail)
    panel.close()
    shown.addChecklistItem("Otra")
    #expect(try app.store.checklist(taskId: ids[1]).map(\.text) == ["Otra"])
}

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
    func close(down: CGPoint = CGPoint(x: 10, y: 10), up: CGPoint = CGPoint(x: 12, y: 10),
               before: Int = 1, now: Int = 1, blocked: Bool = false) -> Bool {
        OutsideClick.shouldClose(down: down, up: up, panel: panel,
                                 openCountAtDown: before, openCountNow: now, blocked: blocked)
    }
    #expect(close())
    #expect(!close(down: CGPoint(x: 150, y: 10)))
    #expect(!close(up: CGPoint(x: 150, y: 10)))
    #expect(!close(up: CGPoint(x: 40, y: 10)))   // a drag
    #expect(!close(now: 2))                       // a card opened
    #expect(!close(blocked: true))                // popover open / not key
}

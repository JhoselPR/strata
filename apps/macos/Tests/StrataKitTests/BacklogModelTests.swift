import Foundation
import SQLite3
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-backlog-\(UUID().uuidString)")
}

/// Thursday 2026-12-10, weeks starting on Monday: "this week" ends before 2026-12-14.
private let calendar: Calendar = {
    var c = Calendar(identifier: .gregorian)
    c.timeZone = TimeZone(identifier: "UTC")!
    c.firstWeekday = 2
    return c
}()
private let thursday = calendar.date(from: DateComponents(year: 2026, month: 12, day: 10, hour: 12))!

@MainActor
private func model(_ app: AppModel, pinnedOnly: Bool = false) -> BacklogModel {
    BacklogModel(app: app, pinnedOnly: pinnedOnly, now: { thursday }, calendar: calendar)
}

@MainActor
private func task(_ app: AppModel, _ title: String, scope: String? = nil, phase: Int = 0) throws -> TaskRecord {
    let phases = try app.store.phases(scope: scope).sorted { $0.sort < $1.sort }
    return try app.store.createTask(scope: scope, title: title, phaseId: phases[phase].id, description: "")
}

@MainActor
private func sql(_ dir: URL, _ statement: String, _ app: AppModel) {
    var db: OpaquePointer?
    #expect(sqlite3_open(dir.appendingPathComponent("strata.db").path, &db) == SQLITE_OK)
    #expect(sqlite3_exec(db, statement, nil, nil, nil) == SQLITE_OK)
    sqlite3_close(db)
    app.reload()
}

@MainActor
@Test func groups_by_collection_then_project_with_no_project_last() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let work = try app.store.createCollection(name: "Work", symbol: "tray", color: "#112233")
    let home = try app.store.createCollection(name: "Home", symbol: "tray", color: "#112233")
    let api = try app.store.createProject(collectionId: work.id, name: "API", key: "API", symbol: "folder")
    let web = try app.store.createProject(collectionId: home.id, name: "Web", key: "WEB", symbol: "folder")
    _ = try app.store.createProject(collectionId: home.id, name: "Empty", key: "EMP", symbol: "folder")
    let loose = try task(app, "Loose")
    let a = try task(app, "A", scope: api.id)
    let w = try task(app, "W", scope: web.id)
    app.reload()
    let m = model(app)
    let expectedOrder = app.collections.sorted { $0.sort < $1.sort }.map(\.name)
    #expect(m.grouping == .collection)
    let titles = m.groups.map(\.title)
    #expect(titles.last == "No project")
    #expect(Set(titles) == ["Work › API", "Home › Web", "No project"])
    // Collections follow their own order.
    #expect((titles.firstIndex(of: "Work › API")! < titles.firstIndex(of: "Home › Web")!)
        == (expectedOrder.firstIndex(of: "Work")! < expectedOrder.firstIndex(of: "Home")!))
    #expect(m.groups.first { $0.title == "Work › API" }?.tasks.map(\.id) == [a.id])
    #expect(m.groups.first { $0.title == "Home › Web" }?.tasks.map(\.id) == [w.id])
    #expect(m.groups.last?.tasks.map(\.id) == [loose.id])
    #expect(m.orderedTaskIds.count == 3)
}

@MainActor
@Test func groups_by_due_date() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let phases = try app.store.phases(scope: nil).sorted { $0.sort < $1.sort }
    let doneIndex = try #require(phases.firstIndex { $0.done })
    let late = try task(app, "Late")
    let doneLate = try task(app, "Done late", phase: doneIndex)
    let soon = try task(app, "Soon")
    let today = try task(app, "Today")
    let far = try task(app, "Far")
    let none = try task(app, "None")
    _ = try app.store.setTaskDates(id: late.id, start: nil, due: "2026-12-09")
    _ = try app.store.setTaskDates(id: doneLate.id, start: nil, due: "2026-12-01")
    _ = try app.store.setTaskDates(id: soon.id, start: nil, due: "2026-12-13")
    _ = try app.store.setTaskDates(id: today.id, start: nil, due: "2026-12-10")
    _ = try app.store.setTaskDates(id: far.id, start: nil, due: "2026-12-14")
    app.reload()
    let m = model(app)
    m.grouping = .dueDate
    #expect(m.groups.map(\.title) == ["Overdue", "This week", "Later on", "No date"])
    #expect(m.groups[0].tasks.map(\.id) == [late.id])
    #expect(m.groups[1].tasks.map(\.id) == [today.id, soon.id])
    // A task in a done phase is never overdue.
    #expect(m.groups[2].tasks.map(\.id) == [doneLate.id, far.id])
    #expect(m.groups[3].tasks.map(\.id) == [none.id])
    #expect(m.isOverdue(m.groups[0].tasks[0]) && !m.isOverdue(m.groups[2].tasks[0]))
}

@MainActor
@Test func groups_by_priority() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let low = try task(app, "Low")
    let urgent = try task(app, "Urgent")
    let none = try task(app, "None")
    _ = try app.store.setTaskPriority(id: low.id, priority: 1)
    _ = try app.store.setTaskPriority(id: urgent.id, priority: 4)
    app.reload()
    let m = model(app)
    m.grouping = .priority
    #expect(m.groups.map(\.title) == ["Urgent", "Low", "No priority"])
    #expect(m.groups.map { $0.tasks.map(\.id) } == [[urgent.id], [low.id], [none.id]])
}

@MainActor
@Test func pinned_only_lists_pinned_everywhere() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let c = try app.store.createCollection(name: "Work", symbol: "tray", color: "#112233")
    let p = try app.store.createProject(collectionId: c.id, name: "API", key: "API", symbol: "folder")
    let pinnedLoose = try task(app, "Pinned loose")
    let pinnedProject = try task(app, "Pinned project", scope: p.id)
    _ = try task(app, "Not pinned")
    let archived = try task(app, "Archived pinned")
    _ = try app.store.setTaskPinned(id: pinnedLoose.id, pinned: true)
    _ = try app.store.setTaskPinned(id: pinnedProject.id, pinned: true)
    _ = try app.store.setTaskPinned(id: archived.id, pinned: true)
    _ = try app.store.archiveTask(id: archived.id, force: false)
    app.reload()
    let m = model(app, pinnedOnly: true)
    #expect(Set(m.orderedTaskIds) == [pinnedLoose.id, pinnedProject.id])
    #expect(Set(model(app).orderedTaskIds).count == 3)
}

@MainActor
@Test func phase_chip_change_respects_rules() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let phases = try app.store.phases(scope: nil).sorted { $0.sort < $1.sort }
    let a = try task(app, "A", phase: 0)
    _ = try task(app, "B", phase: 1)
    app.reload()
    sql(dir, "UPDATE phases SET rules = '{\"wip_limit\":1}' WHERE id = '\(phases[1].id)'", app)
    let m = model(app)
    #expect(m.phases(for: a).map(\.id) == phases.filter { !$0.hidden }.map { $0.id })
    m.setPhase(a.id, phaseId: phases[1].id)
    let pending = try #require(m.pendingMove as PendingMove?)
    #expect(pending.taskId == a.id && pending.phaseId == phases[1].id && !pending.message.isEmpty)
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
    m.cancelMove()
    #expect(m.pendingMove == nil)
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
    m.setPhase(a.id, phaseId: phases[1].id)
    m.confirmMove()
    #expect(try app.store.task(id: a.id).phaseId == phases[1].id)
    #expect(m.phase(of: try app.store.task(id: a.id))?.id == phases[1].id)
    // A move that follows no rule goes straight through.
    m.setPhase(a.id, phaseId: phases[2].id)
    #expect(m.pendingMove == nil)
    #expect(try app.store.task(id: a.id).phaseId == phases[2].id)
}

@MainActor
@Test func backlog_moving_to_done_with_pending_dependency_asks() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let phases = try app.store.phases(scope: nil).sorted { $0.sort < $1.sort }
    let a = try task(app, "A", phase: 0)
    let b = try task(app, "B", phase: 1)
    _ = try app.store.addDependency(taskId: a.id, new: .task(taskId: b.id))
    app.reload()
    let label = try #require(app.store.dependencies(taskId: a.id).first).label
    let m = model(app)
    m.setPhase(a.id, phaseId: phases[2].id)
    #expect(m.pendingMove?.kind == .dependencies([label]))
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
    m.confirmMove()
    #expect(m.pendingMove == nil)
    #expect(try app.store.task(id: a.id).phaseId == phases[2].id)
}

@MainActor
@Test func archived_tasks_filter_by_project_and_restore() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let c = try app.store.createCollection(name: "Work", symbol: "tray", color: "#112233")
    let p = try app.store.createProject(collectionId: c.id, name: "API", key: "API", symbol: "folder")
    let inProject = try task(app, "In project", scope: p.id)
    let loose = try task(app, "Loose")
    _ = try app.store.archiveTask(id: inProject.id, force: false)
    _ = try app.store.archiveTask(id: loose.id, force: false)
    app.reload()
    let m = ArchivedTasksModel(app: app)
    #expect(Set(m.tasks.map(\.id)) == [inProject.id, loose.id])
    m.projectFilter = p.id
    #expect(m.tasks.map(\.id) == [inProject.id])
    #expect(m.projectName(of: m.tasks[0]) == "API")
    m.restore(inProject.id)
    #expect(m.tasks.isEmpty)
    #expect(!(try app.store.task(id: inProject.id).archived))
}

@MainActor
@Test func groups_are_cached_until_reload_or_grouping_change() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let t = try task(app, "Late")
    _ = try app.store.setTaskDates(id: t.id, start: nil, due: "2026-12-09")
    app.reload()
    var clockReads = 0
    let m = BacklogModel(app: app, pinnedOnly: false, now: { clockReads += 1; return thursday }, calendar: calendar)
    m.grouping = .dueDate
    let settled = clockReads
    // Reading, and asking about rows, does no new work.
    #expect(m.groups.map(\.title) == ["Overdue"])
    _ = m.groups
    _ = m.orderedTaskIds
    #expect(m.isOverdue(m.groups[0].tasks[0]))
    #expect(clockReads == settled)
    // A grouping change or a reload recomputes.
    m.grouping = .priority
    #expect(m.groups.map(\.title) == ["No priority"])
    let afterGrouping = clockReads
    app.reload()
    #expect(clockReads > afterGrouping)
}

/// The core's `week_bounds` is Monday to Sunday whatever the system calendar says.
@MainActor
@Test func this_week_is_monday_to_sunday_even_with_a_sunday_start_calendar() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    var sunday = calendar
    sunday.firstWeekday = 1
    let sun = try task(app, "Sunday")
    let mon = try task(app, "Monday")
    _ = try app.store.setTaskDates(id: sun.id, start: nil, due: "2026-12-13")
    _ = try app.store.setTaskDates(id: mon.id, start: nil, due: "2026-12-14")
    app.reload()
    let m = BacklogModel(app: app, pinnedOnly: false, now: { thursday }, calendar: sunday)
    m.grouping = .dueDate
    #expect(m.groups.first { $0.title == "This week" }?.tasks.map(\.id) == [sun.id])
    #expect(m.groups.first { $0.title == "Later on" }?.tasks.map(\.id) == [mon.id])
}

@MainActor
@Test func backlog_dismissing_a_shown_move_keeps_the_rule_move_that_followed() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let phases = try app.store.phases(scope: nil).sorted { $0.sort < $1.sort }
    let a = try task(app, "A", phase: 0)
    let b = try task(app, "B", phase: 1)
    _ = try task(app, "C", phase: 2)
    _ = try app.store.addDependency(taskId: a.id, new: .task(taskId: b.id))
    sql(dir, "UPDATE phases SET rules = '{\"wip_limit\":1}' WHERE id = '\(phases[2].id)'", app)
    let m = model(app)
    m.setPhase(a.id, phaseId: phases[2].id)
    let shown = try #require(m.pendingMove)
    m.cancelMove(shown)
    #expect(m.pendingMove == nil)
    m.confirmMove(shown)
    #expect(m.pendingMove?.kind == .rule)
    m.cancelMove(shown)
    #expect(m.pendingMove?.kind == .rule)
    #expect(try app.store.task(id: a.id).phaseId == phases[0].id)
}

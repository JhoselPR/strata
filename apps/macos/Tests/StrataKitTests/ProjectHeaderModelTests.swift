import Foundation
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-header-\(UUID().uuidString)")
}

private func record(description: String = "", links: [LinkRecord] = []) -> ProjectRecord {
    ProjectRecord(
        id: "p1", collectionId: "c1", name: "Strata", key: "CX", symbol: "hammer",
        pinned: false, archived: false, descriptionMd: description, links: links, facts: []
    )
}

@Test func header_lines() {
    let summary = SummaryRecord(
        open: 3, dueThisWeek: 1, nextTask: NextTaskRecord(displayId: "CX-4", title: "Pintar"), done: 1, total: 4
    )
    let header = ProjectHeaderModel(
        project: record(description: "# Título\nSegunda", links: [
            LinkRecord(title: "Repo", url: "https://example.com/repo"),
            LinkRecord(title: "Roto", url: "no es una url"),
        ]),
        collectionName: "Trabajo",
        summary: summary
    )
    #expect(header.shortDescription == "Título")
    #expect(header.breadcrumb == "Trabajo › Strata")
    #expect(header.summaryLine == "3 open · 1 due this week")
    #expect(header.nextTask == "CX-4 Pintar")
    #expect(header.progress == 0.25)
    #expect(header.links.map(\.title) == ["Repo"])

    let one = SummaryRecord(open: 1, dueThisWeek: 1, nextTask: nil, done: 0, total: 1)
    #expect(ProjectHeaderModel(project: record(), collectionName: nil, summary: one).summaryLine == "1 open · 1 due this week")
    let two = SummaryRecord(open: 3, dueThisWeek: 2, nextTask: nil, done: 0, total: 3)
    #expect(ProjectHeaderModel(project: record(), collectionName: nil, summary: two).summaryLine == "3 open · 2 due this week")

    let long = ProjectHeaderModel(project: record(description: "\n\n## " + String(repeating: "a", count: 300)), collectionName: nil, summary: nil)
    #expect(long.shortDescription.count == 140)
    #expect(long.breadcrumb == "Strata")
    #expect(long.nextTask == nil)
}

@Test func progress_handles_zero_total() {
    let summary = SummaryRecord(open: 0, dueThisWeek: 0, nextTask: nil, done: 0, total: 0)
    let header = ProjectHeaderModel(project: record(), collectionName: nil, summary: summary)
    #expect(header.progress == 0)
}

@MainActor
@Test func each_space_remembers_its_view() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let a = Space.project(id: "a"), b = Space.project(id: "b")
    #expect(app.currentView(for: .general) == .backlog)
    #expect(app.currentView(for: a) == .board)
    app.setView(.notes, for: a)
    app.setView(.pinned, for: .general)
    app.setView(.archived, for: b)  // does not belong to a project: ignored
    #expect(app.currentView(for: a) == .notes)
    #expect(app.currentView(for: b) == .board)
    #expect(app.currentView(for: .general) == .pinned)
}

@Test func shortcut_views_per_space() {
    #expect(SpaceView.shortcutViews(for: .project(id: "x")) == [.board, .calendar, .context, .notes])
    #expect(SpaceView.shortcutViews(for: .general) == [.backlog, .generalBoard, .generalCalendar, .pinned])
    #expect(SpaceView.defaults(for: .general) == .backlog)
}

@MainActor
@Test func load_reads_the_core_and_reports_failures() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let col = try app.store.createCollection(name: "Trabajo", symbol: "briefcase", color: "#3366FF")
    let project = try app.store.createProject(collectionId: col.id, name: "P", key: "PPP", symbol: "folder")
    app.reload()
    let header = ProjectHeaderModel.load(app: app, project: project, today: "2026-12-09")
    #expect(header.breadcrumb == "Trabajo › P")
    #expect(header.summaryLine == "0 open · 0 due this week")
    #expect(app.alert == nil)

    var ghost = project
    ghost.id = "no-existe"
    let failed = ProjectHeaderModel.load(app: app, project: ghost, today: "2026-12-09")
    #expect(failed.progress == 0)
    #expect(app.alert != nil)
}

@Test func today_uses_the_given_time_zone() {
    let date = Date(timeIntervalSince1970: 1_796_800_000)  // 2026-12-09 ~07:46 UTC
    #expect(ProjectHeaderModel.today(now: date, timeZone: TimeZone(identifier: "UTC")!) == "2026-12-09")
    #expect(ProjectHeaderModel.today(now: date, timeZone: TimeZone(identifier: "Pacific/Kiritimati")!) == "2026-12-09")
    #expect(ProjectHeaderModel.today(now: date, timeZone: TimeZone(identifier: "Pacific/Pago_Pago")!) == "2026-12-08")
}

@Test func only_web_and_mail_links_are_kept() {
    let header = ProjectHeaderModel(project: record(links: [
        LinkRecord(title: "a", url: "file:///etc/passwd"),
        LinkRecord(title: "b", url: "x-apple.systempreferences:com.apple.preference"),
        LinkRecord(title: "c", url: "https://example.com"),
        LinkRecord(title: "d", url: "mailto:a@b.com"),
        LinkRecord(title: "e", url: "HTTP://example.com"),
    ]), collectionName: nil, summary: nil)
    #expect(header.links.map(\.title) == ["c", "d", "e"])
}

@MainActor
@Test func recurring_header_failure_alerts_once_and_keeps_other_alerts() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    var ghost = record()
    ghost.id = "no-existe"
    _ = ProjectHeaderModel.load(app: app, project: ghost, today: "2026-12-09")
    let first = app.alert
    #expect(first != nil)
    app.alert = nil
    _ = ProjectHeaderModel.load(app: app, project: ghost, today: "2026-12-09")
    #expect(app.alert == nil)

    let other = AppAlert(title: "Otra", message: "x")
    app.alert = other
    app.clearLoadFailure(source: "project-header")
    _ = ProjectHeaderModel.load(app: app, project: ghost, today: "2026-12-09")
    #expect(app.alert == other)
}

@Test func compact_summary() throws {
    let en = try #require(Strings.bundle(for: "en"))
    let es = try #require(Strings.bundle(for: "es"))
    let summary = SummaryRecord(
        open: 3, dueThisWeek: 1, nextTask: NextTaskRecord(displayId: "CX-4", title: "Pintar"), done: 1, total: 4
    )
    let header = ProjectHeaderModel(project: record(), collectionName: "Casa", summary: summary, bundle: en)
    #expect(header.compactSummary == "3 open · 1 due this week")
    #expect(!header.compactSummary.contains("CX-4"))
    let spanish = ProjectHeaderModel(project: record(), collectionName: "Casa", summary: summary, bundle: es)
    #expect(spanish.compactSummary == "3 abiertas · 1 vence esta semana")
}

@Test func progress_line_counts_done_tasks() throws {
    let en = try #require(Strings.bundle(for: "en"))
    let es = try #require(Strings.bundle(for: "es"))
    let summary = SummaryRecord(open: 3, dueThisWeek: 1, nextTask: nil, done: 1, total: 4)
    #expect(ProjectHeaderModel(project: record(), collectionName: nil, summary: summary, bundle: en).progressLine == "1 of 4 done")
    #expect(ProjectHeaderModel(project: record(), collectionName: nil, summary: summary, bundle: es).progressLine == "1 de 4 hechas")
}

private func task(_ id: String, phase: String = "todo", due: String? = nil, priority: UInt8 = 0,
                  sort: Double = 1, archived: Bool = false) -> TaskRecord {
    TaskRecord(
        id: id, scope: "p1", displayId: id, title: id, descriptionMd: "", phaseId: phase, sort: sort,
        priority: priority, labelIds: [], assigneeId: nil, startDate: nil, dueDate: due, pinned: false,
        archived: archived, checklistDone: 0, checklistTotal: 0, pendingDependencies: 0
    )
}

private let testPhases = [
    PhaseRecord(id: "todo", name: "To do", color: "#000000", sort: 1, done: false, hidden: false, wipLimit: nil, blockPendingDeps: false),
    PhaseRecord(id: "doing", name: "Doing", color: "#000000", sort: 2, done: false, hidden: false, wipLimit: nil, blockPendingDeps: false),
    PhaseRecord(id: "done", name: "Done", color: "#000000", sort: 3, done: true, hidden: false, wipLimit: nil, blockPendingDeps: false),
]

@Test func open_tasks_follow_next_task_order() {
    let tasks = [
        task("urgent-nodue", priority: 4),
        task("late", due: "2026-12-20"),
        task("done", phase: "done", due: "2026-01-01"),
        task("early-low", due: "2026-12-11", priority: 1),
        task("early-high", due: "2026-12-11", priority: 3),
        task("archived", due: "2026-01-01", archived: true),
        task("plain-b", sort: 2),
        task("plain-a", sort: 1),
    ]
    let ids = ProjectHeaderModel.openTasks(tasks, phases: testPhases).map(\.id)
    #expect(ids == ["early-high", "early-low", "late", "urgent-nodue", "plain-a", "plain-b"])

    let many = (0..<15).map { task("t\($0)", sort: Double($0)) }
    #expect(ProjectHeaderModel.openTasks(many, phases: testPhases).count == 10)
    #expect(ProjectHeaderModel.openTasks(many, phases: testPhases, limit: 3).map(\.id) == ["t0", "t1", "t2"])
}

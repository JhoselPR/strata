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
    #expect(header.summaryLine == "3 abiertas · 1 vencen esta semana")
    #expect(header.nextTask == "CX-4 Pintar")
    #expect(header.progress == 0.25)
    #expect(header.links.map(\.title) == ["Repo"])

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
    #expect(header.summaryLine == "0 abiertas · 0 vencen esta semana")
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

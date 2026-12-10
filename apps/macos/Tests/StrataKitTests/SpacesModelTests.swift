import Foundation
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-spaces-\(UUID().uuidString)")
}

/// Creates a collection with projects A, B, C (keys AAA, BBB, CCC) and returns their ids.
@MainActor
private func seed(_ app: AppModel) throws -> [String] {
    let col = try app.store.createCollection(name: "Trabajo", symbol: "briefcase", color: "#3366FF")
    var ids: [String] = []
    for (name, key) in [("A", "AAA"), ("B", "BBB"), ("C", "CCC")] {
        ids.append(try app.store.createProject(collectionId: col.id, name: name, key: key, symbol: "folder").id)
    }
    app.reload()
    return ids
}

@MainActor
@Test func order_is_general_pinned_then_rest() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    app.perform { _ = try $0.setProjectPinned(id: ids[2], pinned: true) }
    let spaces = SpacesModel(app: app)
    let pinned = app.projects.filter(\.pinned).map(\.id)
    let rest = app.projects.filter { !$0.pinned }.map(\.id)
    #expect(pinned == [ids[2]])
    #expect(spaces.ordered == [.general] + (pinned + rest).map { Space.project(id: $0) })
}

@MainActor
@Test func next_previous_stop_at_ends() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    _ = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.selectPrevious()
    #expect(spaces.current == .general)
    for _ in 0..<10 { spaces.selectNext() }
    #expect(spaces.current == spaces.ordered.last)
    spaces.selectNext()
    #expect(spaces.current == spaces.ordered.last)
    spaces.selectPrevious()
    #expect(spaces.current == spaces.ordered[spaces.ordered.count - 2])
}

@MainActor
@Test func archived_current_falls_back_to_general() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.select(.project(id: ids[1]))
    #expect(spaces.current == .project(id: ids[1]))
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.archiveProject(id: ids[1])
    app.refreshIfChanged()
    #expect(spaces.current == .general)
    #expect(spaces.current.scope == nil)
}

@MainActor
@Test func select_ignores_unknown_space() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let spaces = SpacesModel(app: app)
    spaces.select(.project(id: "nope"))
    #expect(spaces.current == .general)
}

@MainActor
@Test func restore_after_archive_stays_in_general() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.select(.project(id: ids[0]))
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.archiveProject(id: ids[0])
    app.refreshIfChanged()
    #expect(spaces.current == .general)
    _ = try other.restoreProject(id: ids[0])
    app.refreshIfChanged()
    #expect(app.projects.contains { $0.id == ids[0] })
    #expect(spaces.current == .general)
}

/// A swipe lands at the end of its animation; input during it must not step twice or late.
@MainActor
@Test func input_during_a_landing_settles_it_first() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    _ = try seed(app)
    let spaces = SpacesModel(app: app)
    let order = spaces.ordered
    spaces.pageProgress = -1
    let token = spaces.beginLanding(.next)
    spaces.selectNext() // ⌃⌘→ while the rail is still sliding
    #expect(spaces.current == order[2])
    #expect(spaces.pageProgress == 0)
    spaces.land(token) // the animation's completion arrives late
    #expect(spaces.current == order[2])
}

@MainActor
@Test func landing_switches_once_and_tells_the_theme() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    _ = try seed(app)
    let spaces = SpacesModel(app: app)
    var shown: [Space] = []
    spaces.onShow = { shown.append($0) }
    let token = spaces.beginLanding(.next)
    spaces.settle() // a new gesture begins
    #expect(spaces.current == spaces.ordered[1])
    spaces.land(token)
    #expect(spaces.current == spaces.ordered[1])
    #expect(shown == [spaces.ordered[1]])
}

// MARK: - Project summary in Home (round 2)

@MainActor
@Test func single_click_shows_summary_in_home() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.showInHome(ids[0])
    #expect(spaces.homeProject == ids[0])
    #expect(spaces.current == .general)
}

@MainActor
@Test func opening_from_home_clears_the_summary() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.showInHome(ids[0])
    spaces.select(.project(id: ids[0]))
    #expect(spaces.current == .project(id: ids[0]))
    #expect(spaces.homeProject == nil)
    spaces.select(.general)
    #expect(spaces.homeProject == nil)
}

@MainActor
@Test func summary_clears_when_project_goes_away() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.showInHome(ids[1])
    app.perform { _ = try $0.archiveProject(id: ids[1]) }
    app.reload()
    #expect(spaces.homeProject == nil)
}

@MainActor
@Test func choosing_a_general_view_closes_the_summary() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.showInHome(ids[0])
    spaces.closeHomeSummary()
    #expect(spaces.homeProject == nil)
}

@MainActor
@Test func unknown_project_is_ignored() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    _ = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.showInHome("nope")
    #expect(spaces.homeProject == nil)
}

@MainActor
@Test func choosing_a_view_in_home_closes_the_summary() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.showInHome(ids[0])
    spaces.showView(.backlog)
    #expect(spaces.homeProject == nil)
    #expect(app.currentView(for: .general) == .backlog)
}

@MainActor
@Test func choosing_a_view_in_a_project_keeps_home_summary_alone() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    spaces.select(.project(id: ids[0]))
    spaces.showView(.notes)
    #expect(app.currentView(for: .project(id: ids[0])) == .notes)
}

@MainActor
@Test func summary_is_only_shown_from_home() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let ids = try seed(app)
    let spaces = SpacesModel(app: app)
    // The second click of a double click may land after the space opened.
    spaces.select(.project(id: ids[0]))
    spaces.showInHome(ids[0])
    #expect(spaces.homeProject == nil)
    spaces.selectPrevious()
    #expect(spaces.current == .general)
    #expect(spaces.homeProject == nil)
}

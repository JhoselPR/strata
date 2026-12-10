import Foundation
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-session-\(UUID().uuidString)")
}

@MainActor
private func makeProject(_ app: AppModel) throws -> String {
    let col = try app.store.createCollection(name: "Trabajo", symbol: "briefcase", color: "#3366FF")
    let id = try app.store.createProject(collectionId: col.id, name: "A", key: "AAA", symbol: "folder").id
    app.reload()
    return id
}

@MainActor
@Test func session_roundtrip() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let id = try makeProject(app)
    let spaces = SpacesModel(app: app)
    let session = Session(
        space: .project(id: id), sidebar: .collapsed,
        views: [.general: .pinned, .project(id: id): .notes]
    )
    let undoBefore = app.undoLabel
    try SessionStore.save(session, store: app.store)
    app.reload()
    #expect(app.undoLabel == undoBefore)
    #expect(SessionStore.restore(store: app.store, spaces: spaces) == session)
}

@MainActor
@Test func restore_falls_back_when_space_missing() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let id = try makeProject(app)
    let spaces = SpacesModel(app: app)
    try SessionStore.save(
        Session(space: .project(id: id), sidebar: .pinned, views: [.project(id: id): .notes]),
        store: app.store
    )
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.archiveProject(id: id)
    app.refreshIfChanged()
    let restored = SessionStore.restore(store: app.store, spaces: spaces)
    #expect(restored.space == .general)
    #expect(restored.views[.project(id: id)] == nil)
}

@MainActor
@Test func restore_ignores_corrupt_session() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let spaces = SpacesModel(app: app)
    try app.store.setUiState(key: "session", json: "{no json")
    #expect(SessionStore.restore(store: app.store, spaces: spaces) == Session())
}

@MainActor
@Test func invalid_view_for_space_uses_default() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let id = try makeProject(app)
    let spaces = SpacesModel(app: app)
    try SessionStore.save(
        Session(space: .project(id: id), sidebar: .pinned, views: [.project(id: id): .backlog, .general: .board]),
        store: app.store
    )
    let restored = SessionStore.restore(store: app.store, spaces: spaces)
    #expect(restored.views[.project(id: id)] == .board)
    #expect(restored.views[.general] == .backlog)
}

@MainActor
@Test func saver_applies_and_saves_changes() async throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let spaces = SpacesModel(app: app)
    let sidebar = SidebarModel()
    try SessionStore.save(Session(sidebar: .collapsed, views: [.general: .pinned]), store: app.store)
    let saver = SessionSaver(app: app, spaces: spaces, sidebar: sidebar, delay: .milliseconds(20))
    saver.start()
    #expect(sidebar.mode == .collapsed)
    #expect(app.currentView(for: .general) == .pinned)
    app.setView(.archived, for: .general)
    // Poll instead of a fixed sleep: the debounced save may land late on a busy machine.
    let deadline = ContinuousClock.now + .seconds(2)
    while SessionStore.restore(store: app.store, spaces: spaces).views[.general] != .archived,
          ContinuousClock.now < deadline {
        try await Task.sleep(for: .milliseconds(10))
    }
    #expect(SessionStore.restore(store: app.store, spaces: spaces).views[.general] == .archived)
}

@MainActor
@Test func partial_session_keeps_valid_parts() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let id = try makeProject(app)
    let spaces = SpacesModel(app: app)
    func enc(_ space: Space) throws -> String {
        String(decoding: try JSONEncoder().encode(space), as: UTF8.self)
    }
    let proj = try enc(.project(id: id))
    let gen = try enc(.general)

    // Valid space plus an unknown view: the bad pair is dropped, the rest survives.
    try app.store.setUiState(
        key: "session",
        json: #"{"space":\#(proj),"sidebar":"collapsed","views":[\#(gen),"pinned",\#(proj),"gone",\#(proj),"notes"]}"#
    )
    var restored = SessionStore.restore(store: app.store, spaces: spaces)
    #expect(restored.space == .project(id: id))
    #expect(restored.sidebar == .collapsed)
    #expect(restored.views == [.general: .pinned, .project(id: id): .notes])

    // Missing sidebar key: default sidebar, the rest kept.
    try app.store.setUiState(key: "session", json: #"{"space":\#(proj),"views":[\#(gen),"archived"]}"#)
    restored = SessionStore.restore(store: app.store, spaces: spaces)
    #expect(restored.space == .project(id: id))
    #expect(restored.sidebar == .pinned)
    #expect(restored.views == [.general: .archived])

    // Unknown space kind (and an odd-length views array): General, sidebar and valid views kept.
    try app.store.setUiState(
        key: "session",
        json: #"{"space":{"workspace":{"id":"x"}},"sidebar":"collapsed","views":[\#(gen),"pinned",\#(gen)]}"#
    )
    restored = SessionStore.restore(store: app.store, spaces: spaces)
    #expect(restored.space == .general)
    #expect(restored.sidebar == .collapsed)
    #expect(restored.views == [.general: .pinned])
}

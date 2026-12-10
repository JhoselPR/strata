import Foundation
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-collections-\(UUID().uuidString)")
}

@MainActor
@Test func delete_nonempty_collection_requires_destination() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    model.createCollection(name: "Trabajo", color: "#3366FF")
    model.createCollection(name: "Casa", color: "#33AA66")
    let work = app.collections[0].id
    let home = app.collections[1].id
    model.createProject(collectionId: work, name: "Uno", key: "UNO", symbol: "folder")
    model.createProject(collectionId: work, name: "Dos", key: "DOS", symbol: "folder")
    let before = app.undoLabel

    #expect(model.deleteCollection(id: work, moveProjectsTo: nil) == .needsDestination)
    #expect(app.undoLabel == before) // the core was not called
    #expect(app.alert == nil)
    #expect(app.collections.count == 2)
    #expect(app.projects.allSatisfy { $0.collectionId == work })

    // Archived projects count as well.
    model.archiveProject(id: app.projects[0].id)
    #expect(model.projectCount(in: work) == 2)
    #expect(model.deleteCollection(id: work, moveProjectsTo: nil) == .needsDestination)

    #expect(model.deleteCollection(id: work, moveProjectsTo: home) == .deleted)
    #expect(app.collections.map(\.id) == [home])
    #expect(app.projects.count == 1)
    #expect(app.projects.allSatisfy { $0.collectionId == home })
    #expect(model.archived.allSatisfy { $0.collectionId == home })
    #expect(model.projectCount(in: home) == 2)
}

@MainActor
@Test func stale_delete_still_asks_for_destination() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    model.createCollection(name: "Trabajo", color: "#3366FF")
    let work = app.collections[0].id
    // A project added elsewhere, not yet reloaded: the app still sees an empty collection.
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.createProject(collectionId: work, name: "Uno", key: "UNO", symbol: "folder")
    #expect(model.projectCount(in: work) == 0)

    #expect(model.deleteCollection(id: work, moveProjectsTo: nil) == .needsDestination)
    #expect(app.alert == nil)
    #expect(app.collections.map(\.id) == [work])
    #expect(model.projectCount(in: work) == 1)
}

@MainActor
@Test func delete_collection_counts_archived_projects() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    model.createCollection(name: "Trabajo", color: "#3366FF")
    let work = app.collections[0].id
    model.createProject(collectionId: work, name: "Uno", key: "UNO", symbol: "folder")
    model.archiveProject(id: app.projects[0].id)
    #expect(model.deleteCollection(id: work, moveProjectsTo: nil) == .needsDestination)
    model.createCollection(name: "Vacía", color: "#112233")
    let empty = app.collections[1].id
    #expect(model.deleteCollection(id: empty, moveProjectsTo: nil) == .deleted)
    #expect(app.collections.map(\.id) == [work])
}

@MainActor
@Test func tree_groups_projects_by_collection_in_order() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    #expect(model.isEmpty)
    model.createCollection(name: "A", color: "#112233")
    model.createCollection(name: "B", color: "#112233")
    model.createCollection(name: "C", color: "#112233")
    let ids = app.collections.map(\.id)
    model.createProject(collectionId: ids[1], name: "B1", key: "BA", symbol: "folder")
    model.createProject(collectionId: ids[0], name: "A1", key: "AA", symbol: "folder")
    model.createProject(collectionId: ids[1], name: "B2", key: "BB", symbol: "folder")
    #expect(!model.isEmpty)

    #expect(model.tree.map(\.0.name) == ["A", "B", "C"])
    #expect(model.tree.map { $0.1.map(\.name) } == [["A1"], ["B1", "B2"], []])

    // Reordering collections and moving projects is reflected in the tree.
    model.moveCollection(id: ids[2], toIndex: 0)
    #expect(model.tree.map(\.0.name) == ["C", "A", "B"])
    let b1 = app.projects.first { $0.name == "B1" }!.id
    model.moveProject(id: b1, toCollection: ids[2])
    #expect(model.tree.map { $0.1.map(\.name) } == [["B1"], ["A1"], ["B2"]])
    #expect(app.alert == nil)
}

@MainActor
@Test func archive_and_restore_project() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    model.createCollection(name: "Trabajo", color: "#3366FF")
    let col = app.collections[0].id
    model.createProject(collectionId: col, name: "Uno", key: "UNO", symbol: "folder")
    let id = app.projects[0].id
    #expect(model.archived.isEmpty)

    model.archiveProject(id: id)
    #expect(app.projects.isEmpty)
    #expect(model.archived.map(\.id) == [id])
    #expect(model.tree.first?.1.isEmpty == true)
    // Archived keys stay taken.
    #expect(model.suggestKey(for: "Uno") != "UNO")

    model.restoreProject(id: id)
    #expect(model.archived.isEmpty)
    #expect(app.projects.map(\.id) == [id])

    // An archive made elsewhere shows up on the next reload.
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.archiveProject(id: id)
    app.refreshIfChanged()
    #expect(model.archived.map(\.id) == [id])
}

@MainActor
@Test func create_project_returns_key_errors_without_alert() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    model.createCollection(name: "Trabajo", color: "#3366FF")
    let col = app.collections[0].id
    #expect(model.createProject(collectionId: col, name: "Uno", key: "UNO", symbol: "folder") == nil)

    let dup = model.createProject(collectionId: col, name: "Otro", key: "UNO", symbol: "folder")
    #expect(dup.flatMap(CollectionsModel.keyMessage) != nil)
    let gen = model.createProject(collectionId: col, name: "Otro", key: "GEN", symbol: "folder")
    #expect(gen.flatMap(CollectionsModel.keyMessage) != nil)
    #expect(app.alert == nil)
    #expect(app.projects.count == 1)
}

@MainActor
@Test func new_collection_is_kept_when_project_fails() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    let ok = model.createProjectInNewCollection(collectionName: "Nueva", name: "Uno", key: "UNO", symbol: "folder")
    #expect(ok == nil)
    #expect(model.tree.map(\.0.name) == ["Nueva"])
    #expect(model.tree[0].1.map(\.key) == ["UNO"])

    let failed = model.createProjectInNewCollection(collectionName: "Otra", name: "Dos", key: "UNO", symbol: "folder")
    #expect(failed.flatMap(CollectionsModel.keyMessage) != nil)
    #expect(model.tree.map(\.0.name) == ["Nueva", "Otra"])
    #expect(model.tree[1].1.isEmpty)
    #expect(app.alert == nil)
}

@MainActor
@Test func create_collection_uses_default_symbol() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    #expect(model.createCollection(name: "Trabajo", color: "#7A5BD6") == nil)
    #expect(app.collections.first?.symbol == CollectionsModel.defaultSymbol)
    #expect(app.collections.first?.color == "#7A5BD6")
}

@MainActor
@Test func set_color_keeps_symbol() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    model.createCollection(name: "Trabajo", color: "#7A5BD6")
    let id = app.collections[0].id
    #expect(model.setColor(id: id, color: "#2EAD7B") == nil)
    #expect(app.collections[0].color == "#2EAD7B")
    #expect(app.collections[0].symbol == CollectionsModel.defaultSymbol)
    #expect(app.collections[0].name == "Trabajo")
}

@MainActor
@Test func set_project_symbol_keeps_name() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let model = CollectionsModel(app: app)
    model.createCollection(name: "Trabajo", color: "#7A5BD6")
    model.createProject(collectionId: app.collections[0].id, name: "Web", key: "WEB", symbol: "globe")
    #expect(model.setProjectSymbol(id: app.projects[0].id, symbol: "hammer") == nil)
    #expect(app.projects[0].symbol == "hammer")
    #expect(app.projects[0].name == "Web")
}

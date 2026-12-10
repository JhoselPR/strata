import Foundation
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-model-\(UUID().uuidString)")
}

@MainActor
@Test func external_write_triggers_reload() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let model = try AppModel(dataDir: dir)
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    _ = try other.createCollection(name: "Trabajo", symbol: "briefcase", color: "#3366FF")
    model.refreshIfChanged()
    #expect(model.collections.count == 1)
}

@MainActor
@Test func no_reload_without_changes() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let model = try AppModel(dataDir: dir)
    let before = model.reloadCount
    model.refreshIfChanged()
    model.refreshIfChanged()
    #expect(model.reloadCount == before)
    model.perform { _ = try $0.createCollection(name: "A", symbol: "tray", color: "#112233") }
    let afterOwn = model.reloadCount
    model.refreshIfChanged()
    #expect(model.reloadCount == afterOwn)
}

@MainActor
@Test func undo_labels_track_actions() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let model = try AppModel(dataDir: dir)
    #expect(model.undoLabel == nil)
    model.perform { _ = try $0.createCollection(name: "A", symbol: "tray", color: "#112233") }
    #expect(model.undoLabel == "Crear colección")
    model.undo()
    #expect(model.redoLabel == "Crear colección")
    #expect(model.collections.isEmpty)
    model.redo()
    #expect(model.collections.count == 1)
}

@MainActor
@Test func undo_conflict_surfaces_message() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let model = try AppModel(dataDir: dir)
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    model.perform { _ = try $0.createCollection(name: "A", symbol: "tray", color: "#112233") }
    let id = model.collections[0].id
    model.perform { _ = try $0.updateCollection(id: id, name: "B", symbol: nil, color: nil) }
    let label = model.undoLabel
    _ = try other.updateCollection(id: id, name: "C", symbol: nil, color: nil)
    model.undo()
    #expect(model.alert?.message == "No se puede deshacer: esto cambió después (por ejemplo, desde Claude vía MCP).")
    #expect(model.undoLabel == label)
}

@MainActor
@Test func errors_become_alerts() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let model = try AppModel(dataDir: dir)
    model.perform { _ = try $0.createCollection(name: "A", symbol: "tray", color: "#112233") }
    let cid = model.collections[0].id
    model.perform { _ = try $0.createProject(collectionId: cid, name: "Uno", key: "ABC", symbol: "folder") }
    #expect(model.alert == nil)
    model.perform { _ = try $0.createProject(collectionId: cid, name: "Dos", key: "ABC", symbol: "folder") }
    #expect(model.alert?.message.hasPrefix("Esa clave ya existe") == true)
}

@MainActor
@Test func failing_reload_alerts_once() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let model = try AppModel(dataDir: dir)
    let other = try StrataStore.openAsAgent(dataDir: dir.path)
    struct Boom: Error {}
    model.reloadHook = { throw Boom() }
    _ = try other.createCollection(name: "A", symbol: "tray", color: "#112233")
    model.refreshIfChanged()
    let first = model.alert
    #expect(first != nil)
    model.alert = nil // user dismisses
    let count = model.reloadCount
    for _ in 0..<3 { model.refreshIfChanged() }
    #expect(model.alert == nil)
    #expect(model.reloadCount == count)
    // A later change that fails with the same cause stays quiet; recovery re-arms alerts.
    _ = try other.createCollection(name: "B", symbol: "tray", color: "#112233")
    model.refreshIfChanged()
    #expect(model.alert == nil)
    model.reloadHook = nil
    model.reload()
    #expect(model.collections.count == 2)
    model.reloadHook = { throw Boom() }
    model.reload()
    #expect(model.alert != nil)
}

@Test func data_directory_resolution() throws {
    let home = tempDir()
    defer { try? FileManager.default.removeItem(at: home) }
    let custom = home.appendingPathComponent("custom")
    let a = DataDirectory.resolve(env: ["STRATA_DATA_DIR": custom.path], home: home)
    #expect(a.path == custom.path)
    #expect(FileManager.default.fileExists(atPath: custom.path))
    let b = DataDirectory.resolve(env: [:], home: home)
    #expect(b.path == home.appendingPathComponent("Library/Application Support/Strata").path)
    #expect(FileManager.default.fileExists(atPath: b.path))
}

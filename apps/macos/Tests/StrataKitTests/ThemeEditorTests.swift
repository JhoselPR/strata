import Foundation
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-theme-\(UUID().uuidString)")
}

@MainActor
@Test func colors_between_one_and_three() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    let first = editor.draft.colors[0]

    editor.removeColor(at: 0)
    #expect(editor.draft.colors == [first]) // at least one stays

    editor.addColor("#E5534B")
    editor.addColor("#e5534b") // repeated, ignoring case
    editor.addColor("#2EAD7B")
    editor.addColor("#F2B33D") // a fourth is ignored
    #expect(editor.draft.colors.count == 3)
    #expect(editor.draft.colors == [first, "#E5534B", "#2EAD7B"])
    #expect(try app.store.theme(scope: nil).colors.count == 3)

    editor.removeColor(at: 1)
    #expect(editor.draft.colors == [first, "#2EAD7B"])
    #expect(app.alert == nil)
}

@MainActor
@Test func slider_commits_once_per_gesture() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    editor.setMode(.dark)
    let before = app.undoLabel

    for i in 1...20 { editor.setGrain(Float(i) / 20, committing: false) }
    #expect(app.undoLabel == before) // nothing written yet
    #expect(try app.store.theme(scope: nil).grain != 1)
    editor.setGrain(1.5, committing: true) // clamped to 1
    #expect(editor.draft.grain == 1)
    #expect(try app.store.theme(scope: nil).grain == 1)

    app.undo()
    #expect(app.undoLabel == before)
    #expect(try app.store.theme(scope: nil).mode == .dark)
    #expect(editor.draft.grain != 1) // the draft follows the undo
    #expect(app.alert == nil)
}

@MainActor
@Test func image_background_copies_into_data_dir() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)

    // 1x1 PNG.
    let png = Data(base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")!
    let source = dir.appendingPathComponent("fondo.PNG")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    try png.write(to: source)

    editor.setBackgroundImage(url: source)
    #expect(app.alert == nil)
    guard case .image(let rel) = editor.draft.background else {
        Issue.record("expected an image background")
        return
    }
    #expect(!rel.hasPrefix("/"))
    #expect(rel.hasPrefix("attachments/"))
    #expect(FileManager.default.fileExists(atPath: dir.appendingPathComponent(rel).path))
    #expect(try app.store.theme(scope: nil).background == .image(path: rel))
    #expect(editor.backgroundImagePath == dir.appendingPathComponent(rel).path)

    // Another extension is refused with an alert and nothing is written.
    let before = app.undoLabel
    let text = dir.appendingPathComponent("notas.txt")
    try Data("hola".utf8).write(to: text)
    editor.setBackgroundImage(url: text)
    #expect(app.alert != nil)
    #expect(editor.draft.background == .image(path: rel))
    #expect(app.undoLabel == before)
}

@MainActor
@Test func theme_is_per_space() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let collections = CollectionsModel(app: app)
    collections.createCollection(name: "Trabajo", symbol: "briefcase", color: "#3366FF")
    collections.createProject(collectionId: app.collections[0].id, name: "Uno", key: "UNO", symbol: "folder")
    let project = Space.project(id: app.projects[0].id)

    let editor = ThemeEditor(app: app)
    editor.setMode(.dark)
    editor.show(project)
    #expect(editor.draft.mode == .auto)
    editor.setMode(.light)
    editor.setBackgroundColor("#112233")

    editor.show(.general)
    #expect(editor.draft.mode == .dark)
    #expect(editor.draft.background == .none)
    editor.show(project)
    #expect(editor.draft.mode == .light)
    #expect(editor.draft.background == .color(hex: "#112233"))
    #expect(ThemeEditor.palette.count == 24)
    #expect(Set(ThemeEditor.palette).count == 24)
}

@MainActor
@Test func theme_reloads_after_external_change() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    var theme = editor.draft
    theme.mode = .dark
    app.perform { try $0.setTheme(scope: nil, theme: theme) } // like MCP or undo would
    #expect(editor.draft.mode == .dark)
}

@MainActor
@Test func stored_colors_are_normalized_on_load() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)

    // The core refuses out-of-range colour counts, so they cannot arrive through set_theme.
    var bad = ThemeEditor.defaultTheme
    bad.colors = ["#111111", "#222222", "#333333", "#444444", "#555555"]
    #expect(throws: (any Error).self) { try app.store.setTheme(scope: nil, theme: bad) }
    bad.colors = []
    #expect(throws: (any Error).self) { try app.store.setTheme(scope: nil, theme: bad) }

    // What the editor does with such a theme if it ever arrives (older or hand-edited data).
    bad.colors = ["#111111", "#222222", "#333333", "#444444", "#555555"]
    #expect(ThemeEditor.normalized(bad).colors == ["#111111", "#222222", "#333333"])
    bad.colors = []
    #expect(ThemeEditor.normalized(bad).colors == ThemeEditor.defaultTheme.colors)
}

@MainActor
@Test func commit_gesture_only_when_open() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    let before = app.undoLabel
    editor.commitGesture() // no gesture: nothing written
    #expect(app.undoLabel == before)
    editor.setIntensity(0.9, committing: false)
    editor.commitGesture()
    #expect(try app.store.theme(scope: nil).intensity == 0.9)
}

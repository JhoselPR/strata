import Foundation
import Testing
@testable import StrataKit

private func tempDir() -> URL {
    FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-theme-\(UUID().uuidString)")
}

@MainActor
@Test func harmonized_add_and_limits() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    editor.movePoint(0, to: (hue: 200, vividness: 0.3), committing: true)
    let before = app.undoLabel
    editor.removeLast() // at least one stays
    #expect(app.undoLabel == before)
    editor.addHarmonized()
    editor.addHarmonized()
    #expect(editor.draft.colors == ["field:200,0.30", "field:232,0.65", "field:168,0.65"])
    editor.addHarmonized() // a fourth is ignored
    #expect(editor.draft.colors.count == 3)
    #expect(try app.store.theme(scope: nil).colors.count == 3)
    editor.removeLast()
    #expect(editor.draft.colors == ["field:200,0.30", "field:232,0.65"])
    #expect(app.alert == nil)
}

@MainActor
@Test func legacy_hex_reads_as_field() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    var theme = ThemeEditor.defaultTheme
    theme.colors = ["#4A4E69"]
    try app.store.setTheme(scope: nil, theme: theme)
    let editor = ThemeEditor(app: app)
    guard case .field = editor.colors.first else { Issue.record("not a field colour"); return }
    let l = hslLightness(editor.colors[0].rgb(dark: false))
    #expect(l >= 61.5 && l <= 84.5)
}

@MainActor
@Test func rendering_in_another_scheme_writes_nothing() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    editor.setMode(.light)
    let label = app.undoLabel
    let stored = try app.store.theme(scope: nil)
    _ = editor.rendered(dark: true)
    _ = editor.rendered(dark: false)
    app.reload()
    #expect(app.undoLabel == label)
    #expect(try app.store.theme(scope: nil) == stored)
}

@MainActor
@Test func move_set_is_one_undo_step() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    editor.setMode(.dark)
    let before = try app.store.theme(scope: nil)
    for _ in 0..<3 { editor.moveSet(dHue: 0.4, dVividness: 0.05, committing: false) }
    #expect(try app.store.theme(scope: nil) == before) // nothing written mid-gesture
    editor.commitGesture()
    #expect(app.undoLabel == "theme.set")
    #expect(editor.draft.colors == ["field:233,0.70"]) // 232 + 1.2 rounds to 233; fractions kept mid-gesture
    app.undo()
    #expect(try app.store.theme(scope: nil) == before)
}

@MainActor
@Test func move_set_keeps_exact() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    var theme = ThemeEditor.defaultTheme
    theme.colors = ["field:200,0.3", "exact:#3FA7D6"]
    try app.store.setTheme(scope: nil, theme: theme)
    let editor = ThemeEditor(app: app)
    editor.moveSet(dHue: 20, dVividness: 0, committing: true)
    #expect(editor.draft.colors == ["field:220,0.30", "exact:#3FA7D6"])
    editor.rotate(toHue: 10) // the main colour takes the hue; exact colours stay
    #expect(editor.draft.colors == ["field:10,0.30", "exact:#3FA7D6"])
    editor.movePoint(1, to: (hue: 40, vividness: 0.5), committing: true) // dragging an exact makes it a field colour
    #expect(editor.draft.colors == ["field:10,0.30", "field:40,0.50"])
}

@MainActor
@Test func set_exact_validates() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    let before = app.undoLabel
    #expect(editor.setExact(0, hex: "zz") == false)
    #expect(editor.setExact(0, hex: "#12345") == false)
    #expect(app.undoLabel == before)
    #expect(editor.setExact(0, hex: "3fa7d6") == true)
    #expect(try app.store.theme(scope: nil).colors == ["exact:#3FA7D6"])
    #expect(editor.colors == [.exact(hex: "#3FA7D6")])
    #expect(editor.setExact(0, hex: "#abc") == true)
    #expect(editor.draft.colors == ["exact:#AABBCC"])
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
    editor.setBackgroundField(hue: 120, vividness: 0.4, committing: true)

    editor.show(.general)
    #expect(editor.draft.mode == .dark)
    #expect(editor.draft.background == .none)
    editor.show(project)
    #expect(editor.draft.mode == .light)
    #expect(editor.draft.background == .color(hex: "field:120,0.40"))
    #expect(editor.preview(of: .general).mode == .dark) // another space's theme, read only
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

@MainActor
@Test func color_panel_changes_are_one_undo_step() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    let editor = ThemeEditor(app: app)
    editor.setMode(.dark)
    let before = try app.store.theme(scope: nil)
    for hex in ["#112233", "#223344", "#334455"] { editor.setExact(0, hex: hex, committing: false) }
    #expect(editor.colors == [.exact(hex: "#334455")])
    #expect(try app.store.theme(scope: nil) == before)
    editor.commitGesture()
    #expect(try app.store.theme(scope: nil).colors == ["exact:#334455"])
    app.undo()
    #expect(try app.store.theme(scope: nil) == before)
}

@MainActor
@Test func dragging_an_exact_main_makes_it_a_field_color() throws {
    let dir = tempDir()
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = try AppModel(dataDir: dir)
    var theme = ThemeEditor.defaultTheme
    theme.colors = ["exact:#3FA7D6", "field:200,0.3", "exact:#112233"]
    try app.store.setTheme(scope: nil, theme: theme)
    let editor = ThemeEditor(app: app)
    let start = editor.colors[0].fieldPosition
    editor.moveSet(dHue: 10, dVividness: 0, committing: true)
    guard case .field(let h, let v) = editor.colors[0] else { Issue.record("main is still exact"); return }
    #expect(abs(h - (start.hue + 10)) < 1)
    #expect(abs(v - start.vividness) < 0.01)
    #expect(editor.draft.colors[1] == "field:210,0.30")
    #expect(editor.draft.colors[2] == "exact:#112233") // a secondary exact colour stays
}

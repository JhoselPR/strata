import Foundation
import Testing
@testable import StrataKit

private func strings(_ lang: String) throws -> [String: String] {
    let url = try #require(Strings.bundle(for: lang)?.url(forResource: "Localizable", withExtension: "strings"))
    return try #require(NSDictionary(contentsOf: url) as? [String: String])
}

@Test func effective_language() {
    #expect(AppLanguage.effective(preferred: ["es-MX"]) == "es")
    #expect(AppLanguage.effective(preferred: ["fr", "es"]) == "es")
    #expect(AppLanguage.effective(preferred: ["fr"]) == "en")
    #expect(AppLanguage.effective(preferred: ["en-GB", "es"]) == "en")
}

@Test func apply_and_read_back() throws {
    let name = "strata-lang-\(UUID().uuidString)"
    let d = try #require(UserDefaults(suiteName: name))
    defer { d.removePersistentDomain(forName: name) }
    #expect(AppLanguage.current(defaults: d) == .system)
    AppLanguage.spanish.apply(defaults: d)
    #expect(AppLanguage.current(defaults: d) == .spanish)
    #expect(d.stringArray(forKey: "AppleLanguages") == ["es"])
    AppLanguage.system.apply(defaults: d)
    #expect(AppLanguage.current(defaults: d) == .system)
    #expect(d.persistentDomain(forName: name)?["AppleLanguages"] == nil)
}

@Test func catalog_covers_core_codes() throws {
    let en = try strings("en")
    for code in invalidCodes() { #expect(en["error.\(code)"] != nil, "error.\(code)") }
    for code in undoCodes() { #expect(en["undo.\(code)"] != nil, "undo.\(code)") }
}

@Test func catalog_is_fully_translated() throws {
    let en = try strings("en"), es = try strings("es")
    #expect(Set(en.keys) == Set(es.keys))
    for (k, v) in es { #expect(!v.isEmpty, "\(k)") }
}

@Test func unknown_codes_fall_back_to_text() {
    #expect(UndoText.label("Crear tarea") == "Crear tarea")
    #expect(!UndoText.label("collection.create").hasPrefix("undo."))
    #expect(ErrorText.message(StrataError.Validation(code: "nope", args: [], message: "boom")) == "boom")
}

@Test func spanish_texts_resolve() throws {
    let es = try #require(Strings.bundle(for: "es"))
    #expect(UndoText.label("collection.create", bundle: es) == "Crear colección")
    #expect(ErrorText.message(StrataError.Validation(code: "field.empty", args: ["name"], message: "name cannot be empty"), bundle: es)
            == "name no puede estar vacío")
}

/// The catalog ships in the app's Contents/Resources; SwiftPM's own accessor only looks at
/// the .app root and the build folder, which does not exist on another Mac.
@Test func catalog_is_found_in_app_resources() throws {
    let app = FileManager.default.temporaryDirectory.appendingPathComponent("T-\(UUID().uuidString).app")
    let resources = app.appendingPathComponent("Contents/Resources")
    let catalog = resources.appendingPathComponent("Strata_StrataKit.bundle")
    try FileManager.default.createDirectory(at: catalog, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: app) }
    let found = Strings.resourceBundle(resourceURL: resources)
    #expect(found?.bundleURL.standardizedFileURL == catalog.standardizedFileURL)
    #expect(Strings.resourceBundle(resourceURL: app.appendingPathComponent("missing")) == nil)
}

@Test func dependency_errors_are_localized() throws {
    let en = try #require(Strings.bundle(for: "en")), es = try #require(Strings.bundle(for: "es"))
    for e in [StrataError.DependencyCycle, .HasDependents(tasks: ["CX-3 Título"])] {
        let a = ErrorText.message(e, bundle: es), b = ErrorText.message(e, bundle: en)
        #expect(a != b)
        #expect(!a.isEmpty)
    }
    #expect(ErrorText.message(.HasDependents(tasks: ["CX-3 A", "CX-4 B"]), bundle: es).contains("CX-3 A, CX-4 B"))
}

import Foundation
import Testing
@testable import StrataKit

@Test func storeOpensInTempDir() throws {
    let dir = FileManager.default.temporaryDirectory
        .appendingPathComponent("strata-smoke-\(UUID().uuidString)")
    defer { try? FileManager.default.removeItem(at: dir) }
    let store = try StrataStore.open(dataDir: dir.path, locale: nil)
    let created = try store.createCollection(name: "Trabajo", symbol: "briefcase", color: "#3366FF")
    let all = try store.listCollections()
    #expect(all.contains { $0.id == created.id && $0.name == "Trabajo" })
}

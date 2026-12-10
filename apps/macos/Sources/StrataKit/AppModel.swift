import Foundation
import Observation

public struct AppAlert: Identifiable, Equatable {
    public let id = UUID()
    public let title: String
    public let message: String

    public init(title: String, message: String) {
        self.title = title
        self.message = message
    }
}

/// Connection to the core plus the state the UI reads. Reloads when another
/// connection (e.g. the MCP server) changes the data.
@MainActor
@Observable
public final class AppModel {
    public let store: StrataStore
    public private(set) var collections: [CollectionRecord] = []
    public private(set) var projects: [ProjectRecord] = []
    public private(set) var undoLabel: String?
    public private(set) var redoLabel: String?
    public var alert: AppAlert?
    /// Number of reloads done so far (for tests).
    public private(set) var reloadCount = 0

    @ObservationIgnored private var lastVersion: Int64 = 0

    public init(dataDir: URL) throws {
        store = try StrataStore.open(dataDir: dataDir.path)
        reload()
    }

    public func reload() {
        do {
            collections = try store.listCollections()
            projects = try store.listProjects(includeArchived: false)
            undoLabel = try store.undoLabel()
            redoLabel = try store.redoLabel()
            lastVersion = try store.dataVersion()
            reloadCount += 1
        } catch {
            alert = AppAlert(title: "No se pudo cargar", message: ErrorText.message(error))
        }
    }

    public func refreshIfChanged() {
        guard let v = try? store.dataVersion(), v != lastVersion else { return }
        reload()
    }

    public func perform(_ action: (StrataStore) throws -> Void) {
        do {
            try action(store)
        } catch {
            alert = AppAlert(title: "No se pudo completar", message: ErrorText.message(error))
        }
        reload()
    }

    public func undo() {
        perform { _ = try $0.undo() }
    }

    public func redo() {
        perform { _ = try $0.redo() }
    }
}

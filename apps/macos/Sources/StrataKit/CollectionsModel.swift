import Foundation
import Observation

/// Collections and their projects as the General space shows them, plus the writes on them.
///
/// Form submissions (sheets) get the error back so it can sit next to its field; the
/// rest (menus, drag and drop) alert like any other `AppModel.perform`. Both reload and
/// keep the undo label through `AppModel`.
@MainActor
@Observable
public final class CollectionsModel {
    public enum DeleteResult: Equatable, Sendable {
        case deleted
        /// The collection still holds projects and no destination was given; nothing was done.
        case needsDestination
        /// The core refused; the error is in `AppModel.alert`.
        case failed
    }

    /// Colours offered for collections (hex, as the core stores them).
    public static let palette = [
        "#5B7CFA", "#3FA7D6", "#2EAD7B", "#8BBF3F", "#F2B33D",
        "#F07F3C", "#E5534B", "#D45D9E", "#9B6DDB", "#8A8F98",
    ]
    public static let defaultSymbol = "folder"

    private let app: AppModel

    public init(app: AppModel) {
        self.app = app
    }

    /// Archived projects, most recently archived first (loaded with every reload).
    public var archived: [ProjectRecord] { app.archivedProjects }

    public var collections: [CollectionRecord] { app.collections }

    /// Each collection, in order, with its active projects in `list_projects` order.
    public var tree: [(CollectionRecord, [ProjectRecord])] {
        let byCollection = Dictionary(grouping: app.projects, by: \.collectionId)
        return app.collections.map { ($0, byCollection[$0.id] ?? []) }
    }

    /// True when there is nothing yet: no collections and no projects (first run).
    public var isEmpty: Bool { app.collections.isEmpty && app.projects.isEmpty && archived.isEmpty }

    /// Keys in use, archived projects included (the core keeps those unique too).
    public var takenKeys: Set<String> { Set((app.projects + archived).map(\.key)) }

    /// Projects in a collection, archived ones included (they also block deleting it).
    public func projectCount(in collectionId: String) -> Int {
        (app.projects + archived).filter { $0.collectionId == collectionId }.count
    }

    public func suggestKey(for name: String) -> String {
        KeySuggester.suggest(name: name, taken: takenKeys)
    }

    /// Field text for a key error, or nil when the error is not about the key.
    public static func keyMessage(_ error: StrataError) -> String? {
        switch error {
        case .InvalidKey: L("The key must be 2 to 4 letters (A–Z) and can't be GEN.")
        case .DuplicateKey: L("Another project already uses that key.")
        default: nil
        }
    }

    // MARK: Form submissions: the error comes back, no alert.

    @discardableResult
    /// Collections share one icon (`defaultSymbol`) in their own colour, so they never look like projects.
    public func createCollection(name: String, color: String) -> StrataError? {
        submit { _ = try $0.createCollection(name: name, symbol: Self.defaultSymbol, color: color) }
    }

    @discardableResult
    public func rename(id: String, name: String) -> StrataError? {
        submit { _ = try $0.updateCollection(id: id, name: name, symbol: nil, color: nil) }
    }

    @discardableResult
    public func setColor(id: String, color: String) -> StrataError? {
        submit { _ = try $0.updateCollection(id: id, name: nil, symbol: nil, color: color) }
    }

    @discardableResult
    public func createProject(collectionId: String, name: String, key: String, symbol: String) -> StrataError? {
        submit { _ = try $0.createProject(collectionId: collectionId, name: name, key: key, symbol: symbol) }
    }

    /// Creates a collection and then the project in it. If the project fails the new
    /// collection stays (it can be undone) and the project's error is returned.
    @discardableResult
    public func createProjectInNewCollection(collectionName: String, name: String, key: String, symbol: String) -> StrataError? {
        var collectionId: String?
        if let error = submit({
            collectionId = try $0.createCollection(name: collectionName, symbol: Self.defaultSymbol, color: Self.palette[0]).id
        }) {
            return error
        }
        guard let collectionId else { return nil }
        return createProject(collectionId: collectionId, name: name, key: key, symbol: symbol)
    }

    @discardableResult
    public func setProjectSymbol(id: String, symbol: String) -> StrataError? {
        submit { _ = try $0.updateProject(id: id, name: nil, symbol: symbol) }
    }

    @discardableResult
    public func renameProject(id: String, name: String) -> StrataError? {
        submit { _ = try $0.updateProject(id: id, name: name, symbol: nil) }
    }

    private func submit(_ action: (StrataStore) throws -> Void) -> StrataError? {
        guard let error = app.attempt(action) else { return nil }
        return error as? StrataError ?? .Other(message: ErrorText.message(error))
    }

    // MARK: Menu and drag-and-drop actions: failures alert.

    public func moveCollection(id: String, toIndex index: Int) {
        app.perform { try $0.reorderCollection(id: id, index: UInt32(max(index, 0))) }
    }

    /// Deletes a collection. One that still holds projects (archived included) needs
    /// `moveProjectsTo`; without it the core is not called and `.needsDestination` is returned.
    /// If the lists were stale and the core finds projects anyway, the answer is the same
    /// (no alert).
    @discardableResult
    public func deleteCollection(id: String, moveProjectsTo: String?) -> DeleteResult {
        if moveProjectsTo == nil && projectCount(in: id) > 0 { return .needsDestination }
        var result = DeleteResult.deleted
        app.perform {
            do {
                try $0.deleteCollection(id: id, moveProjectsTo: moveProjectsTo)
            } catch StrataError.CollectionNotEmpty {
                result = .needsDestination
            } catch {
                result = .failed
                throw error
            }
        }
        return result
    }

    public func setPinned(id: String, pinned: Bool) {
        app.perform { _ = try $0.setProjectPinned(id: id, pinned: pinned) }
    }

    public func moveProject(id: String, toCollection collectionId: String) {
        app.perform { _ = try $0.moveProjectToCollection(id: id, collectionId: collectionId) }
    }

    public func archiveProject(id: String) {
        app.perform { _ = try $0.archiveProject(id: id) }
    }

    public func restoreProject(id: String) {
        app.perform { _ = try $0.restoreProject(id: id) }
    }
}

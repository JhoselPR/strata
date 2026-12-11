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
    /// Archived projects, most recently archived first.
    public private(set) var archivedProjects: [ProjectRecord] = []
    public private(set) var undoLabel: String?
    public private(set) var redoLabel: String?
    public var alert: AppAlert?
    /// The view last open in each space; spaces never visited are absent.
    public private(set) var lastView: [Space: SpaceView] = [:]
    /// How the Backlog groups its tasks; remembered across launches by the session.
    public var backlogGrouping: BacklogGrouping = .collection
    /// Number of reloads done so far (for tests).
    public private(set) var reloadCount = 0

    @ObservationIgnored private var reloadObservers: [(token: ReloadObserverToken, run: @MainActor () -> Void)] = []
    @ObservationIgnored private var lastVersion: Int64 = 0
    /// The data version the lists were last read at. Writes of this connection do not change it;
    /// it moves when another connection (the MCP server) has written since.
    public var loadedVersion: Int64 { lastVersion }

    public init(dataDir: URL) throws {
        store = try StrataStore.open(dataDir: dataDir.path, locale: AppLanguage.effective())
        reload()
    }

    /// The reads a reload makes, in order (for the test seam).
    enum ReloadStep { case collections, projects, archivedProjects, labels }

    /// Test seam: runs before each read of `reload()` so tests can simulate a failing reload.
    @ObservationIgnored var reloadHook: ((ReloadStep) throws -> Void)?

    /// The remembered view of a space, or its default the first time.
    public func currentView(for space: Space) -> SpaceView {
        lastView[space] ?? SpaceView.defaults(for: space)
    }

    /// Remembers the view of a space. Ignores views that do not belong to it.
    public func setView(_ view: SpaceView, for space: Space) {
        if view.belongs(to: space) { lastView[space] = view }
    }

    /// Registers a callback run after every successful reload, once the lists are updated.
    @discardableResult
    public func addReloadObserver(_ observer: @escaping @MainActor () -> Void) -> ReloadObserverToken {
        let token = ReloadObserverToken()
        reloadObservers.append((token, observer))
        return token
    }

    /// Stops calling an observer registered with `addReloadObserver`.
    public func removeReloadObserver(_ token: ReloadObserverToken) {
        reloadObservers.removeAll { $0.token == token }
    }

    /// Reads every list, then updates them all at once. A failure changes nothing and
    /// leaves the version unrecorded, so the next `refreshIfChanged` tries again (the
    /// alert shows once per cause).
    public func reload() {
        do {
            // Read the version first: a write landing mid-reload is picked up on the next tick.
            let version = try store.dataVersion()
            try reloadHook?(.collections)
            let collections = try store.listCollections()
            try reloadHook?(.projects)
            let projects = try store.listProjects(includeArchived: false)
            try reloadHook?(.archivedProjects)
            let archivedProjects = try store.listArchivedProjects()
            try reloadHook?(.labels)
            let undoLabel = try store.undoLabel()
            let redoLabel = try store.redoLabel()

            self.collections = collections
            self.projects = projects
            self.archivedProjects = archivedProjects
            self.undoLabel = undoLabel
            self.redoLabel = redoLabel
            lastVersion = version
            reloadCount += 1
            clearLoadFailure(source: Self.reloadSource)
            for observer in reloadObservers { observer.run() }
        } catch {
            reportReloadFailure(error)
        }
    }

    private static let reloadSource = "reload"

    private func reportReloadFailure(_ error: Error) {
        reportLoadFailure(error, source: Self.reloadSource, title: L("Couldn't load"))
    }

    /// Message of the last failure shown per source (e.g. the project header), so a
    /// persistent cause alerts once until the source succeeds again.
    @ObservationIgnored private var reportedBySource: [String: String] = [:]

    /// Alerts about a load failure, once per cause and never over an alert already
    /// showing (a failure kept quiet that way alerts on a later occurrence).
    public func reportLoadFailure(_ error: Error, source: String, title: String) {
        let text = ErrorText.message(error)
        guard reportedBySource[source] != text, alert == nil else { return }
        reportedBySource[source] = text
        alert = AppAlert(title: title, message: text)
    }

    /// Marks a source healthy again so a later failure alerts anew.
    public func clearLoadFailure(source: String) {
        reportedBySource[source] = nil
    }

    public func refreshIfChanged() {
        do {
            let v = try store.dataVersion()
            guard v != lastVersion else { return }
        } catch {
            reportReloadFailure(error)
            return
        }
        reload()
    }

    /// Runs a write and reloads; a failure becomes an alert.
    public func perform(_ action: (StrataStore) throws -> Void) {
        run(action) { alert = AppAlert(title: L("Couldn't complete that"), message: ErrorText.message($0)) }
    }

    /// Runs a write and reloads like `perform`, but hands the error back instead of
    /// alerting, so a form can show it next to the field it concerns.
    @discardableResult
    public func attempt(_ action: (StrataStore) throws -> Void) -> Error? {
        var failure: Error?
        run(action) { failure = $0 }
        return failure
    }

    private func run(_ action: (StrataStore) throws -> Void, onError: (Error) -> Void) {
        do {
            try action(store)
        } catch {
            onError(error)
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

/// Identifies a reload observer so it can be removed.
public struct ReloadObserverToken: Hashable, Sendable {
    private let id = UUID()
    public init() {}
}

import Foundation
import Observation
#if canImport(AppKit)
import AppKit
#endif

/// The task open in the panel when the app closed.
public struct OpenTaskSession: Codable, Equatable {
    public var id: String
    public var fullScreen: Bool

    public init(id: String, fullScreen: Bool) {
        self.id = id
        self.fullScreen = fullScreen
    }
}

/// Where the user was: stored as JSON in `ui_state` under the key "session".
public struct Session: Codable, Equatable {
    public var space: Space
    public var sidebar: SidebarMode
    public var views: [Space: SpaceView]
    public var openTask: OpenTaskSession?
    public var backlogGrouping: BacklogGrouping

    public init(
        space: Space = .general, sidebar: SidebarMode = .pinned, views: [Space: SpaceView] = [:],
        openTask: OpenTaskSession? = nil, backlogGrouping: BacklogGrouping = .collection
    ) {
        self.space = space
        self.sidebar = sidebar
        self.views = views
        self.openTask = openTask
        self.backlogGrouping = backlogGrouping
    }

    private enum CodingKeys: String, CodingKey { case space, sidebar, views, openTask, backlogGrouping }

    /// Decodes each part on its own: whatever cannot be understood (a renamed view, an
    /// unknown space kind, a missing key) falls back to its default and the rest is kept.
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        space = (try? c.decodeIfPresent(Space.self, forKey: .space)) ?? .general
        sidebar = (try? c.decodeIfPresent(SidebarMode.self, forKey: .sidebar)) ?? .pinned
        openTask = (try? c.decodeIfPresent(OpenTaskSession.self, forKey: .openTask)) ?? nil
        backlogGrouping = (try? c.decodeIfPresent(BacklogGrouping.self, forKey: .backlogGrouping)) ?? .collection
        views = [:]
        guard var list = try? c.nestedUnkeyedContainer(forKey: .views) else { return }
        // Alternating keys and values; a pair that cannot be read is dropped.
        while !list.isAtEnd {
            guard let key = try? list.decode(Lenient<Space>.self), !list.isAtEnd,
                  let value = try? list.decode(Lenient<SpaceView>.self) else { break }
            if let space = key.value, let view = value.value { views[space] = view }
        }
    }
}

/// Decodes to nil instead of throwing, so the surrounding container can move on.
private struct Lenient<T: Decodable>: Decodable {
    let value: T?
    init(from decoder: Decoder) throws { value = try? T(from: decoder) }
}

@MainActor
public enum SessionStore {
    static let key = "session"

    /// Writes the session. Not an undoable action in the core, so it never touches undo.
    public static func save(_ session: Session, store: StrataStore) throws {
        let data = try JSONEncoder().encode(session)
        try store.setUiState(key: key, json: String(decoding: data, as: UTF8.self))
    }

    /// Reads the saved session and fits it to what exists now. A missing or unreadable
    /// session gives the defaults; a vanished space gives General; a view that does
    /// not belong to its space gives that space's default.
    public static func restore(
        store: StrataStore, spaces: SpacesModel, onReadError: (Error) -> Void = { _ in }
    ) -> Session {
        let stored: String?
        do { stored = try store.getUiState(key: key) } catch {
            onReadError(error)
            return Session()
        }
        guard let json = stored,
              var session = try? JSONDecoder().decode(Session.self, from: Data(json.utf8))
        else { return Session() }
        let available = spaces.ordered
        if !available.contains(session.space) { session.space = .general }
        session.views = session.views.reduce(into: [:]) { result, entry in
            guard available.contains(entry.key) else { return }
            result[entry.key] = entry.value.belongs(to: entry.key) ? entry.value : SpaceView.defaults(for: entry.key)
        }
        // A task that is gone or archived, or whose project is no longer available, is not reopened.
        if let open = session.openTask {
            let record = try? store.task(id: open.id)
            let scopeAvailable = record.map { !$0.archived && ($0.scope.map { available.contains(.project(id: $0)) } ?? true) } ?? false
            if !scopeAvailable { session.openTask = nil }
        }
        return session
    }
}

/// Applies the saved session at launch and saves changes to it: debounced while the
/// user works, and always on quit.
@MainActor
public final class SessionSaver {
    private let app: AppModel
    private let spaces: SpacesModel
    private let sidebar: SidebarModel
    private let panel: TaskPanelModel?
    private var pending: Task<Void, Never>?
    private var terminateObserver: NSObjectProtocol?
    private let delay: Duration

    public init(app: AppModel, spaces: SpacesModel, sidebar: SidebarModel, panel: TaskPanelModel? = nil,
                delay: Duration = .milliseconds(500)) {
        self.app = app
        self.spaces = spaces
        self.sidebar = sidebar
        self.panel = panel
        self.delay = delay
    }

    /// Restores the saved session into the models, then starts watching them.
    public func start() {
        let app = app
        let session = SessionStore.restore(store: app.store, spaces: spaces) {
            app.reportLoadFailure($0, source: "session", title: L("Couldn't read the session"))
        }
        spaces.select(session.space)
        sidebar.mode = session.sidebar
        for (space, view) in session.views { app.setView(view, for: space) }
        app.backlogGrouping = session.backlogGrouping
        if let open = session.openTask, let panel {
            panel.open(open.id, siblings: [open.id])
            if open.fullScreen { panel.toggleFullScreen() }
        }
        terminateObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.willTerminateNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.saveNow() }
        }
        arm()
    }

    public var snapshot: Session {
        Session(
            space: spaces.current, sidebar: sidebar.mode, views: app.lastView,
            openTask: panel?.openTaskId.map { OpenTaskSession(id: $0, fullScreen: panel?.fullScreen ?? false) },
            backlogGrouping: app.backlogGrouping
        )
    }

    /// Saves immediately, cancelling any pending debounced save.
    public func saveNow() {
        pending?.cancel()
        pending = nil
        do {
            try SessionStore.save(snapshot, store: app.store)
            app.clearLoadFailure(source: "session")
        } catch {
            app.reportLoadFailure(error, source: "session", title: L("Couldn't save the session"))
        }
    }

    private func arm() {
        withObservationTracking {
            _ = snapshot
        } onChange: { [weak self] in
            // Runs before the change lands: re-arm and schedule on the next turn.
            Task { @MainActor in
                self?.scheduleSave()
                self?.arm()
            }
        }
    }

    private func scheduleSave() {
        pending?.cancel()
        pending = Task { [delay] in
            try? await Task.sleep(for: delay)
            guard !Task.isCancelled else { return }
            saveNow()
        }
    }
}

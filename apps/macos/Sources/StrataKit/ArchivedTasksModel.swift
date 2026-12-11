import Foundation
import Observation

/// The archived tasks listed in General's "Archivados", optionally of one project.
@MainActor
@Observable
public final class ArchivedTasksModel {
    /// The project to show; `nil` shows them all.
    public var projectFilter: String? {
        didSet { if projectFilter != oldValue { load() } }
    }
    public private(set) var tasks: [TaskRecord] = []

    @ObservationIgnored private let app: AppModel
    @ObservationIgnored private var observer: ReloadObserverToken?

    private static let loadSource = "archived-tasks"

    public init(app: AppModel) {
        self.app = app
        load()
        observer = app.addReloadObserver { [weak self] in self?.load() }
    }

    isolated deinit {
        if let observer { app.removeReloadObserver(observer) }
    }

    public func stop() {
        guard let observer else { return }
        app.removeReloadObserver(observer)
        self.observer = nil
    }

    public func start() {
        guard observer == nil else { return }
        observer = app.addReloadObserver { [weak self] in self?.load() }
        load()
    }

    /// Reads the list; a failure keeps what was showing.
    public func load() {
        do {
            tasks = try app.store.listArchivedTasks(project: projectFilter)
            app.clearLoadFailure(source: Self.loadSource)
        } catch {
            app.reportLoadFailure(error, source: Self.loadSource, title: L("Couldn't load"))
        }
    }

    public func restore(_ taskId: String) {
        app.perform { _ = try $0.restoreTask(id: taskId) }
    }

    /// The name of the task's project, or nil for a task of General.
    public func projectName(of task: TaskRecord) -> String? {
        guard let scope = task.scope else { return nil }
        return (app.projects + app.archivedProjects).first { $0.id == scope }?.name
    }
}

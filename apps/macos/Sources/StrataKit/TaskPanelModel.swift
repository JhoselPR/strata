import Foundation
import Observation

/// The task open in the side panel (or full screen), and the list ↑/↓ walks through.
@MainActor
@Observable
public final class TaskPanelModel {
    public private(set) var openTaskId: String?
    public private(set) var fullScreen = false
    public private(set) var detail: TaskDetailModel?

    @ObservationIgnored private let app: AppModel
    @ObservationIgnored private var siblings: [String] = []
    @ObservationIgnored private var observer: ReloadObserverToken?

    public init(app: AppModel) {
        self.app = app
        // Registered before any detail model, so it runs first and checks the store itself.
        observer = app.addReloadObserver { [weak self] in self?.closeIfVanished() }
    }

    isolated deinit {
        if let observer { app.removeReloadObserver(observer) }
    }

    /// Opens a task; `siblings` is the order ↑/↓ moves through (it should contain the task).
    public func open(_ taskId: String, siblings: [String]) {
        self.siblings = siblings
        show(taskId)
    }

    public func close() {
        detail?.stop()
        detail = nil
        openTaskId = nil
        fullScreen = false
        siblings = []
    }

    public func toggleFullScreen() {
        guard openTaskId != nil else { return }
        fullScreen.toggle()
    }

    public func showNext() { step(1) }
    public func showPrevious() { step(-1) }

    private func step(_ delta: Int) {
        guard let id = openTaskId, let i = siblings.firstIndex(of: id) else { return }
        let target = i + delta
        guard siblings.indices.contains(target) else { return }
        show(siblings[target])
    }

    private func show(_ taskId: String) {
        guard taskId != openTaskId || detail == nil else { return }
        detail?.stop()
        guard (try? app.store.task(id: taskId)) != nil else {
            close()
            return
        }
        openTaskId = taskId
        detail = TaskDetailModel(app: app, taskId: taskId)
    }

    /// An archived task still exists, so it stays; one deleted for good closes the panel.
    private func closeIfVanished() {
        guard let id = openTaskId else { return }
        do {
            _ = try app.store.task(id: id)
        } catch StrataError.NotFound {
            close()
        } catch {
            // A failed read keeps what is showing.
        }
    }
}

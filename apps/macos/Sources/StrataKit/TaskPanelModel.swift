import Foundation
import Observation

/// Where a new task will go: the panel shows it as a draft until it has a title.
public struct TaskDraft: Hashable, Sendable {
    public let scope: String?
    public let phaseId: String

    public init(scope: String?, phaseId: String) {
        self.scope = scope
        self.phaseId = phaseId
    }
}

/// The task open in the side panel (or full screen), and the list ↑/↓ walks through.
/// It can also hold a new-task draft, which writes nothing until it has a title.
@MainActor
@Observable
public final class TaskPanelModel {
    public private(set) var openTaskId: String?
    public private(set) var fullScreen = false
    public private(set) var detail: TaskDetailModel?
    /// A new task being written; `openTaskId` stays nil until it is created.
    public private(set) var newTask: TaskDraft?
    public var newTaskTitle = ""

    /// The panel is showing: a task or a draft.
    public var isOpen: Bool { openTaskId != nil || newTask != nil }

    @ObservationIgnored private let app: AppModel
    /// Bumped on every `open`; lets the outside-click monitor tell "clicked a card" from "clicked nothing".
    @ObservationIgnored public private(set) var openCount = 0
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
    /// A draft with a title becomes a task first; a blank one is dropped. If creating it fails,
    /// the draft stays and nothing else opens.
    public func open(_ taskId: String, siblings: [String]) {
        guard settleDraft() else { return }
        openCount += 1
        self.siblings = siblings
        show(taskId)
    }

    /// Starts a new task in `phaseId`, closing whatever was showing.
    public func openDraft(scope: String?, phaseId: String) {
        close()
        // A draft whose task couldn't be created is still showing: keep it.
        guard !isOpen else { return }
        openCount += 1
        newTask = TaskDraft(scope: scope, phaseId: phaseId)
        newTaskTitle = ""
    }

    /// Creates the draft's task if its title isn't blank, and shows it in the panel.
    /// One write, so one undo step. Returns the new task's id.
    @discardableResult
    public func commitDraft() -> String? {
        guard let draft = newTask else { return nil }
        let title = newTaskTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty else { return nil }
        var created: TaskRecord?
        app.perform { created = try $0.createTask(scope: draft.scope, title: title, phaseId: draft.phaseId, description: "") }
        guard let id = created?.id else { return nil }
        discardDraft()
        // Not counted as an `open`: the draft becoming its task is not a click opening something.
        siblings = [id]
        show(id)
        return id
    }

    /// Saves a titled draft and any field being edited, then closes. If the draft's task
    /// couldn't be created, the draft stays open with its title (the alert says why).
    public func close() {
        guard settleDraft() else { return }
        commitPending()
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

    /// Gets the draft out of the way: a titled one becomes its task, a blank one is dropped.
    /// False when creating the task failed, so the typed title is kept.
    private func settleDraft() -> Bool {
        guard newTask != nil else { return true }
        let blank = newTaskTitle.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        if !blank, commitDraft() == nil { return false }
        discardDraft()
        return true
    }

    private func discardDraft() {
        newTask = nil
        newTaskTitle = ""
    }

    private func step(_ delta: Int) {
        guard let id = openTaskId, let i = siblings.firstIndex(of: id) else { return }
        let target = i + delta
        guard siblings.indices.contains(target) else { return }
        show(siblings[target])
    }

    private func show(_ taskId: String) {
        guard taskId != openTaskId || detail == nil else { return }
        commitPending()
        detail?.stop()
        guard (try? app.store.task(id: taskId)) != nil else {
            close()
            return
        }
        openTaskId = taskId
        detail = TaskDetailModel(app: app, taskId: taskId)
    }

    /// Saves the text field being edited, so closing or switching never loses it.
    private func commitPending() {
        guard let detail, let field = detail.editingField else { return }
        detail.commit(field, text: detail.draft)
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

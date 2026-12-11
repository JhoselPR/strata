import Foundation
import Observation

public enum TaskTextField: Equatable {
    case title
    case description
    case checklist(String)
}

/// The open task: its record, children, history and the writes behind the panel.
@MainActor
@Observable
public final class TaskDetailModel {
    public private(set) var task: TaskRecord?
    public private(set) var phases: [PhaseRecord] = []
    public private(set) var labels: [LabelRecord] = []
    public private(set) var people: [PersonRecord] = []
    public private(set) var checklist: [ChecklistItemRecord] = []
    public private(set) var dependencies: [DependencyRecord] = []
    public private(set) var history: [HistoryLine] = []
    /// Each "<display id> <title>" of the tasks that depend on this one, while the user decides.
    public private(set) var pendingArchive: [String]?
    public private(set) var pendingMove: PendingMove?
    public private(set) var editingField: TaskTextField?
    /// Text being typed in `editingField`; reloads never touch it.
    public var draft = ""

    /// An archived task is shown read-only.
    public var isReadOnly: Bool { task?.archived ?? false }

    @ObservationIgnored private let app: AppModel
    @ObservationIgnored private let taskId: String
    @ObservationIgnored private var observer: ReloadObserverToken?

    private static let loadSource = "task-detail"

    public init(app: AppModel, taskId: String) {
        self.app = app
        self.taskId = taskId
        load()
        observer = app.addReloadObserver { [weak self] in self?.load() }
    }

    isolated deinit {
        if let observer { app.removeReloadObserver(observer) }
    }

    /// Stops following reloads; call when the panel is closed.
    public func stop() {
        guard let observer else { return }
        app.removeReloadObserver(observer)
        self.observer = nil
    }

    /// Follows reloads again after `stop()`.
    public func start() {
        guard observer == nil else { return }
        observer = app.addReloadObserver { [weak self] in self?.load() }
        load()
    }

    // MARK: Loading

    /// Reads the task and everything around it; a failure keeps what was showing.
    public func load() {
        let store = app.store
        var fresh: TaskRecord
        do {
            fresh = try store.task(id: taskId)
        } catch StrataError.NotFound {
            task = nil
            phases = []; checklist = []; dependencies = []; history = []
            pendingMove = nil; pendingArchive = nil; editingField = nil
            app.clearLoadFailure(source: Self.loadSource)
            return
        } catch {
            app.reportLoadFailure(error, source: Self.loadSource, title: L("Couldn't load"))
            return
        }
        do {
            let phases = try store.phases(scope: fresh.scope).sorted { $0.sort < $1.sort }
            let labels = try store.labels(scope: fresh.scope)
            let people = try store.people()
            let checklist = try store.checklist(taskId: taskId)
            let dependencies = try store.dependencies(taskId: taskId)
            let events = try store.taskHistory(taskId: taskId)
            let context = try historyContext(
                phases: phases, labels: labels, people: people, dependencies: dependencies, events: events)
            let lines = HistoryText.lines(events, taskId: taskId, context: context)

            var shownChecklist = checklist
            if let old = self.task, let editing = editingField {
                switch editing {
                case .title: fresh.title = old.title
                case .description: fresh.descriptionMd = old.descriptionMd
                case .checklist(let id):
                    if let kept = self.checklist.first(where: { $0.id == id }),
                       let i = shownChecklist.firstIndex(where: { $0.id == id }) {
                        shownChecklist[i].text = kept.text
                    }
                }
            }
            self.task = fresh
            self.phases = phases
            self.labels = labels
            self.people = people
            self.checklist = shownChecklist
            self.dependencies = dependencies
            self.history = lines
            app.clearLoadFailure(source: Self.loadSource)
        } catch {
            app.reportLoadFailure(error, source: Self.loadSource, title: L("Couldn't load"))
        }
    }

    private func historyContext(
        phases: [PhaseRecord], labels: [LabelRecord], people: [PersonRecord],
        dependencies: [DependencyRecord], events: [HistoryEventRecord]
    ) throws -> HistoryContext {
        var ids = Set(dependencies.compactMap(\.targetTaskId))
        for e in events {
            if e.table == "tasks" || e.field == "target_task_id" { ids.insert(e.entityId) }
            for json in [e.oldJson, e.newJson] {
                guard let data = json?.data(using: .utf8),
                      let row = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                      let target = row["target_task_id"] as? String else { continue }
                ids.insert(target)
            }
        }
        var tasks: [String: String] = [:]
        for id in ids {
            if let t = try? app.store.task(id: id) { tasks[id] = "\(t.displayId) \(t.title)" }
        }
        // Earlier events may name phases and labels of scopes the task has since left.
        var phaseNames = Dictionary(phases.map { ($0.id, $0.name) }, uniquingKeysWith: { a, _ in a })
        var labelNames = Dictionary(labels.map { ($0.id, $0.name) }, uniquingKeysWith: { a, _ in a })
        var pastScopes: Set<String?> = [nil]
        for e in events where e.table == "tasks" && e.entityId == taskId && e.field == "scope" {
            for json in [e.oldJson, e.newJson] {
                guard let data = json?.data(using: .utf8),
                      let id = try? JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed]) as? String
                else { continue }
                pastScopes.insert(id)
            }
        }
        for scope in pastScopes {
            for p in (try? app.store.phases(scope: scope)) ?? [] { phaseNames[p.id] = phaseNames[p.id] ?? p.name }
            for l in (try? app.store.labels(scope: scope)) ?? [] { labelNames[l.id] = labelNames[l.id] ?? l.name }
        }
        return HistoryContext(
            phases: phaseNames,
            labels: labelNames,
            people: Dictionary(people.map { ($0.id, $0.name) }, uniquingKeysWith: { a, _ in a }),
            tasks: tasks)
    }

    // MARK: Text

    public func beginEditing(_ field: TaskTextField) {
        guard !isReadOnly, let task else { return }
        // Never drop what was typed in another field.
        if let current = editingField, current != field { commit(current, text: draft) }
        guard let task = self.task else { return }
        editingField = field
        switch field {
        case .title: draft = task.title
        case .description: draft = task.descriptionMd
        case .checklist(let id): draft = checklist.first { $0.id == id }?.text ?? ""
        }
    }

    /// Saves the text of a field, unless it is unchanged (or an empty title / checklist item).
    public func commit(_ field: TaskTextField, text: String) {
        if editingField == field { editingField = nil }
        guard !isReadOnly, task != nil else { return }
        let store = app.store
        switch field {
        case .title:
            let title = text.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !title.isEmpty, title != (try? store.task(id: taskId))?.title else { return load() }
            write { _ = try $0.setTaskTitle(id: taskId, title: title) }
        case .description:
            guard text != (try? store.task(id: taskId))?.descriptionMd else { return load() }
            write { _ = try $0.setTaskDescription(id: taskId, text: text) }
        case .checklist(let id):
            let value = text.trimmingCharacters(in: .whitespacesAndNewlines)
            let current = (try? store.checklist(taskId: taskId))?.first { $0.id == id }
            guard !value.isEmpty, let current, current.text != value else { return load() }
            write { _ = try $0.updateChecklistText(id: id, text: value) }
        }
    }

    // MARK: Properties

    public func setPhase(_ phaseId: String) {
        guard !isReadOnly, let task, task.phaseId != phaseId else { return }
        if let target = phases.first(where: { $0.id == phaseId }),
           let blockers = try? DoneGuard.blockers(
               store: app.store, taskId: taskId, from: phases.first { $0.id == task.phaseId }, to: target),
           !blockers.isEmpty {
            pendingMove = PendingMove(taskId: taskId, phaseId: phaseId, before: nil, message: "", kind: .dependencies(blockers))
            return
        }
        attemptMove(phaseId)
    }

    private func attemptMove(_ phaseId: String) {
        if let error = app.attempt({ _ = try $0.moveTask(id: taskId, phaseId: phaseId, before: nil, force: false) }) {
            if case StrataError.RuleViolation = error {
                pendingMove = PendingMove(
                    taskId: taskId, phaseId: phaseId, before: nil, message: ErrorText.message(error))
            } else {
                showFailure(error)
            }
        }
    }

    public func confirmMove() {
        if let move = pendingMove { confirmMove(move) }
    }

    /// Confirms the move an alert showed, even if its dismissal already cleared it.
    public func confirmMove(_ move: PendingMove) {
        if pendingMove == move { pendingMove = nil }
        if case .dependencies = move.kind {
            attemptMove(move.phaseId)
            return
        }
        app.perform { _ = try $0.moveTask(id: move.taskId, phaseId: move.phaseId, before: move.before, force: true) }
    }

    public func cancelMove() {
        pendingMove = nil
    }
    /// Cancels the move an alert was showing; a newer move raised since then stays.
    public func cancelMove(_ shown: PendingMove) {
        if pendingMove == shown { pendingMove = nil }
    }

    public func setPriority(_ priority: UInt8) {
        guard let task, !isReadOnly, task.priority != priority else { return }
        write { _ = try $0.setTaskPriority(id: taskId, priority: priority) }
    }

    public func setLabels(_ labelIds: [String]) {
        guard let task, !isReadOnly, task.labelIds != labelIds else { return }
        write { _ = try $0.setTaskLabels(id: taskId, labelIds: labelIds) }
    }

    public func setAssignee(_ personId: String?) {
        guard let task, !isReadOnly, task.assigneeId != personId else { return }
        write { _ = try $0.setTaskAssignee(id: taskId, personId: personId) }
    }

    /// Dates are "yyyy-MM-dd" or nil.
    public func setDates(start: String?, due: String?) {
        guard let task, !isReadOnly, task.startDate != start || task.dueDate != due else { return }
        write { _ = try $0.setTaskDates(id: taskId, start: start, due: due) }
    }

    /// Sets the start; a due date before it moves up to it. One undo step.
    public func setStart(_ date: String?) {
        let r = DateOrder.withStart(date, due: task?.dueDate)
        setDates(start: r.start, due: r.due)
    }

    /// Sets the due date; a start after it moves back to it. One undo step.
    public func setDue(_ date: String?) {
        let r = DateOrder.withDue(date, start: task?.startDate)
        setDates(start: r.start, due: r.due)
    }

    public func setPinned(_ pinned: Bool) {
        guard let task, !isReadOnly, task.pinned != pinned else { return }
        write { _ = try $0.setTaskPinned(id: taskId, pinned: pinned) }
    }

    // MARK: Labels and people

    /// Creates a label in the task's scope with the next automatic colour.
    @discardableResult
    public func createLabel(named name: String) -> LabelRecord? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, let task, !isReadOnly else { return nil }
        let color = AutoColor.next(used: labels.map(\.color))
        var created: LabelRecord?
        write { created = try $0.createLabel(scope: task.scope, name: name, color: color) }
        return created
    }

    @discardableResult
    public func createPerson(named name: String) -> PersonRecord? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, !isReadOnly else { return nil }
        let color = AutoColor.next(used: people.map(\.color))
        var created: PersonRecord?
        write { created = try $0.createPerson(name: name, color: color) }
        return created
    }

    // MARK: Checklist

    public func addChecklistItem(_ text: String) {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, !isReadOnly else { return }
        write { _ = try $0.addChecklistItem(taskId: taskId, text: text) }
    }

    public func setChecklistDone(_ id: String, _ done: Bool) {
        guard !isReadOnly, checklist.first(where: { $0.id == id })?.done != done else { return }
        write { _ = try $0.setChecklistDone(id: id, done: done) }
    }

    public func moveChecklistItem(_ id: String, to index: Int) {
        guard !isReadOnly, let current = checklist.firstIndex(where: { $0.id == id }),
              checklist.indices.contains(index), current != index else { return }
        write { _ = try $0.reorderChecklistItem(id: id, index: UInt32(index)) }
    }

    public func removeChecklistItem(_ id: String) {
        guard !isReadOnly else { return }
        write { try $0.removeChecklistItem(id: id) }
    }

    // MARK: Dependencies

    public func addDependency(_ new: NewDependencyRecord) {
        guard !isReadOnly else { return }
        write { _ = try $0.addDependency(taskId: taskId, new: new) }
    }

    public func setDependencyResolved(_ id: String, _ resolved: Bool) {
        guard !isReadOnly, dependencies.first(where: { $0.id == id })?.resolved != resolved else { return }
        write { _ = try $0.setDependencyResolved(id: id, resolved: resolved) }
    }

    public func removeDependency(_ id: String) {
        guard !isReadOnly else { return }
        write { try $0.removeDependency(id: id) }
    }

    // MARK: Scope, archive, delete

    /// Moves the task to a project (`nil` = General), into `phaseId` or the destination's first phase.
    public func moveToScope(_ scope: String?, phaseId: String?) {
        guard let task, !isReadOnly, task.scope != scope else { return }
        write { _ = try $0.moveTaskToScope(id: taskId, scope: scope, phaseId: phaseId) }
    }

    public func archive() {
        guard !isReadOnly else { return }
        if let error = app.attempt({ _ = try $0.archiveTask(id: taskId, force: false) }) {
            if case StrataError.HasDependents(let tasks) = error {
                pendingArchive = tasks
            } else {
                showFailure(error)
            }
        }
    }

    public func confirmArchive() {
        guard pendingArchive != nil else { return }
        pendingArchive = nil
        write { _ = try $0.archiveTask(id: taskId, force: true) }
    }

    public func cancelArchive() {
        pendingArchive = nil
    }

    public func restore() {
        guard isReadOnly else { return }
        write { _ = try $0.restoreTask(id: taskId) }
    }

    /// Only archived tasks can be deleted for good.
    public func deletePermanently() {
        guard isReadOnly else { return }
        write { try $0.deleteTaskPermanently(id: taskId) }
    }

    // MARK: Helpers

    private func write(_ action: (StrataStore) throws -> Void) {
        if let error = app.attempt(action) { showFailure(error) }
    }

    private func showFailure(_ error: Error) {
        app.alert = AppAlert(title: L("Couldn't complete that"), message: ErrorText.message(error))
    }
}

/// Where a checklist item lands when moved one place up (-1) or down (+1).
public enum ChecklistOrder {
    public static func target(index: Int, count: Int, delta: Int) -> Int? {
        let t = index + delta
        return (0..<count).contains(t) && t != index ? t : nil
    }
}

/// Natural order of task display ids ("AA-2" before "AA-10"): project key, then number.
public enum DisplayId {
    public static func precedes(_ a: String, _ b: String) -> Bool {
        let (ka, na) = split(a), (kb, nb) = split(b)
        if ka != kb { return ka.localizedStandardCompare(kb) == .orderedAscending }
        return na < nb
    }

    private static func split(_ id: String) -> (String, Int) {
        guard let dash = id.lastIndex(of: "-") else { return (id, 0) }
        return (String(id[..<dash]), Int(id[id.index(after: dash)...]) ?? 0)
    }
}

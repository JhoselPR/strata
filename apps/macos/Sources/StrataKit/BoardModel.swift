import Foundation
import Observation

public enum BoardDirection { case up, down, left, right }

/// Why a move waits for the user.
public enum PendingMoveKind: Equatable {
    /// The core refused it because of phase rules.
    case rule
    /// The task still depends on these unfinished tasks (their labels).
    case dependencies([String])
}

/// A move waiting for the user to confirm it.
public struct PendingMove: Equatable {
    public let taskId: String
    public let phaseId: String
    public let before: String?
    public let message: String
    public let kind: PendingMoveKind

    public init(taskId: String, phaseId: String, before: String?, message: String, kind: PendingMoveKind = .rule) {
        self.taskId = taskId
        self.phaseId = phaseId
        self.before = before
        self.message = message
        self.kind = kind
    }
}

/// An archive the core refused because other tasks depend on it.
public struct PendingArchive: Equatable {
    public let taskId: String
    /// Each "<display id> <title>".
    public let dependents: [String]
}

/// The kanban board of one scope (`nil` = General): columns, selection and the writes behind it.
@MainActor
@Observable
public final class BoardModel {
    public private(set) var phases: [PhaseRecord] = []
    public private(set) var labels: [String: LabelRecord] = [:]
    public private(set) var people: [String: PersonRecord] = [:]
    public private(set) var selection: String?
    public private(set) var pendingMove: PendingMove?
    public private(set) var pendingArchive: PendingArchive?

    @ObservationIgnored private let app: AppModel
    @ObservationIgnored private let scope: String?
    @ObservationIgnored private var observer: ReloadObserverToken?
    private var columns: [String: [TaskRecord]] = [:]
    /// Number of full reads of the board so far (for tests).
    @ObservationIgnored public private(set) var loadCount = 0

    private static let loadSource = "board"
    /// While one of our own moves runs: the data version before it. A reload at that same version
    /// has nothing the move does not already tell us.
    @ObservationIgnored private var ownWriteVersion: Int64?
    @ObservationIgnored private var skippedOwnReload = false

    public init(app: AppModel, scope: String?) {
        self.app = app
        self.scope = scope
        load()
        observer = app.addReloadObserver { [weak self] in self?.load() }
    }

    /// Stops following reloads; call when the board is no longer shown.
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

    public func tasks(in phaseId: String) -> [TaskRecord] {
        columns[phaseId] ?? []
    }

    /// Reads the board; a failure keeps what was showing.
    public func load() {
        if let expected = ownWriteVersion, app.loadedVersion == expected {
            // The reload our own move triggered, and nobody else wrote: `move` patches the card.
            skippedOwnReload = true
            return
        }
        loadCount += 1
        do {
            let phases = try app.store.phases(scope: scope)
                .filter { !$0.hidden }
                .sorted { $0.sort < $1.sort }
            let all = try app.store.listTasks(scope: scope, everywhere: false, pinnedOnly: false)
            let labels = try app.store.labels(scope: scope)
            let people = try app.store.people()

            let visible = Set(phases.map(\.id))
            var columns: [String: [TaskRecord]] = [:]
            for task in all.sorted(by: { $0.sort < $1.sort }) where !task.archived && visible.contains(task.phaseId) {
                columns[task.phaseId, default: []].append(task)
            }
            self.phases = phases
            self.columns = columns
            self.labels = Dictionary(labels.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
            self.people = Dictionary(people.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
            if let selection, !columns.values.contains(where: { $0.contains { $0.id == selection } }) {
                self.selection = nil
            }
            app.clearLoadFailure(source: Self.loadSource)
        } catch {
            app.reportLoadFailure(error, source: Self.loadSource, title: L("Couldn't load"))
        }
    }

    // MARK: Moving

    public func move(_ taskId: String, to phaseId: String, before: String?) {
        guard before != taskId, let current = location(of: taskId) else { return }
        let others = tasks(in: phaseId).filter { $0.id != taskId }
        let index = before.flatMap { id in others.firstIndex { $0.id == id } } ?? others.count
        if current.phaseId == phaseId, current.index == index { return }
        if let target = phases.first(where: { $0.id == phaseId }),
           let blockers = try? DoneGuard.blockers(
               store: app.store, taskId: taskId, from: phases.first { $0.id == current.phaseId }, to: target),
           !blockers.isEmpty {
            pendingMove = PendingMove(
                taskId: taskId, phaseId: phaseId, before: before, message: "", kind: .dependencies(blockers))
            return
        }
        attemptMove(taskId, phaseId: phaseId, before: before, from: current.phaseId)
    }

    private func attemptMove(_ taskId: String, phaseId: String, before: String?, from: String?) {
        if let error = write(taskId, phaseId: phaseId, before: before, force: false, from: from) {
            if case StrataError.RuleViolation = error {
                pendingMove = PendingMove(
                    taskId: taskId, phaseId: phaseId, before: before, message: ErrorText.message(error))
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
        let from = location(of: move.taskId)?.phaseId
        if case .dependencies = move.kind {
            attemptMove(move.taskId, phaseId: move.phaseId, before: move.before, from: from)
            return
        }
        if let error = write(move.taskId, phaseId: move.phaseId, before: move.before, force: true, from: from) {
            showFailure(error)
        }
    }

    /// Moves a task in the core. When only this board's own write changed the data and no done
    /// phase is involved (a done phase changes the dependents' counts and dimming), the board is
    /// patched from the returned task instead of reading every card again.
    private func write(_ taskId: String, phaseId: String, before: String?, force: Bool, from: String?) -> Error? {
        let involvesDone = [from, phaseId].contains { id in
            guard let id else { return true }
            return phases.first { $0.id == id }?.done != false
        }
        ownWriteVersion = involvesDone ? nil : app.loadedVersion
        skippedOwnReload = false
        var moved: TaskRecord?
        let error = app.attempt { moved = try $0.moveTask(id: taskId, phaseId: phaseId, before: before, force: force) }
        let skipped = skippedOwnReload
        ownWriteVersion = nil
        skippedOwnReload = false
        if skipped, error == nil {
            if let moved, patch(moved, from: from) { return nil }
            load()
        }
        return error
    }

    /// Puts the moved card in its new column; false when the board does not match what was expected.
    private func patch(_ moved: TaskRecord, from: String?) -> Bool {
        guard let from, var source = columns[from], let index = source.firstIndex(where: { $0.id == moved.id }),
              phases.contains(where: { $0.id == moved.phaseId }) else { return false }
        source.remove(at: index)
        columns[from] = source
        var target = columns[moved.phaseId] ?? []
        target.append(moved)
        target.sort { $0.sort < $1.sort }
        columns[moved.phaseId] = target
        return true
    }

    public func cancelMove() {
        pendingMove = nil
    }
    /// Cancels the move an alert was showing; a newer move raised since then stays.
    public func cancelMove(_ shown: PendingMove) {
        if pendingMove == shown { pendingMove = nil }
    }

    /// Moves the selection to the next (`+1`) or previous (`-1`) visible phase, at its end.
    public func shiftPhase(_ delta: Int) {
        guard let selection, let current = location(of: selection),
              let column = phases.firstIndex(where: { $0.id == current.phaseId })
        else { return }
        let target = column + delta
        guard phases.indices.contains(target) else { return }
        move(selection, to: phases[target].id, before: nil)
    }

    /// Moves the selection up (`-1`) or down (`+1`) within its column.
    public func reorder(_ delta: Int) {
        guard let selection, let current = location(of: selection) else { return }
        let column = tasks(in: current.phaseId)
        let target = current.index + delta
        guard column.indices.contains(target) else { return }
        let before: String? = delta > 0
            ? (column.indices.contains(target + 1) ? column[target + 1].id : nil)
            : column[target].id
        move(selection, to: current.phaseId, before: before)
    }

    // MARK: Creating and archiving

    @discardableResult
    public func create(title: String, in phaseId: String) -> TaskRecord? {
        let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty else { return nil }
        var created: TaskRecord?
        if let error = app.attempt({ created = try $0.createTask(scope: scope, title: title, phaseId: phaseId, description: "") }) {
            showFailure(error)
            return nil
        }
        selection = created?.id
        return created
    }

    public func archive(_ taskId: String) {
        if let error = app.attempt({ _ = try $0.archiveTask(id: taskId, force: false) }) {
            if case StrataError.HasDependents(let tasks) = error {
                pendingArchive = PendingArchive(taskId: taskId, dependents: tasks)
            } else {
                showFailure(error)
            }
        }
    }

    public func confirmArchive() {
        guard let pending = pendingArchive else { return }
        pendingArchive = nil
        app.perform { _ = try $0.archiveTask(id: pending.taskId, force: true) }
    }

    public func cancelArchive() {
        pendingArchive = nil
    }

    // MARK: Selection

    /// Selects a task on the board (a click); unknown tasks are ignored.
    public func select(taskId: String) {
        if location(of: taskId) != nil { selection = taskId }
    }

    public func select(_ direction: BoardDirection) {
        guard let selection, let current = location(of: selection),
              let column = phases.firstIndex(where: { $0.id == current.phaseId })
        else {
            selection = phases.lazy.compactMap { self.tasks(in: $0.id).first }.first?.id
            return
        }
        switch direction {
        case .up, .down:
            let list = tasks(in: current.phaseId)
            let target = current.index + (direction == .down ? 1 : -1)
            if list.indices.contains(target) { self.selection = list[target].id }
        case .left, .right:
            let step = direction == .right ? 1 : -1
            var i = column + step
            while phases.indices.contains(i) {
                let list = tasks(in: phases[i].id)
                if !list.isEmpty {
                    self.selection = list[min(current.index, list.count - 1)].id
                    return
                }
                i += step
            }
        }
    }

    // MARK: Helpers

    private func location(of taskId: String) -> (phaseId: String, index: Int)? {
        for (phaseId, list) in columns {
            if let index = list.firstIndex(where: { $0.id == taskId }) { return (phaseId, index) }
        }
        return nil
    }

    private func showFailure(_ error: Error) {
        app.alert = AppAlert(title: L("Couldn't complete that"), message: ErrorText.message(error))
    }
}

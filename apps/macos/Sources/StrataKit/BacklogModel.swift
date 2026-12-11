import Foundation
import Observation

/// How the Backlog groups its tasks.
public enum BacklogGrouping: String, Codable, Sendable, CaseIterable {
    case collection, dueDate, priority
}

public struct BacklogGroup: Identifiable, Equatable {
    public let id: String
    public let title: String
    public var tasks: [TaskRecord]
}

/// The Backlog and Pinned lists of General: tasks of every project (and General's own), grouped.
@MainActor
@Observable
public final class BacklogModel {
    /// Chosen by the view; remembered per session by the session model.
    public var grouping: BacklogGrouping = .collection {
        didSet {
            guard grouping != oldValue else { return }
            app.backlogGrouping = grouping
            rebuild()
        }
    }
    public private(set) var pendingMove: PendingMove?

    @ObservationIgnored private let app: AppModel
    @ObservationIgnored private let pinnedOnly: Bool
    @ObservationIgnored private let now: () -> Date
    @ObservationIgnored private let calendar: Calendar
    @ObservationIgnored private var observer: ReloadObserverToken?
    private var tasks: [TaskRecord] = []
    /// The groups for `grouping`, rebuilt only when the tasks or the grouping change.
    public private(set) var groups: [BacklogGroup] = []
    @ObservationIgnored private var todayString = ""
    @ObservationIgnored private var weekEndString = ""
    @ObservationIgnored private let formatter = DateFormatter()
    private var phasesById: [String: PhaseRecord] = [:]
    private var phasesByScope: [String: [PhaseRecord]] = [:]

    private static let loadSource = "backlog"
    private static let noScope = ""

    public init(app: AppModel, pinnedOnly: Bool, now: @escaping () -> Date = Date.init, calendar: Calendar = .current) {
        self.app = app
        self.pinnedOnly = pinnedOnly
        self.now = now
        self.calendar = calendar
        grouping = app.backlogGrouping
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.timeZone = calendar.timeZone
        formatter.dateFormat = "yyyy-MM-dd"
        load()
        observer = app.addReloadObserver { [weak self] in self?.load() }
    }

    isolated deinit {
        if let observer { app.removeReloadObserver(observer) }
    }

    /// Stops following reloads; call when the list is no longer shown.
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

    /// Reads the tasks; a failure keeps what was showing.
    public func load() {
        do {
            let all = try app.store.listTasks(scope: nil, everywhere: true, pinnedOnly: pinnedOnly)
                .filter { !$0.archived }
            var byScope: [String: [PhaseRecord]] = [:]
            var byId: [String: PhaseRecord] = [:]
            for scope in Set(all.map(\.scope)) {
                let phases = try app.store.phases(scope: scope).sorted { $0.sort < $1.sort }
                byScope[scope ?? Self.noScope] = phases.filter { !$0.hidden }
                for phase in phases { byId[phase.id] = phase }
            }
            tasks = all
            phasesByScope = byScope
            phasesById = byId
            rebuild()
            app.clearLoadFailure(source: Self.loadSource)
        } catch {
            app.reportLoadFailure(error, source: Self.loadSource, title: L("Couldn't load"))
        }
    }

    // MARK: Reading

    /// Recomputes today's bounds and the groups.
    private func rebuild() {
        todayString = string(today)
        weekEndString = string(weekEnd)
        switch grouping {
        case .collection: groups = collectionGroups()
        case .dueDate: groups = dueDateGroups()
        case .priority: groups = priorityGroups()
        }
    }

    /// Every task in the order the groups show them (what ↑/↓ in the panel walks).
    public var orderedTaskIds: [String] { groups.flatMap { $0.tasks.map(\.id) } }

    public func phase(of task: TaskRecord) -> PhaseRecord? { phasesById[task.phaseId] }

    /// The phases a task can be moved to from its chip.
    public func phases(for task: TaskRecord) -> [PhaseRecord] { phasesByScope[task.scope ?? Self.noScope] ?? [] }

    /// Open and past its due date. A task in a done phase is never overdue.
    public func isOverdue(_ task: TaskRecord) -> Bool {
        guard let due = task.dueDate, phase(of: task)?.done != true else { return false }
        return due < todayString
    }

    // MARK: Writing

    /// Moves a task to the end of a phase; a refused rule waits in `pendingMove` for a confirmation.
    public func setPhase(_ taskId: String, phaseId: String) {
        guard let task = tasks.first(where: { $0.id == taskId }), task.phaseId != phaseId else { return }
        if let target = phasesById[phaseId],
           let blockers = try? DoneGuard.blockers(
               store: app.store, taskId: taskId, from: phasesById[task.phaseId], to: target),
           !blockers.isEmpty {
            pendingMove = PendingMove(taskId: taskId, phaseId: phaseId, before: nil, message: "", kind: .dependencies(blockers))
            return
        }
        attemptMove(taskId, phaseId: phaseId)
    }

    private func attemptMove(_ taskId: String, phaseId: String) {
        if let error = app.attempt({ _ = try $0.moveTask(id: taskId, phaseId: phaseId, before: nil, force: false) }) {
            if case StrataError.RuleViolation = error {
                pendingMove = PendingMove(taskId: taskId, phaseId: phaseId, before: nil, message: ErrorText.message(error))
            } else {
                app.alert = AppAlert(title: L("Couldn't complete that"), message: ErrorText.message(error))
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
            attemptMove(move.taskId, phaseId: move.phaseId)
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

    // MARK: Grouping

    private func collectionGroups() -> [BacklogGroup] {
        var groups: [BacklogGroup] = []
        let byScope = Dictionary(grouping: tasks, by: \.scope)
        let collections = app.collections.sorted { $0.sort < $1.sort }
        for collection in collections {
            for project in app.projects where project.collectionId == collection.id {
                guard let list = byScope[project.id] else { continue }
                groups.append(BacklogGroup(
                    id: project.id, title: "\(collection.name) › \(project.name)", tasks: ordered(list)))
            }
        }
        if let loose = byScope[nil] {
            groups.append(BacklogGroup(id: "none", title: L("No project"), tasks: ordered(loose)))
        }
        return groups
    }

    private func dueDateGroups() -> [BacklogGroup] {
        let today = todayString
        let nextWeek = weekEndString
        var buckets: [String: [TaskRecord]] = [:]
        for task in tasks {
            let key: String
            if let due = task.dueDate {
                if isOverdue(task) { key = "overdue" }
                else if due >= nextWeek || due < today { key = "later" }   // done tasks past due are not overdue
                else { key = "week" }
            } else {
                key = "none"
            }
            buckets[key, default: []].append(task)
        }
        let titles = [("overdue", L("Overdue")), ("week", L("This week")), ("later", L("Later on")), ("none", L("No date"))]
        return titles.compactMap { id, title in
            guard let list = buckets[id] else { return nil }
            let sorted = ordered(list).sorted { ($0.dueDate ?? "") < ($1.dueDate ?? "") }
            return BacklogGroup(id: id, title: title, tasks: sorted)
        }
    }

    private func priorityGroups() -> [BacklogGroup] {
        let byPriority = Dictionary(grouping: tasks, by: { Int($0.priority) })
        let titles = [4: L("Urgent"), 3: L("High"), 2: L("Medium"), 1: L("Low"), 0: L("No priority")]
        return [4, 3, 2, 1, 0].compactMap { p in
            byPriority[p].map { BacklogGroup(id: "p\(p)", title: titles[p] ?? "", tasks: ordered($0)) }
        }
    }

    /// Within a group: by project, then the board's order.
    private func ordered(_ list: [TaskRecord]) -> [TaskRecord] {
        list.sorted {
            if $0.scope != $1.scope { return ($0.scope ?? "") < ($1.scope ?? "") }
            return $0.sort < $1.sort
        }
    }

    private var today: Date { calendar.startOfDay(for: now()) }

    /// First day of the next week. Weeks run Monday to Sunday, like the core's `week_bounds`,
    /// whatever the system calendar's first weekday is.
    private var weekEnd: Date {
        var iso = calendar
        iso.firstWeekday = 2
        iso.minimumDaysInFirstWeek = 4
        return iso.dateInterval(of: .weekOfYear, for: now())?.end ?? today.addingTimeInterval(7 * 86_400)
    }

    private func string(_ date: Date) -> String { formatter.string(from: date) }
}

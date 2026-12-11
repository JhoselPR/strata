import Foundation
import Testing
@testable import StrataKit

/// Performance with 10,000 tasks (plan 4a, task 11). Seeding goes through the bridge and takes a
/// while, so these tests only run when `STRATA_PERF=1`:
///
///     STRATA_PERF=1 swift test --package-path apps/macos --filter Performance
///
/// Every number is printed as `PERF <name>: <ms> ms`. The bounds are the global budgets
/// (a view loads in < 100 ms, an action takes < 50 ms) times `slack`: a debug build of the Swift
/// side runs several times slower than release, so the asserted bound is looser than the budget;
/// the printed numbers are the ones to read.
private let enabled = ProcessInfo.processInfo.environment["STRATA_PERF"] == "1"
private let slack = 3.0

private struct Seeded {
    let dir: URL
    let app: AppModel
    let big: ProjectRecord
    let other: [ProjectRecord]
    let heavyTask: String
}

private func ms(_ d: Duration) -> Double {
    Double(d.components.seconds) * 1000 + Double(d.components.attoseconds) / 1e15
}

@MainActor
private func measure(_ name: String, runs: Int = 1, _ body: () -> Void) -> Double {
    var samples: [Double] = []
    for _ in 0..<runs {
        let clock = ContinuousClock()
        let start = clock.now
        body()
        samples.append(ms(start.duration(to: clock.now)))
    }
    samples.sort()
    let median = samples[samples.count / 2]
    print("PERF \(name): \(String(format: "%.1f", median)) ms (max \(String(format: "%.1f", samples.last!)))")
    return median
}

@MainActor
private func seed() throws -> Seeded {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("strata-perf-\(UUID().uuidString)")
    let app = try AppModel(dataDir: dir)
    let store = app.store
    let collections = [
        try store.createCollection(name: "Work", symbol: "tray", color: "#112233"),
        try store.createCollection(name: "Home", symbol: "tray", color: "#112233"),
    ]
    let big = try store.createProject(collectionId: collections[0].id, name: "Big", key: "BIG", symbol: "folder")
    var other: [ProjectRecord] = []
    for (i, key) in ["AAA", "BBB", "CCC"].enumerated() {
        other.append(try store.createProject(
            collectionId: collections[i % 2].id, name: "P\(key)", key: key, symbol: "folder"))
    }
    let people = try (0..<5).map { try store.createPerson(name: "Person \($0)", color: "#445566") }
    // General 1,000 tasks, three small projects 666 each, the big one the rest.
    let plan: [(String?, Int)] = [(nil, 1000), (other[0].id, 666), (other[1].id, 666), (other[2].id, 666), (big.id, 7002)]
    var heavy = ""
    var previous: String?
    for (scope, count) in plan {
        let phases = try store.phases(scope: scope).sorted { $0.sort < $1.sort }
        let labels = try (0..<5).map { try store.createLabel(scope: scope, name: "label\($0)", color: "#778899") }
        for i in 0..<count {
            let task = try store.createTask(
                scope: scope, title: "Task \(i) of \(scope ?? "general")", phaseId: phases[i % phases.count].id,
                description: "Some description for task \(i)")
            if i % 3 == 0 { _ = try store.setTaskLabels(id: task.id, labelIds: [labels[i % 5].id, labels[(i + 1) % 5].id]) }
            if i % 4 == 0 { _ = try store.setTaskDates(id: task.id, start: nil, due: "2026-12-\(String(format: "%02d", 1 + i % 28))") }
            if i % 5 == 0 { _ = try store.setTaskPriority(id: task.id, priority: UInt8(1 + i % 4)) }
            if i % 7 == 0 { _ = try store.setTaskAssignee(id: task.id, personId: people[i % 5].id) }
            if i % 10 == 0 {
                _ = try store.addChecklistItem(taskId: task.id, text: "one")
                _ = try store.addChecklistItem(taskId: task.id, text: "two")
            }
            if i % 50 == 0, let previous, scope == big.id { _ = try? store.addDependency(taskId: task.id, new: .task(taskId: previous)) }
            if i % 50 == 0 { previous = task.id }
            if scope == big.id, i == 5 {
                heavy = task.id
                for n in 0..<30 { _ = try store.setTaskTitle(id: task.id, title: "Heavy v\(n)") }
            }
        }
    }
    app.reload()
    return Seeded(dir: dir, app: app, big: big, other: other, heavyTask: heavy)
}

@MainActor
@Test(.enabled(if: enabled), .timeLimit(.minutes(10)))
func views_and_actions_stay_fast_with_10000_tasks() throws {
    let started = ContinuousClock().now
    let s = try seed()
    defer { try? FileManager.default.removeItem(at: s.dir) }
    print("PERF seeding: \(String(format: "%.0f", ms(started.duration(to: ContinuousClock().now)))) ms")
    let app = s.app
    #expect(try app.store.listTasks(scope: nil, everywhere: true, pinnedOnly: false).count >= 10_000)

    var results: [String: Double] = [:]

    var bigBoard: BoardModel?
    results["board load (big project 7k)"] = measure("board load (big project 7k)") { bigBoard = BoardModel(app: app, scope: s.big.id) }
    var generalBoard: BoardModel?
    results["board load (General 1k)"] = measure("board load (General 1k)") { generalBoard = BoardModel(app: app, scope: nil) }
    _ = generalBoard

    // One card to another phase, including the reload every observer runs (both boards live).
    let board = try #require(bigBoard)
    let phases = board.phases
    let from = try #require(phases.first)
    let to = phases[1]
    var moving = try #require(board.tasks(in: from.id).first).id
    var back = false
    results["board move (reload + 2 boards)"] = measure("board move (reload + 2 boards)", runs: 5) {
        board.move(moving, to: back ? from.id : to.id, before: nil)
        back.toggle()
    }
    moving = ""

    let backlog = BacklogModel(app: app, pinnedOnly: false)
    results["backlog load"] = measure("backlog load") { backlog.load() }
    for grouping in [BacklogGrouping.dueDate, .priority, .collection] {
        results["backlog group \(grouping)"] = measure("backlog group \(grouping)") { backlog.grouping = grouping }
    }
    #expect(!backlog.groups.isEmpty)

    results["board reload (observers)"] = measure("app.reload (3 observers)", runs: 3) { app.reload() }

    // Home summary of the big project: header summary + loading and picking the open tasks.
    results["home summary header"] = measure("home summary header") {
        _ = ProjectHeaderModel.load(app: app, project: s.big, today: ProjectHeaderModel.today())
    }
    results["home summary tasks"] = measure("home summary tasks") {
        let all = (try? app.store.listTasks(scope: s.big.id, everywhere: false, pinnedOnly: false)) ?? []
        let phases = (try? app.store.phases(scope: s.big.id)) ?? []
        _ = ProjectHeaderModel.openTasks(all, phases: phases)
    }

    var detail: TaskDetailModel?
    results["task detail open (30 events)"] = measure("task detail open (30 events)") { detail = TaskDetailModel(app: app, taskId: s.heavyTask) }
    #expect(detail?.history.isEmpty == false)

    for (name, value) in results {
        let isAction = name.contains("move")
        let budget = (isAction ? 50.0 : 100.0) * slack
        #expect(value < budget, "\(name) took \(value) ms (budget \(budget))")
    }
}

/// Where the time goes: store calls on their own, to tell core cost from Swift cost.
@MainActor
@Test(.enabled(if: enabled), .timeLimit(.minutes(10)))
func store_calls_with_10000_tasks() throws {
    let s = try seed()
    defer { try? FileManager.default.removeItem(at: s.dir) }
    let store = s.app.store
    _ = measure("store.listTasks everywhere (~10k)", runs: 3) { _ = try? store.listTasks(scope: nil, everywhere: true, pinnedOnly: false) }
    _ = measure("store.listTasks big project (7k)", runs: 3) { _ = try? store.listTasks(scope: s.big.id, everywhere: false, pinnedOnly: false) }
    _ = measure("store.listTasks General (1k)", runs: 3) { _ = try? store.listTasks(scope: nil, everywhere: false, pinnedOnly: false) }
    _ = measure("store.phases", runs: 3) { _ = try? store.phases(scope: s.big.id) }
    _ = measure("store.labels", runs: 3) { _ = try? store.labels(scope: s.big.id) }
    _ = measure("store.people", runs: 3) { _ = try? store.people() }
    _ = measure("store.projectSummary", runs: 3) { _ = try? store.projectSummary(scope: s.big.id, today: "2026-12-10") }
    _ = measure("store.dataVersion", runs: 3) { _ = try? store.dataVersion() }
    _ = measure("store.task(id:)", runs: 3) { _ = try? store.task(id: s.heavyTask) }
    _ = measure("store.taskHistory (30 events)", runs: 3) { _ = try? store.taskHistory(taskId: s.heavyTask) }
    let events = (try? store.taskHistory(taskId: s.heavyTask)) ?? []
    _ = measure("HistoryText.lines (30 events)", runs: 3) {
        _ = HistoryText.lines(events, taskId: s.heavyTask, context: HistoryContext(phases: [:], labels: [:], people: [:], tasks: [:]))
    }
    _ = measure("store.checklist", runs: 3) { _ = try? store.checklist(taskId: s.heavyTask) }
    _ = measure("store.dependencies", runs: 3) { _ = try? store.dependencies(taskId: s.heavyTask) }
    _ = measure("store.listProjects", runs: 3) { _ = try? store.listProjects(includeArchived: false) }
    _ = measure("store.undoLabel", runs: 3) { _ = try? store.undoLabel() }
}

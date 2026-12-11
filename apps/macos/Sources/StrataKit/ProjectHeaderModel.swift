import Foundation

/// A project link ready to open: only links whose URL parses are kept.
public struct HeaderLink: Equatable, Hashable, Sendable {
    public let title: String
    public let url: URL
}

/// What the project header shows: breadcrumb, description, links and a summary.
public struct ProjectHeaderModel: Equatable {
    public let breadcrumb: String
    public let symbol: String
    public let shortDescription: String
    public let links: [HeaderLink]
    public let summaryLine: String
    /// Done tasks out of all of them ("1 of 4 done"), for Home's project summary.
    public let progressLine: String
    /// The one-line header's summary: open tasks and those due this week, without the next task.
    public var compactSummary: String { summaryLine }
    /// "CX-4 Title", or nil when nothing is pending.
    public let nextTask: String?
    /// Done over total, 0 when the project has no tasks.
    public let progress: Double

    public static let maxDescriptionLength = 140
    /// Links may come from agents: only these schemes are ever opened.
    static let openableSchemes: Set<String> = ["http", "https", "mailto"]

    public init(project: ProjectRecord, collectionName: String?, summary: SummaryRecord?, bundle: Bundle = Strings.bundle) {
        breadcrumb = [collectionName, project.name].compactMap { $0 }.joined(separator: " › ")
        symbol = project.symbol
        shortDescription = Self.shortDescription(of: project.descriptionMd)
        links = project.links.compactMap { link in
            let text = link.url.trimmingCharacters(in: .whitespaces)
            guard let url = URL(string: text), let scheme = url.scheme?.lowercased(),
                  Self.openableSchemes.contains(scheme) else { return nil }
            let title = link.title.trimmingCharacters(in: .whitespaces)
            return HeaderLink(title: title.isEmpty ? (url.host ?? text) : title, url: url)
        }
        let s = summary ?? SummaryRecord(open: 0, dueThisWeek: 0, nextTask: nil, done: 0, total: 0)
        let opens = s.open == 1 ? L("1 open", bundle: bundle) : L("\(Int(s.open)) open", bundle: bundle)
        let dues = s.dueThisWeek == 1 ? L("1 due", bundle: bundle) : L("\(Int(s.dueThisWeek)) due", bundle: bundle)
        summaryLine = L("\(opens) · \(dues) this week", bundle: bundle)
        nextTask = s.nextTask.map { "\($0.displayId) \($0.title)" }
        progress = s.total == 0 ? 0 : Double(s.done) / Double(s.total)
        progressLine = L("\(Int(s.done)) of \(Int(s.total)) done", bundle: bundle)
    }

    /// The project's open tasks (not archived, not in a done phase) in the "next task" order of
    /// the core: those with a due date first, earliest first; then by priority (highest), sort
    /// and phase order. Cut to `limit`.
    public static func openTasks(_ tasks: [TaskRecord], phases: [PhaseRecord], limit: Int = 10) -> [TaskRecord] {
        let byId = Dictionary(phases.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        func phaseSort(_ t: TaskRecord) -> Double { byId[t.phaseId]?.sort ?? .infinity }
        func best(_ a: TaskRecord, _ b: TaskRecord) -> Bool {
            if a.priority != b.priority { return a.priority > b.priority }
            if a.sort != b.sort { return a.sort < b.sort }
            if phaseSort(a) != phaseSort(b) { return phaseSort(a) < phaseSort(b) }
            return a.id < b.id
        }
        let open = tasks.filter { !$0.archived && byId[$0.phaseId]?.done != true }
        let sorted = open.sorted { a, b in
            switch (a.dueDate, b.dueDate) {
            case let (x?, y?): x != y ? x < y : best(a, b)
            case (_?, nil): true
            case (nil, _?): false
            case (nil, nil): best(a, b)
            }
        }
        return Array(sorted.prefix(max(limit, 0)))
    }

    /// First non-empty line without `#` marks, cut to 140 characters.
    static func shortDescription(of markdown: String) -> String {
        for line in markdown.split(whereSeparator: \.isNewline) {
            let text = line.drop(while: { $0 == "#" }).trimmingCharacters(in: .whitespaces)
            if !text.isEmpty { return String(text.prefix(maxDescriptionLength)) }
        }
        return ""
    }

    /// Reads the project's summary and collection from the core. Throws on any failure;
    /// callers decide how to report it.
    public static func load(store: StrataStore, project: ProjectRecord, today: String) throws -> ProjectHeaderModel {
        let summary = try store.projectSummary(scope: project.id, today: today)
        let collection = try store.listCollections().first { $0.id == project.collectionId }
        return ProjectHeaderModel(project: project, collectionName: collection?.name, summary: summary)
    }

    /// Like `load`, but a failure becomes an alert and an empty summary, never silence.
    @MainActor
    public static func load(app: AppModel, project: ProjectRecord, today: String) -> ProjectHeaderModel {
        do {
            let header = try load(store: app.store, project: project, today: today)
            app.clearLoadFailure(source: "project-header")
            return header
        } catch {
            app.reportLoadFailure(error, source: "project-header", title: L("Couldn't load the summary"))
            let name = app.collections.first { $0.id == project.collectionId }?.name
            return ProjectHeaderModel(project: project, collectionName: name, summary: nil)
        }
    }

    /// Today as "YYYY-MM-DD" in the user's local time zone.
    public static func today(now: Date = Date(), timeZone: TimeZone = .current) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.calendar = Calendar(identifier: .gregorian)
        f.timeZone = timeZone
        f.dateFormat = "yyyy-MM-dd"
        return f.string(from: now)
    }
}

import Foundation

/// Names for the ids that appear in history events (id → name; tasks as "CX-3 Title").
public struct HistoryContext: Equatable, Sendable {
    public var phases: [String: String]
    public var labels: [String: String]
    public var people: [String: String]
    public var tasks: [String: String]

    public init(
        phases: [String: String] = [:], labels: [String: String] = [:],
        people: [String: String] = [:], tasks: [String: String] = [:]
    ) {
        self.phases = phases
        self.labels = labels
        self.people = people
        self.tasks = tasks
    }
}

/// One readable line of a task's history.
public struct HistoryLine: Identifiable, Equatable, Sendable {
    public let id: String
    public let text: String
    public let date: Date
    public let byAgent: Bool
}

/// Turns the core's history events into human-readable lines.
public enum HistoryText {
    public static func lines(
        _ events: [HistoryEventRecord], taskId: String, context: HistoryContext,
        bundle: Bundle = Strings.bundle
    ) -> [HistoryLine] {
        let rows = rowIndex(events)
        // A move writes `sort` along with `phase_id`: the move already says it.
        let moved = Set(events.filter { $0.table == "tasks" && $0.field == "phase_id" }.map { "\($0.entityId)|\($0.at)" })
        let formatter = ISO8601DateFormatter()
        let fractional = ISO8601DateFormatter()
        fractional.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return events.enumerated().compactMap { index, e in
            if e.table == "tasks", e.field == "updated_at" { return nil }
            if e.table == "tasks", e.field == "sort", moved.contains("\(e.entityId)|\(e.at)") { return nil }
            guard let text = text(e, taskId: taskId, context: context, rows: rows, bundle: bundle) else { return nil }
            let date = formatter.date(from: e.at) ?? fractional.date(from: e.at) ?? .distantPast
            return HistoryLine(id: "\(index)", text: text, date: date, byAgent: e.origin == "mcp")
        }
    }

    // MARK: - Helpers

    /// Whole rows seen in the events (created or deleted), by entity id.
    private static func rowIndex(_ events: [HistoryEventRecord]) -> [String: [String: Any]] {
        var rows: [String: [String: Any]] = [:]
        for e in events where e.field == "*" {
            if let row = object(e.newJson) ?? object(e.oldJson) { rows[e.entityId] = row }
        }
        return rows
    }

    private static func parse(_ json: String?) -> Any? {
        guard let data = json?.data(using: .utf8) else { return nil }
        return try? JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed])
    }

    private static func object(_ json: String?) -> [String: Any]? { parse(json) as? [String: Any] }
    private static func string(_ json: String?) -> String? { parse(json) as? String }
    private static func bool(_ json: String?) -> Bool? { (parse(json) as? NSNumber)?.boolValue }
    private static func strings(_ json: String?) -> [String] { (parse(json) as? [String]) ?? [] }

    private static func language(_ bundle: Bundle) -> String {
        let name = bundle.bundleURL.lastPathComponent
        if name.hasSuffix(".lproj") { return String(name.dropLast(".lproj".count)) }
        return bundle.preferredLocalizations.first ?? "en"
    }

    /// "12 Dec" for a "yyyy-MM-dd" date (or a timestamp starting with one), in the catalog's language.
    private static func shortDate(_ raw: String, bundle: Bundle) -> String {
        let parser = DateFormatter()
        parser.locale = Locale(identifier: "en_US_POSIX")
        parser.timeZone = TimeZone(identifier: "UTC")
        parser.dateFormat = "yyyy-MM-dd"
        guard let date = parser.date(from: String(raw.prefix(10))) else { return raw }
        let out = DateFormatter()
        out.locale = Locale(identifier: language(bundle))
        out.timeZone = TimeZone(identifier: "UTC")
        out.dateFormat = "d MMM"
        return out.string(from: date).replacingOccurrences(of: ".", with: "")
    }

    private static func priority(_ json: String?, bundle: Bundle) -> String {
        switch (parse(json) as? NSNumber)?.intValue ?? 0 {
        case 1: return L("Priority: low", bundle: bundle)
        case 2: return L("Priority: medium", bundle: bundle)
        case 3: return L("Priority: high", bundle: bundle)
        case 4: return L("Priority: urgent", bundle: bundle)
        default: return L("Priority: none", bundle: bundle)
        }
    }

    private static func dependencyName(_ row: [String: Any]?, context: HistoryContext) -> String? {
        guard let row else { return nil }
        if let t = row["text"] as? String, !t.isEmpty { return t }
        if let id = row["person_id"] as? String, let n = context.people[id] { return n }
        if let id = row["target_task_id"] as? String, let n = context.tasks[id] { return n }
        return nil
    }

    // MARK: - One event

    private static func text(
        _ e: HistoryEventRecord, taskId: String, context: HistoryContext,
        rows: [String: [String: Any]], bundle: Bundle
    ) -> String? {
        switch e.table {
        case "tasks":
            return taskText(e, taskId: taskId, context: context, bundle: bundle)
        case "checklist_items":
            let item = object(e.newJson) ?? object(e.oldJson) ?? rows[e.entityId]
            let name = (item?["text"] as? String) ?? (rows[e.entityId]?["text"] as? String) ?? ""
            if e.field == "*" {
                return e.newJson != nil
                    ? L("Checklist: added “\(name)”", bundle: bundle)
                    : L("Checklist: removed “\(name)”", bundle: bundle)
            }
            if e.field == "done" {
                return bool(e.newJson) == true
                    ? L("Checklist: “\(name)” done", bundle: bundle)
                    : L("Checklist: “\(name)” reopened", bundle: bundle)
            }
            if e.field == "text" {
                return L("Checklist: “\(name)” edited", bundle: bundle)
            }
            return L("Updated", bundle: bundle)
        case "dependencies":
            let name = dependencyName(object(e.newJson) ?? object(e.oldJson) ?? rows[e.entityId], context: context)
            if e.field == "*" {
                let verb = e.newJson != nil
                return name.map {
                    verb ? L("Dependency added: \($0)", bundle: bundle) : L("Dependency removed: \($0)", bundle: bundle)
                } ?? (verb ? L("Dependency added", bundle: bundle) : L("Dependency removed", bundle: bundle))
            }
            if e.field == "resolved_manual" {
                let resolved = bool(e.newJson) == true
                if let name {
                    return resolved
                        ? L("Dependency resolved: \(name)", bundle: bundle)
                        : L("Dependency reopened: \(name)", bundle: bundle)
                }
                return resolved ? L("Dependency resolved", bundle: bundle) : L("Dependency reopened", bundle: bundle)
            }
            return L("Updated", bundle: bundle)
        default:
            return L("Updated", bundle: bundle)
        }
    }

    private static func taskText(
        _ e: HistoryEventRecord, taskId: String, context: HistoryContext, bundle: Bundle
    ) -> String? {
        if e.entityId != taskId {
            if e.field == "phase_id" {
                let task = context.tasks[e.entityId] ?? e.entityId
                let phase = string(e.newJson).flatMap { context.phases[$0] } ?? ""
                return L("\(task) moved to \(phase)", bundle: bundle)
            }
            return nil
        }
        switch e.field {
        case "*":
            return e.newJson != nil ? L("Created", bundle: bundle) : L("Deleted", bundle: bundle)
        case "phase_id":
            let from = string(e.oldJson).flatMap { context.phases[$0] } ?? ""
            let to = string(e.newJson).flatMap { context.phases[$0] } ?? ""
            return L("Moved from \(from) to \(to)", bundle: bundle)
        case "priority":
            return priority(e.newJson, bundle: bundle)
        case "label_ids":
            let names = strings(e.newJson).map { context.labels[$0] ?? $0 }
            let list = names.joined(separator: ", ")
            return names.isEmpty ? L("Labels removed", bundle: bundle) : L("Labels: \(list)", bundle: bundle)
        case "assignee_id":
            guard let id = string(e.newJson) else { return L("Assignee removed", bundle: bundle) }
            let person = context.people[id] ?? id
            return L("Assignee: \(person)", bundle: bundle)
        case "start_date":
            guard let d = string(e.newJson) else { return L("Start date removed", bundle: bundle) }
            let day = shortDate(d, bundle: bundle)
            return L("Start date: \(day)", bundle: bundle)
        case "due_date":
            guard let d = string(e.newJson) else { return L("Due date removed", bundle: bundle) }
            let day = shortDate(d, bundle: bundle)
            return L("Due date: \(day)", bundle: bundle)
        case "pinned":
            return bool(e.newJson) == true ? L("Task pinned", bundle: bundle) : L("Task unpinned", bundle: bundle)
        case "archived_at":
            return e.newJson == nil || e.newJson == "null"
                ? L("Restored", bundle: bundle) : L("Task archived", bundle: bundle)
        case "title":
            let title = string(e.newJson) ?? ""
            return L("Title: “\(title)”", bundle: bundle)
        case "description_md":
            return L("Description changed", bundle: bundle)
        case "sort":
            return L("Reordered", bundle: bundle)
        case "rule_override":
            return L("Moved despite a phase rule", bundle: bundle)
        default:
            return L("Updated", bundle: bundle)
        }
    }
}

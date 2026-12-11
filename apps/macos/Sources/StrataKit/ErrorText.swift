import Foundation

/// User-facing text for core errors, from the catalog.
public enum ErrorText {
    public static func message(_ e: StrataError, bundle: Bundle = Strings.bundle) -> String {
        switch e {
        case .NotFound(let kind, _):
            return L("The item was not found (\(kind)).", bundle: bundle)
        case .Validation(let code, let args, let message):
            guard Strings.lookup("error.\(code)", bundle: bundle) != nil else { return message }
            return Strings.format("error.\(code)", args, bundle: bundle)
        case .InvalidKey(let message), .Other(let message):
            return message
        case .DuplicateKey(let message):
            return L("That key already exists: \(message)", bundle: bundle)
        case .Archived:
            return L("The item is archived.", bundle: bundle)
        case .DependencyCycle:
            return L("That would create a dependency cycle.", bundle: bundle)
        case .HasDependents(let tasks):
            let list = tasks.joined(separator: ", ")
            return L("Other tasks depend on this one: \(list).", bundle: bundle)
        case .CollectionNotEmpty:
            return L("The collection still has projects.", bundle: bundle)
        case .NotArchived:
            return L("The item is not archived.", bundle: bundle)
        case .UndoConflict:
            return L("Can't undo: this changed afterwards (for example, from Claude over MCP).", bundle: bundle)
        case .InUse:
            return L("The data is in use by another operation (for example, a restore). Try again in a moment.", bundle: bundle)
        case .RuleViolation(let violations):
            return violations.map { rule($0, bundle: bundle) }.joined(separator: "\n")
        }
    }

    /// Text for any error; core errors get their catalog message.
    public static func message(_ e: Error) -> String {
        if let e = e as? StrataError { return message(e, bundle: Strings.bundle) }
        return e.localizedDescription
    }

    static func rule(_ v: ViolationRecord, bundle: Bundle) -> String {
        switch v {
        case .onlyFrom(let allowed):
            return Strings.format("rule.only_from", [allowed.joined(separator: ", ")], bundle: bundle)
        case .wipLimit(let limit):
            return Strings.format("rule.wip_limit", [Int(limit)], bundle: bundle)
        case .missingField(let field):
            return Strings.format("rule.missing.\(field)", [], bundle: bundle)
        case .pendingDependencies(let count):
            return Strings.format("rule.pending_dependencies", [Int(count)], bundle: bundle)
        }
    }
}

/// Undo labels from the core: codes get their catalog text, older labels show as stored.
public enum UndoText {
    public static func label(_ raw: String, bundle: Bundle = Strings.bundle) -> String {
        Strings.lookup("undo.\(raw)", bundle: bundle) ?? raw
    }
}

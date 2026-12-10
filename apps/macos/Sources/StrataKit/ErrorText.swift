import Foundation

/// User-facing (Spanish) text for core errors.
public enum ErrorText {
    public static func message(_ e: StrataError) -> String {
        switch e {
        case .NotFound(let kind, _):
            return "No se encontró el elemento (\(kind))."
        case .Validation(_, _, let message), .InvalidKey(let message), .Other(let message):
            return message
        case .DuplicateKey(let message):
            return "Esa clave ya existe: \(message)"
        case .Archived:
            return "El elemento está archivado."
        case .CollectionNotEmpty:
            return "La colección todavía tiene proyectos."
        case .NotArchived:
            return "El elemento no está archivado."
        case .UndoConflict:
            return "No se puede deshacer: esto cambió después (por ejemplo, desde Claude vía MCP)."
        case .InUse:
            return "Los datos están en uso por otra operación (por ejemplo, una restauración). Inténtalo de nuevo en un momento."
        case .RuleViolation(let violations):
            return violations.map { "\($0)" }.joined(separator: "\n")
        }
    }

    /// Text for any error; core errors get their Spanish message.
    public static func message(_ e: Error) -> String {
        if let e = e as? StrataError { return message(e) }
        return e.localizedDescription
    }
}

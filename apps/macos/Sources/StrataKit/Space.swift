/// A place the user works in: the cross-project General space or one project.
public enum Space: Hashable, Codable, Sendable {
    case general
    case project(id: String)

    /// Project id to filter by, `nil` for General (all projects).
    public var scope: String? {
        switch self {
        case .general: nil
        case .project(let id): id
        }
    }
}

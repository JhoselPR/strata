/// A view (tab) of a space. Project and General each have their own set.
public enum SpaceView: String, Codable, Sendable, CaseIterable, Identifiable {
    // Project space.
    case board, calendar, context, notes
    // General space.
    case backlog, generalBoard, generalCalendar, pinned, generalNotes, archived

    public var id: String { rawValue }

    /// The view a space opens on the first time.
    public static func defaults(for space: Space) -> SpaceView {
        switch space {
        case .general: .backlog
        case .project: .board
        }
    }

    /// All the views of a space, in sidebar order.
    public static func views(for space: Space) -> [SpaceView] {
        switch space {
        case .general: [.backlog, .generalBoard, .generalCalendar, .pinned, .generalNotes, .archived]
        case .project: [.board, .calendar, .context, .notes]
        }
    }

    /// The views reachable with ⌘1–4, in order.
    public static func shortcutViews(for space: Space) -> [SpaceView] {
        Array(views(for: space).prefix(4))
    }

    public func belongs(to space: Space) -> Bool {
        Self.views(for: space).contains(self)
    }

    public var title: String {
        switch self {
        case .board, .generalBoard: L("Board")
        case .calendar, .generalCalendar: L("Calendar")
        case .context: L("Context")
        case .notes, .generalNotes: L("Notes")
        case .backlog: L("Backlog")
        case .pinned: L("Pinned")
        case .archived: L("Archived")
        }
    }

    /// SF Symbol name.
    public var symbol: String {
        switch self {
        case .board, .generalBoard: "square.grid.2x2"
        case .calendar, .generalCalendar: "calendar"
        case .context: "doc.text"
        case .notes, .generalNotes: "note.text"
        case .backlog: "tray.full"
        case .pinned: "pin"
        case .archived: "archivebox"
        }
    }
}

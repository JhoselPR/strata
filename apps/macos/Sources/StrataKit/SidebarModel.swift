import Observation

/// Persistent sidebar state: pinned (full width) or collapsed to a narrow bar.
public enum SidebarMode: String, Codable, Sendable {
    case pinned, collapsed
}

/// Sidebar state shared by the window and the menu command.
@MainActor
@Observable
public final class SidebarModel {
    public var mode: SidebarMode
    /// True while the collapsed sidebar floats over the content because of hover.
    public private(set) var isPeeking = false

    public init(mode: SidebarMode = .pinned) {
        self.mode = mode
    }

    /// Switches between pinned and collapsed and drops any peek.
    public func toggle() {
        mode = mode == .pinned ? .collapsed : .pinned
        isPeeking = false
    }

    /// Starts a peek, only meaningful while collapsed.
    public func hoverEntered() {
        if mode == .collapsed { isPeeking = true }
    }

    public func hoverExited() {
        isPeeking = false
    }
}

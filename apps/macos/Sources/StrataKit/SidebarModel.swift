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
    /// While true (a popover is open) the peek does not close on hover exit.
    private var peekHeld = false
    private var exitedWhileHeld = false

    public init(mode: SidebarMode = .pinned) {
        self.mode = mode
    }

    /// Switches between pinned and collapsed and drops any peek.
    public func toggle() {
        mode = mode == .pinned ? .collapsed : .pinned
        isPeeking = false
        // The sidebar view is rebuilt, so a popover hold would never be released.
        peekHeld = false
        exitedWhileHeld = false
    }

    /// Starts a peek, only meaningful while collapsed.
    public func hoverEntered() {
        if mode == .collapsed { isPeeking = true }
    }

    public func hoverExited() {
        if peekHeld {
            exitedWhileHeld = true
        } else {
            isPeeking = false
        }
    }

    /// Keeps the peek open while something anchored to the sidebar (a popover) is
    /// showing. On release the peek closes if the pointer left in the meantime.
    public func holdPeek(_ held: Bool) {
        guard held != peekHeld else { return }
        peekHeld = held
        if held {
            exitedWhileHeld = false
        } else if exitedWhileHeld {
            exitedWhileHeld = false
            isPeeking = false
        }
    }
}

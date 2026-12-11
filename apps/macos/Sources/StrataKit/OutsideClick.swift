import CoreGraphics

/// Decides whether a click outside the side panel should close it.
public enum OutsideClick {
    /// `down`/`up` are in the same space as `panel`. `openCountAtDown`/`openCountNow` tell whether the
    /// click opened a card; `blocked` is true when a popover is open or the window is not key.
    public static func shouldClose(
        down: CGPoint, up: CGPoint, panel: CGRect,
        openCountAtDown: Int, openCountNow: Int, blocked: Bool
    ) -> Bool {
        !blocked
            && !panel.contains(down) && !panel.contains(up)
            && hypot(up.x - down.x, up.y - down.y) < 4
            && openCountAtDown == openCountNow
    }
}

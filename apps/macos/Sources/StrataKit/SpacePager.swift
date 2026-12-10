import CoreGraphics

public enum SwipePhase: Sendable {
    case began, changed, ended, momentum
}

public enum SwipeStep: Sendable, Equatable {
    case next, previous
}

/// Follows a horizontal drag of the sidebar (two fingers or the mouse) and decides, when it
/// ends, whether it changes space (spec §5.4). Deltas are in device direction: moving left
/// gives a negative `deltaX`, which pulls the next space in.
public struct SpacePager: Sendable {
    /// Share of the width past which letting go changes space.
    public static let commitFraction: CGFloat = 0.3
    /// Speed (pt/s) that changes space whatever the distance.
    public static let flickVelocity: CGFloat = 600
    /// Share of the width a flick must have moved in its own direction.
    public static let flickTravel: CGFloat = 0.05
    /// Distance the mouse must move before a drag starts, so clicks stay clicks.
    public static let mouseSlop: CGFloat = 8

    private enum Axis { case horizontal, vertical }

    private let width: CGFloat
    private let canPrevious: Bool
    private let canNext: Bool
    private var axis: Axis?
    private var sumX: CGFloat = 0

    /// −1…1; negative pulls the next space in, positive the previous one.
    public private(set) var progress: CGFloat = 0

    public init(width: CGFloat, canPrevious: Bool, canNext: Bool) {
        self.width = max(width, 1)
        self.canPrevious = canPrevious
        self.canNext = canNext
    }

    public mutating func begin() {
        axis = nil
        sumX = 0
        progress = 0
    }

    /// A gesture whose first movement is vertical is left alone (it is a scroll).
    public mutating func drag(deltaX: CGFloat, deltaY: CGFloat) {
        if axis == nil, deltaX != 0 || deltaY != 0 {
            axis = abs(deltaY) > abs(deltaX) ? .vertical : .horizontal
        }
        guard axis == .horizontal else { return }
        sumX += deltaX
        var p = min(max(sumX / width, -1), 1)
        // Nothing on that side: the sidebar gives a little and comes back.
        if (p < 0 && !canNext) || (p > 0 && !canPrevious) { p /= 3 }
        progress = p
    }

    /// Where the gesture lands: a step, or nil to go back. Always leaves `progress` at 0.
    public mutating func end(velocityX: CGFloat) -> SwipeStep? {
        defer { begin() }
        guard axis == .horizontal else { return nil }
        let step: SwipeStep?
        // A flick must also have travelled a little its own way: going out and coming back
        // to the start while still moving is a cancel, not a step the other way.
        if abs(velocityX) >= Self.flickVelocity, abs(progress) >= Self.flickTravel,
           (velocityX < 0) == (progress < 0) {
            step = velocityX < 0 ? .next : .previous
        } else if abs(progress) >= Self.commitFraction {
            step = progress < 0 ? .next : .previous
        } else {
            step = nil
        }
        switch step {
        case .next: return canNext ? .next : nil
        case .previous: return canPrevious ? .previous : nil
        case nil: return nil
        }
    }
}

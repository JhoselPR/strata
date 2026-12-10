import CoreGraphics

public enum SwipePhase: Sendable {
    case began, changed, ended, momentum
}

public enum SwipeStep: Sendable {
    case next, previous
}

/// Turns a stream of two-finger scroll deltas into at most one step per gesture.
/// Deltas are in device direction: fingers moving left give negative `deltaX`.
public struct SwipeAccumulator: Sendable {
    public static let threshold: CGFloat = 80

    private var sumX: CGFloat = 0
    private var sumY: CGFloat = 0
    private var fired = false

    public init() {}

    public mutating func feed(deltaX: CGFloat, deltaY: CGFloat, phase: SwipePhase) -> SwipeStep? {
        switch phase {
        case .momentum:
            return nil
        case .ended:
            reset()
            return nil
        case .began:
            reset()
        case .changed:
            break
        }
        guard !fired else { return nil }
        sumX += deltaX
        sumY += deltaY
        guard abs(sumX) > abs(sumY), abs(sumX) > Self.threshold else { return nil }
        fired = true
        return sumX < 0 ? .next : .previous
    }

    private mutating func reset() {
        sumX = 0
        sumY = 0
        fired = false
    }
}

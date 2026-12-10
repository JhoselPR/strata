import CoreGraphics

/// How the space selector lays out one dot per project in the room it has (spec §5.4):
/// ideal spacing when they fit, tighter (never under 4 pt) when crowded, and a scroll that
/// keeps the current space visible when not even that fits. The current project is drawn
/// as its icon, wider than a dot.
public struct DotLayout: Equatable, Sendable {
    public static let idealSpacing: CGFloat = 10
    public static let minimumSpacing: CGFloat = 4

    public var spacing: CGFloat
    /// True when the dots need more room than `width`, even at the minimum spacing.
    public var scrolls: Bool
    /// How far the row is shifted so the current space stays centred (0 without scrolling).
    public var offset: CGFloat
    public var count: Int
    public var current: Int?
    public var dot: CGFloat
    public var icon: CGFloat

    public static func make(count: Int, current: Int?, width: CGFloat,
                            dot: CGFloat = 6, icon: CGFloat = 18) -> DotLayout {
        var l = DotLayout(spacing: idealSpacing, scrolls: false, offset: 0,
                          count: count, current: current, dot: dot, icon: icon)
        guard count > 1 else { return l }
        let items = l.itemsWidth
        let gaps = CGFloat(count - 1)
        if items + gaps * idealSpacing <= width { return l }
        let fitted = (width - items) / gaps
        if fitted >= minimumSpacing {
            l.spacing = fitted
            return l
        }
        l.spacing = minimumSpacing
        l.scrolls = true
        if let current {
            l.offset = min(max(l.center(of: current) - width / 2, 0), l.totalWidth - width)
        }
        return l
    }

    private var itemsWidth: CGFloat {
        CGFloat(count) * dot + (current != nil && count > 0 ? icon - dot : 0)
    }

    private func width(of index: Int) -> CGFloat { index == current ? icon : dot }

    /// Width of the whole row.
    public var totalWidth: CGFloat {
        count == 0 ? 0 : itemsWidth + CGFloat(count - 1) * spacing
    }

    /// Centre of item `index`, from the row's leading edge (before `offset`).
    public func center(of index: Int) -> CGFloat {
        var x: CGFloat = 0
        for i in 0..<index { x += width(of: i) + spacing }
        return x + width(of: index) / 2
    }
}

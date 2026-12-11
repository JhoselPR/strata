import SwiftUI

/// The base's motion (spec §5.7). With Reduce Motion, movements become 0.15 s fades.
enum Motion {
    static let reducedFade: Animation = .easeInOut(duration: 0.15)

    static func spaceSlide(reduce: Bool) -> Animation {
        reduce ? reducedFade : .spring(duration: 0.45, bounce: 0)
    }
    /// Switching space without a gesture: the sidebar, the gradient and the card fade together.
    static let spaceSwitch: Animation = .easeInOut(duration: 0.3)
    static let disclosure: Animation = .easeInOut(duration: 0.3)
    static let sidebarToggle: Animation = .easeInOut(duration: 0.3)
    static let peek: Animation = .easeOut(duration: 0.2)
    static let viewSwitch: Animation = .easeInOut(duration: 0.2)
    static let panel: Animation = .easeOut(duration: 0.25)

    /// A movement, or a short fade with Reduce Motion.
    static func move(_ animation: Animation, reduce: Bool) -> Animation {
        reduce ? reducedFade : animation
    }

    /// Slides in from `edge`, or only fades with Reduce Motion.
    static func slide(from edge: Edge, reduce: Bool) -> AnyTransition {
        reduce ? .opacity : .move(edge: edge).combined(with: .opacity)
    }
}

import SwiftUI
import AppKit
import StrataKit

/// Background view that turns horizontal two-finger swipes into space steps.
/// Vertical scrolling is passed on, so lists above it still scroll.
struct SwipeCatcher: NSViewRepresentable {
    var onStep: (SwipeStep) -> Void

    func makeNSView(context: Context) -> CatcherView {
        let view = CatcherView()
        view.onStep = onStep
        return view
    }

    func updateNSView(_ view: CatcherView, context: Context) {
        view.onStep = onStep
    }

    final class CatcherView: NSView {
        var onStep: (SwipeStep) -> Void = { _ in }
        private var accumulator = SwipeAccumulator()

        override func scrollWheel(with event: NSEvent) {
            let phase: SwipePhase
            if !event.momentumPhase.isEmpty {
                phase = .momentum
            } else if event.phase.contains(.began) || event.phase.contains(.mayBegin) {
                phase = .began
            } else if event.phase.contains(.changed) {
                phase = .changed
            } else if event.phase.contains(.ended) || event.phase.contains(.cancelled) {
                phase = .ended
            } else {
                // A plain mouse wheel has no phases: not a swipe.
                super.scrollWheel(with: event)
                return
            }
            // scrollingDeltaX follows the system's natural-scrolling setting; undo it
            // so that fingers moving left always give a negative value.
            let sign: CGFloat = event.isDirectionInvertedFromDevice ? 1 : -1
            let dx = event.scrollingDeltaX * sign
            let dy = event.scrollingDeltaY * sign
            if let step = accumulator.feed(deltaX: dx, deltaY: dy, phase: phase) {
                onStep(step)
            }
            // Keep vertical scrolling working underneath.
            if abs(event.scrollingDeltaY) >= abs(event.scrollingDeltaX) || phase == .momentum {
                super.scrollWheel(with: event)
            }
        }
    }
}

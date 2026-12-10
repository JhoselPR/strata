import SwiftUI
import AppKit
import StrataKit

/// Turns horizontal two-finger swipes over its area into space steps.
///
/// It reads scroll events through a local monitor, before any view gets them:
/// a scroll view inside the area (General's collection tree) would otherwise take
/// them, and a background view never sees what a view above it handles.
/// Vertical scrolling and plain mouse wheels go on untouched.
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

    static func dismantleNSView(_ view: CatcherView, coordinator: ()) {
        view.stopMonitoring()
    }

    final class CatcherView: NSView {
        var onStep: (SwipeStep) -> Void = { _ in }
        private var accumulator = SwipeAccumulator()
        private var monitor: Any?

        /// Timestamp of the last event a catcher took: the peeked sidebar lies over
        /// the collapsed bar, and one event must count once.
        private static var lastTaken: TimeInterval = -1

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if window == nil { stopMonitoring() } else { startMonitoring() }
        }

        private func startMonitoring() {
            guard monitor == nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self] event in
                guard let self else { return event }
                return self.handle(event) ? nil : event
            }
        }

        func stopMonitoring() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }

        /// True when the event was a horizontal swipe step and must not go further.
        func handle(_ event: NSEvent) -> Bool {
            guard event.window === window, let sample = ScrollSample(event) else { return false }
            return take(sample)
        }

        /// Feeds a scroll over this window to the swipe; true when it must not go further.
        func take(_ sample: ScrollSample) -> Bool {
            guard !isHiddenOrHasHiddenAncestor, sample.timestamp != Self.lastTaken,
                  visibleRect.contains(convert(sample.locationInWindow, from: nil)) else { return false }
            Self.lastTaken = sample.timestamp
            if let step = accumulator.feed(deltaX: sample.deltaX, deltaY: sample.deltaY, phase: sample.phase) {
                onStep(step)
            }
            // Vertical scrolling and momentum carry on to the views underneath.
            let vertical = abs(sample.deltaY) >= abs(sample.deltaX)
            return !(vertical || sample.phase == .momentum)
        }
    }
}

/// What the catcher needs from a trackpad scroll event.
struct ScrollSample {
    var locationInWindow: NSPoint
    var phase: SwipePhase
    /// Device direction: fingers moving left give a negative value.
    var deltaX: CGFloat
    var deltaY: CGFloat
    var timestamp: TimeInterval

    /// nil for a plain mouse wheel, which has no phases and is never a swipe.
    init?(_ event: NSEvent) {
        if !event.momentumPhase.isEmpty {
            phase = .momentum
        } else if event.phase.contains(.began) || event.phase.contains(.mayBegin) {
            phase = .began
        } else if event.phase.contains(.changed) {
            phase = .changed
        } else if event.phase.contains(.ended) || event.phase.contains(.cancelled) {
            phase = .ended
        } else {
            return nil
        }
        // scrollingDeltaX follows the system's natural-scrolling setting; undo it.
        let sign: CGFloat = event.isDirectionInvertedFromDevice ? 1 : -1
        locationInWindow = event.locationInWindow
        deltaX = event.scrollingDeltaX * sign
        deltaY = event.scrollingDeltaY * sign
        timestamp = event.timestamp
    }

    init(location: NSPoint, phase: SwipePhase, deltaX: CGFloat, deltaY: CGFloat, timestamp: TimeInterval) {
        self.locationInWindow = location
        self.phase = phase
        self.deltaX = deltaX
        self.deltaY = deltaY
        self.timestamp = timestamp
    }
}

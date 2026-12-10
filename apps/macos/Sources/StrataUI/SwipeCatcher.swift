import SwiftUI
import AppKit
import StrataKit

/// Feeds horizontal two-finger swipes over its area to a `SpacePager`: the progress while the
/// fingers move, and a space step (or none) when they lift.
///
/// It reads scroll events through a local monitor, before any view gets them:
/// a scroll view inside the area (General's collection tree) would otherwise take
/// them, and a background view never sees what a view above it handles.
/// Vertical scrolling and plain mouse wheels go on untouched.
struct SwipeCatcher: NSViewRepresentable {
    /// A fresh pager for each gesture (width and which neighbours exist right now).
    var makePager: () -> SpacePager = { SpacePager(width: 260, canPrevious: true, canNext: true) }
    var onProgress: (CGFloat) -> Void = { _ in }
    /// Where the gesture landed; without it, progress goes back to 0 and a step is reported.
    var onEnd: ((SwipeStep?) -> Void)? = nil
    var onStep: (SwipeStep) -> Void = { _ in }

    func makeNSView(context: Context) -> CatcherView {
        let view = CatcherView()
        updateNSView(view, context: context)
        return view
    }

    func updateNSView(_ view: CatcherView, context: Context) {
        view.makePager = makePager
        view.onProgress = onProgress
        view.onEnd = onEnd
        view.onStep = onStep
    }

    static func dismantleNSView(_ view: CatcherView, coordinator: ()) {
        view.stopMonitoring()
    }

    final class CatcherView: NSView {
        var onStep: (SwipeStep) -> Void = { _ in }
        var onProgress: (CGFloat) -> Void = { _ in }
        var onEnd: ((SwipeStep?) -> Void)?
        var makePager: () -> SpacePager = { SpacePager(width: 260, canPrevious: true, canNext: true) }
        private var pager: SpacePager?
        /// Last horizontal speed seen, pt/s, for a flick at the end.
        private var velocityX: CGFloat = 0
        private var lastTime: TimeInterval?
        private var monitor: Any?

        /// Timestamp of the last event a catcher took: the peeked sidebar lies over
        /// the collapsed bar, and one event must count once.
        private static var lastTaken: TimeInterval = -1
        /// A pause longer than this before lifting makes the last speed stale.
        static let staleVelocity: TimeInterval = 0.08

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
            cancelGesture()
        }

        /// Ends a gesture that will never see its `.ended` (the catcher went away or hid),
        /// so the rail goes back to rest.
        func cancelGesture() {
            guard pager != nil else { return }
            pager = nil
            if let onEnd { onEnd(nil) } else { onProgress(0) }
        }

        /// True when the event was a horizontal swipe step and must not go further.
        func handle(_ event: NSEvent) -> Bool {
            guard event.window === window, let sample = ScrollSample(event) else { return false }
            return take(sample)
        }

        /// Feeds a scroll over this window to the swipe; true when it must not go further.
        func take(_ sample: ScrollSample) -> Bool {
            if isHiddenOrHasHiddenAncestor { cancelGesture() }
            guard !isHiddenOrHasHiddenAncestor, sample.timestamp != Self.lastTaken,
                  visibleRect.contains(convert(sample.locationInWindow, from: nil)) else { return false }
            Self.lastTaken = sample.timestamp
            switch sample.phase {
            case .began:
                pager = makePager()
                pager?.begin()
                velocityX = 0
                lastTime = sample.timestamp
                feed(sample)
            case .changed:
                if pager == nil { pager = makePager(); pager?.begin() }
                feed(sample)
            case .ended:
                if var p = pager {
                    // Fingers that rested before lifting carry no speed.
                    if let last = lastTime, sample.timestamp - last > Self.staleVelocity { velocityX = 0 }
                    let step = p.end(velocityX: velocityX)
                    pager = nil
                    if let onEnd {
                        onEnd(step)
                    } else {
                        onProgress(0)
                        if let step { onStep(step) }
                    }
                }
            case .momentum:
                break
            }
            // Vertical scrolling and momentum carry on to the views underneath.
            let vertical = abs(sample.deltaY) >= abs(sample.deltaX)
            return !(vertical || sample.phase == .momentum)
        }

        private func feed(_ sample: ScrollSample) {
            guard var p = pager else { return }
            p.drag(deltaX: sample.deltaX, deltaY: sample.deltaY)
            if let last = lastTime, sample.timestamp > last, sample.deltaX != 0 {
                velocityX = sample.deltaX / CGFloat(sample.timestamp - last)
            }
            lastTime = sample.timestamp
            pager = p
            onProgress(p.progress)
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

import AppKit
import Testing
@testable import StrataUI
import StrataKit

/// Swipes are read by the catcher before any view underneath (General's tree is a
/// scroll view, which used to swallow them). These drive its decision with
/// trackpad samples over a real window.
@MainActor
struct SwipeCatcherTests {
    private let window: NSWindow
    private let catcher = SwipeCatcher.CatcherView(frame: NSRect(x: 0, y: 0, width: 260, height: 400))
    /// Timestamps must differ between tests: the catchers share the last one taken.
    private static var clock: TimeInterval = 1_000

    init() {
        window = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 600, height: 400),
                          styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView?.addSubview(catcher)
    }

    /// A gesture's samples (fingers left: negative dx), at a point of the catcher.
    private func gesture(dx: CGFloat, dy: CGFloat = 0) -> [ScrollSample] {
        [(SwipePhase.began, 0.0), (.changed, 0.5), (.changed, 0.5), (.ended, 0.0)].map { phase, share in
            Self.clock += 0.01
            return ScrollSample(location: NSPoint(x: 100, y: 200), phase: phase,
                                deltaX: dx * share, deltaY: dy * share, timestamp: Self.clock)
        }
    }

    @Test func horizontal_swipe_steps_once_and_is_consumed() {
        var steps: [SwipeStep] = []
        var progress: [CGFloat] = []
        catcher.onStep = { steps.append($0) }
        catcher.onProgress = { progress.append($0) }
        let consumed = gesture(dx: -150).map { catcher.take($0) }
        #expect(steps == [.next]) // once, when the fingers lift
        #expect(consumed[1] && consumed[2])
        #expect(progress.contains { $0 < -0.5 }) // the sidebar followed the fingers
        #expect(progress.last == 0)
    }

    @Test func a_short_swipe_goes_back() {
        var steps: [SwipeStep] = []
        catcher.onStep = { steps.append($0) }
        // Slow: one sample per second, so it is not a flick.
        let samples = [(SwipePhase.began, 0.0), (.changed, -20.0), (.changed, -20.0), (.ended, 0.0)].map { phase, dx in
            Self.clock += 1
            return ScrollSample(location: NSPoint(x: 100, y: 200), phase: phase, deltaX: dx, deltaY: 0, timestamp: Self.clock)
        }
        for sample in samples { _ = catcher.take(sample) }
        #expect(steps.isEmpty)
    }

    @Test func vertical_scroll_passes_on_and_never_steps() {
        var steps: [SwipeStep] = []
        catcher.onStep = { steps.append($0) }
        let consumed = gesture(dx: 10, dy: 150).map { catcher.take($0) }
        #expect(steps.isEmpty)
        #expect(!consumed.contains(true))
    }

    @Test func overlapping_catchers_count_a_swipe_once() {
        var steps: [SwipeStep] = []
        let over = SwipeCatcher.CatcherView(frame: catcher.frame)
        window.contentView?.addSubview(over)
        catcher.onStep = { steps.append($0) }
        over.onStep = { steps.append($0) }
        for sample in gesture(dx: 150) {
            _ = over.take(sample)
            _ = catcher.take(sample)
        }
        #expect(steps == [.previous])
    }

    @Test func a_hidden_catcher_takes_nothing() {
        var steps: [SwipeStep] = []
        catcher.onStep = { steps.append($0) }
        catcher.isHidden = true
        let consumed = gesture(dx: -150).map { catcher.take($0) }
        #expect(steps.isEmpty)
        #expect(!consumed.contains(true))
    }
}

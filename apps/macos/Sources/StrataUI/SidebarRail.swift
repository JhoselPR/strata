import SwiftUI
import AppKit
import StrataKit

/// The space-specific part of the sidebar, on a rail: while a swipe or a mouse drag is going
/// on, the current page follows it and the real neighbour slides in beside it (spec §5.4).
struct SidebarRail<Page: View>: View {
    @Bindable var spaces: SpacesModel
    @ViewBuilder var page: (Space, _ isCurrent: Bool) -> Page

    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var mousePager: SpacePager?
    /// Resets by itself when the drag ends or is cancelled (SwiftUI skips onEnded on cancel).
    @GestureState private var dragging = false
    /// The closed hand is on the cursor stack (pushed once per drag, popped once).
    @State private var cursorPushed = false
    @State private var lastTranslation: CGFloat = 0

    private var width: CGFloat { SidebarMetrics.width }

    var body: some View {
        let progress = spaces.pageProgress
        ZStack(alignment: .topLeading) {
            page(spaces.current, true)
                .frame(width: width)
                .offset(x: progress * width)
                // A switch without a gesture fades with the gradient and the card.
                .id(spaces.current)
                .transition(.opacity)
            if progress < 0, let next = spaces.neighbor(.next) {
                page(next, false)
                    .frame(width: width)
                    .offset(x: (1 + progress) * width)
                    .allowsHitTesting(false)
            } else if progress > 0, let previous = spaces.neighbor(.previous) {
                page(previous, false)
                    .frame(width: width)
                    .offset(x: (progress - 1) * width)
                    .allowsHitTesting(false)
            }
        }
        .animation(Motion.spaceSwitch, value: spaces.current)
        .frame(width: width, alignment: .topLeading)
        .frame(maxHeight: .infinity, alignment: .top)
        .clipped()
        .contentShape(Rectangle())
        // Mouse: drag the content sideways. Clicks never start it (slop), nor vertical drags.
        // Simultaneous, not high priority: a high-priority drag keeps the tree's rows from lifting.
        .simultaneousGesture(
            DragGesture(minimumDistance: SpacePager.mouseSlop)
                .updating($dragging) { _, state, _ in state = true }
                .onChanged { value in
                    if mousePager == nil {
                        spaces.settle()
                        mousePager = Self.pager(for: spaces)
                        mousePager?.begin()
                        lastTranslation = 0
                        // The first move decides the axis.
                        mousePager?.drag(deltaX: value.translation.width, deltaY: value.translation.height)
                    } else {
                        mousePager?.drag(deltaX: value.translation.width - lastTranslation, deltaY: 0)
                    }
                    lastTranslation = value.translation.width
                    spaces.pageProgress = mousePager?.progress ?? 0
                    // The drag is a horizontal one: the content is in the hand.
                    if !cursorPushed, (mousePager?.progress ?? 0) != 0 {
                        NSCursor.closedHand.push()
                        cursorPushed = true
                    }
                }
                .onEnded { value in
                    let step = mousePager?.end(velocityX: value.velocity.width)
                    mousePager = nil
                    releaseCursor()
                    Self.finish(step, spaces: spaces, reduce: reduce)
                }
        )
        // A drag cut short (the sidebar hid, a sheet opened) never reaches onEnded.
        .onChange(of: dragging) { _, now in if !now { cancelMouseDrag() } }
        .onDisappear { cancelMouseDrag() }
    }

    private func releaseCursor() {
        guard cursorPushed else { return }
        NSCursor.pop()
        cursorPushed = false
    }

    private func cancelMouseDrag() {
        releaseCursor()
        guard mousePager != nil else { return }
        mousePager = nil
        Self.finish(nil, spaces: spaces, reduce: reduce)
    }

    /// A pager for one gesture, knowing which neighbours exist right now.
    static func pager(for spaces: SpacesModel) -> SpacePager {
        SpacePager(width: SidebarMetrics.width, canPrevious: spaces.neighbor(.previous) != nil,
                   canNext: spaces.neighbor(.next) != nil)
    }

    /// Lands the rail: slides on to the neighbour and switches, or springs back.
    static func finish(_ step: SwipeStep?, spaces: SpacesModel, reduce: Bool = false) {
        let spring = Motion.spaceSlide(reduce: reduce)
        guard let step, spaces.neighbor(step) != nil else {
            withAnimation(spring) { spaces.pageProgress = 0 }
            return
        }
        let token = spaces.beginLanding(step)
        withAnimation(spring, completionCriteria: .logicallyComplete) {
            spaces.pageProgress = step == .next ? -1 : 1
        } completion: {
            // The rail already shows the neighbour and the window its gradient: switch space,
            // theme and rail together, without animation, so nothing jumps. Newer input may
            // have settled this landing already; then this does nothing.
            var still = Transaction()
            still.disablesAnimations = true
            withTransaction(still) { spaces.land(token) }
        }
    }
}

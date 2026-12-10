import SwiftUI
import StrataKit

/// The space-specific part of the sidebar, on a rail: while a swipe or a mouse drag is going
/// on, the current page follows it and the real neighbour slides in beside it (spec §5.4).
struct SidebarRail<Page: View>: View {
    @Bindable var spaces: SpacesModel
    @ViewBuilder var page: (Space, _ isCurrent: Bool) -> Page

    @State private var mousePager: SpacePager?
    @State private var lastTranslation: CGFloat = 0

    private var width: CGFloat { SidebarMetrics.width }

    var body: some View {
        let progress = spaces.pageProgress
        ZStack(alignment: .topLeading) {
            page(spaces.current, true)
                .frame(width: width)
                .offset(x: progress * width)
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
        .frame(width: width, alignment: .topLeading)
        .frame(maxHeight: .infinity, alignment: .top)
        .clipped()
        .contentShape(Rectangle())
        // Mouse: drag the content sideways. Clicks never start it (slop), nor vertical drags.
        .highPriorityGesture(
            DragGesture(minimumDistance: SpacePager.mouseSlop)
                .onChanged { value in
                    if mousePager == nil {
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
                }
                .onEnded { value in
                    let step = mousePager?.end(velocityX: value.velocity.width)
                    mousePager = nil
                    Self.finish(step, spaces: spaces)
                }
        )
    }

    /// A pager for one gesture, knowing which neighbours exist right now.
    static func pager(for spaces: SpacesModel) -> SpacePager {
        SpacePager(width: SidebarMetrics.width, canPrevious: spaces.neighbor(.previous) != nil,
                   canNext: spaces.neighbor(.next) != nil)
    }

    /// Lands the rail: slides on to the neighbour and switches, or springs back.
    static func finish(_ step: SwipeStep?, spaces: SpacesModel) {
        let spring = Animation.spring(duration: 0.45, bounce: 0)
        guard let step, spaces.neighbor(step) != nil else {
            withAnimation(spring) { spaces.pageProgress = 0 }
            return
        }
        withAnimation(spring, completionCriteria: .logicallyComplete) {
            spaces.pageProgress = step == .next ? -1 : 1
        } completion: {
            var still = Transaction()
            still.disablesAnimations = true
            withTransaction(still) {
                spaces.handle(step)
                spaces.pageProgress = 0
            }
        }
    }
}

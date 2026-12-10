import CoreGraphics
import Observation

/// The spaces available (General plus one per active project) and which one is current.
@MainActor
@Observable
public final class SpacesModel {
    private let app: AppModel
    /// The selected space. Reset to General as soon as its project disappears.
    public private(set) var current: Space = .general {
        didSet { if current != oldValue { onShow?(current) } }
    }

    /// Told as soon as the current space changes, in the same update (the window's theme
    /// follows it, so a swipe's landing never shows the old gradient for a frame).
    @ObservationIgnored public var onShow: ((Space) -> Void)?

    /// A swipe's step waiting for its animation to finish, and the token of that landing.
    public private(set) var pendingStep: SwipeStep?
    @ObservationIgnored private var landingToken = 0

    public init(app: AppModel) {
        self.app = app
        app.addReloadObserver { [weak self] in self?.normalize() }
    }

    private func normalize() {
        if !ordered.contains(current) { current = .general }
        if let id = homeProject, !app.projects.contains(where: { $0.id == id }) { homeProject = nil }
    }

    /// The project whose summary General's card shows (a single click in Home's tree);
    /// nil shows General's view.
    public private(set) var homeProject: String?

    /// Shows a project's summary in Home. Ignores projects that are not active, and calls made
    /// outside Home (a double click's second tap can arrive after the space opened).
    public func showInHome(_ projectId: String) {
        guard current == .general, app.projects.contains(where: { $0.id == projectId }) else { return }
        homeProject = projectId
    }

    public func closeHomeSummary() { homeProject = nil }

    /// Shows a view of the current space; in Home this closes a project's summary.
    /// The one way in for the sidebar rows, the hidden bar and ⌘1–4.
    public func showView(_ view: SpaceView) {
        app.setView(view, for: current)
        if current == .general { homeProject = nil }
    }

    /// How far the sidebar is dragged toward a neighbour (`SpacePager.progress`), for the
    /// window's gradient; 0 when no drag is going on.
    public var pageProgress: CGFloat = 0

    /// The space a step would land on, or nil at either end.
    public func neighbor(_ step: SwipeStep) -> Space? {
        let spaces = ordered
        guard let i = spaces.firstIndex(of: current) else { return nil }
        let j = step == .next ? i + 1 : i - 1
        return spaces.indices.contains(j) ? spaces[j] : nil
    }

    public var canSelectPrevious: Bool { ordered.first != current }
    public var canSelectNext: Bool { ordered.last != current }

    /// General first, then pinned projects, then the rest, each in `list_projects` order.
    public var ordered: [Space] {
        let pinned = app.projects.filter(\.pinned)
        let rest = app.projects.filter { !$0.pinned }
        return [.general] + (pinned + rest).map { .project(id: $0.id) }
    }

    /// Ignores spaces that do not exist.
    public func select(_ space: Space) {
        settle()
        guard ordered.contains(space) else { return }
        // Choosing a space (Home included) leaves Home's summary behind.
        homeProject = nil
        current = space
    }

    public func selectNext() { settle(); move(by: 1) }
    public func selectPrevious() { settle(); move(by: -1) }

    /// A swipe committed `step` and its rail is sliding there; returns the token `land` needs.
    public func beginLanding(_ step: SwipeStep) -> Int {
        landingToken += 1
        pendingStep = step
        return landingToken
    }

    /// The landing's animation finished: switch space and put the rail back at rest.
    /// Does nothing if that landing was already settled by newer input.
    public func land(_ token: Int) {
        guard token == landingToken, let step = pendingStep else { return }
        pendingStep = nil
        pageProgress = 0
        move(by: step == .next ? 1 : -1)
    }

    /// Finishes a landing still in flight at once (new input arrived: a gesture, a key, a click).
    public func settle() {
        if pendingStep != nil { land(landingToken) }
    }

    public func handle(_ step: SwipeStep) {
        switch step {
        case .next: selectNext()
        case .previous: selectPrevious()
        }
    }

    public func project(for space: Space) -> ProjectRecord? {
        guard let id = space.scope else { return nil }
        return app.projects.first { $0.id == id }
    }

    /// Display name: the project's name, or "General".
    public func name(of space: Space) -> String {
        project(for: space)?.name ?? L("General")
    }

    /// Name of the collection a project space belongs to; nil for General.
    public func collectionName(of space: Space) -> String? {
        guard let collectionId = project(for: space)?.collectionId else { return nil }
        return app.collections.first { $0.id == collectionId }?.name
    }

    private func move(by offset: Int) {
        let spaces = ordered
        guard let i = spaces.firstIndex(of: current) else { return }
        let j = min(max(i + offset, 0), spaces.count - 1)
        current = spaces[j]
    }
}

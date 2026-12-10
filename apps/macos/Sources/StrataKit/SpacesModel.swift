import CoreGraphics
import Observation

/// The spaces available (General plus one per active project) and which one is current.
@MainActor
@Observable
public final class SpacesModel {
    private let app: AppModel
    /// The selected space. Reset to General as soon as its project disappears.
    public private(set) var current: Space = .general

    public init(app: AppModel) {
        self.app = app
        app.addReloadObserver { [weak self] in self?.normalize() }
    }

    private func normalize() {
        if !ordered.contains(current) { current = .general }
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
        if ordered.contains(space) { current = space }
    }

    public func selectNext() { move(by: 1) }
    public func selectPrevious() { move(by: -1) }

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

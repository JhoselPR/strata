import Observation

/// The spaces available (General plus one per active project) and which one is current.
@MainActor
@Observable
public final class SpacesModel {
    private let app: AppModel
    private var selected: Space = .general

    public init(app: AppModel) {
        self.app = app
    }

    /// General first, then pinned projects, then the rest, each in `list_projects` order.
    public var ordered: [Space] {
        let pinned = app.projects.filter(\.pinned)
        let rest = app.projects.filter { !$0.pinned }
        return [.general] + (pinned + rest).map { .project(id: $0.id) }
    }

    /// The selected space; General when that project is gone (e.g. archived).
    public var current: Space {
        ordered.contains(selected) ? selected : .general
    }

    /// Ignores spaces that do not exist.
    public func select(_ space: Space) {
        if ordered.contains(space) { selected = space }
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
        project(for: space)?.name ?? "General"
    }

    private func move(by offset: Int) {
        let spaces = ordered
        guard let i = spaces.firstIndex(of: current) else { return }
        let j = min(max(i + offset, 0), spaces.count - 1)
        selected = spaces[j]
    }
}

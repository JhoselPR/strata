import SwiftUI
import StrataKit

/// Commands ⌘1–4 that switch the current space's view, in the system View menu below
/// the sidebar toggle.
public struct ViewCommands: Commands {
    let model: AppModel
    let spaces: SpacesModel

    public init(model: AppModel, spaces: SpacesModel) {
        self.model = model
        self.spaces = spaces
    }

    public var body: some Commands {
        CommandGroup(after: .sidebar) {
            Divider()
            // The titles follow the menu rebuild; the action reads the current space itself.
            let views = SpaceView.shortcutViews(for: spaces.current)
            ForEach(Array(views.enumerated()), id: \.offset) { index, view in
                Button(view.title) {
                    let current = SpaceView.shortcutViews(for: spaces.current)
                    guard current.indices.contains(index) else { return }
                    model.setView(current[index], for: spaces.current)
                }
                .keyboardShortcut(KeyEquivalent(Character("\(index + 1)")), modifiers: .command)
            }
        }
    }
}

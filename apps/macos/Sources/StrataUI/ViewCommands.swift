import SwiftUI
import StrataKit

/// Menu commands ⌘1–4 that switch the current space's view.
public struct ViewCommands: Commands {
    let model: AppModel
    let spaces: SpacesModel

    public init(model: AppModel, spaces: SpacesModel) {
        self.model = model
        self.spaces = spaces
    }

    public var body: some Commands {
        CommandMenu("Vista") {
            let space = spaces.current
            let views = SpaceView.shortcutViews(for: space)
            ForEach(Array(views.enumerated()), id: \.element) { index, view in
                Button(view.title) { model.setView(view, for: space) }
                    .keyboardShortcut(KeyEquivalent(Character("\(index + 1)")), modifiers: .command)
            }
        }
    }
}

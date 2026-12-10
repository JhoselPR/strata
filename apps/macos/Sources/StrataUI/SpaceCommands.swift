import SwiftUI
import StrataKit

/// Menu commands to move between spaces.
public struct SpaceCommands: Commands {
    let spaces: SpacesModel

    public init(spaces: SpacesModel) {
        self.spaces = spaces
    }

    public var body: some Commands {
        CommandMenu("Espacio") {
            Button("Espacio anterior") { spaces.selectPrevious() }
                .disabled(!spaces.canSelectPrevious)
                .keyboardShortcut(.leftArrow, modifiers: [.control, .command])
            Button("Espacio siguiente") { spaces.selectNext() }
                .keyboardShortcut(.rightArrow, modifiers: [.control, .command])
                .disabled(!spaces.canSelectNext)
        }
    }
}

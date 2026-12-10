import SwiftUI
import StrataKit

/// Replaces the standard Undo/Redo menu items with labelled ones.
public struct UndoCommands: Commands {
    let model: AppModel

    public init(model: AppModel) {
        self.model = model
    }

    public var body: some Commands {
        CommandGroup(replacing: .undoRedo) {
            Button(model.undoLabel.map { "Deshacer \($0)" } ?? "Deshacer") { model.undo() }
                .keyboardShortcut("z")
                .disabled(model.undoLabel == nil)
            Button(model.redoLabel.map { "Rehacer \($0)" } ?? "Rehacer") { model.redo() }
                .keyboardShortcut("z", modifiers: [.command, .shift])
                .disabled(model.redoLabel == nil)
        }
    }
}

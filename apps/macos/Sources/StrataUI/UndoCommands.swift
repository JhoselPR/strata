import SwiftUI
import AppKit
import StrataKit

/// Replaces the standard Undo/Redo menu items with labelled ones.
///
/// While a text field is being edited and its own undo manager has something to undo,
/// ⌘Z / ⇧⌘Z go to the field (the typing) instead of the core.
public struct UndoCommands: Commands {
    let model: AppModel
    /// Set by views that hold text fields (`editsText()`), so the items stay enabled for typing.
    @FocusedValue(\.editsText) private var editsText

    public init(model: AppModel) {
        self.model = model
    }

    public var body: some Commands {
        CommandGroup(replacing: .undoRedo) {
            Button(model.undoLabel.map { "Deshacer \($0)" } ?? "Deshacer") { undo() }
                .keyboardShortcut("z")
                .disabled(model.undoLabel == nil && editsText != true)
            Button(model.redoLabel.map { "Rehacer \($0)" } ?? "Rehacer") { redo() }
                .keyboardShortcut("z", modifiers: [.command, .shift])
                .disabled(model.redoLabel == nil && editsText != true)
        }
    }

    /// Undo manager of the key window's field editor, when a text field is being edited.
    @MainActor
    private static var fieldEditorUndoManager: UndoManager? {
        (NSApp.keyWindow?.firstResponder as? NSText)?.undoManager
    }

    @MainActor
    private func undo() {
        if Self.fieldEditorUndoManager?.canUndo == true {
            NSApp.sendAction(Selector(("undo:")), to: nil, from: nil)
        } else if model.undoLabel != nil {
            model.undo()
        }
    }

    @MainActor
    private func redo() {
        if Self.fieldEditorUndoManager?.canRedo == true {
            NSApp.sendAction(Selector(("redo:")), to: nil, from: nil)
        } else if model.redoLabel != nil {
            model.redo()
        }
    }
}

private struct EditsTextKey: FocusedValueKey {
    typealias Value = Bool
}

extension FocusedValues {
    var editsText: Bool? {
        get { self[EditsTextKey.self] }
        set { self[EditsTextKey.self] = newValue }
    }
}

extension View {
    /// Marks a view holding text fields, so ⌘Z stays available for undoing typing.
    ///
    /// Every view with a text field or text editor must use this (a sheet can apply it
    /// once at its root). Without it, when the core has nothing to undo the menu item is
    /// disabled and ⌘Z never reaches the field; when the core does have something, the
    /// item still routes to the field's own undo first.
    func editsText() -> some View {
        focusedValue(\.editsText, true)
    }
}

import SwiftUI
import AppKit
import StrataKit

/// Replaces the standard Undo/Redo menu items with labelled ones.
///
/// ⌘Z / ⇧⌘Z undo the core only from the main window and never while a text field is
/// being edited. Inside a sheet or a text field they go to what is in front (the typing)
/// through the responder chain, and beep when that has nothing to undo, so they never
/// undo an action hidden behind a modal.
public struct UndoCommands: Commands {
    let model: AppModel
    /// Set by views that hold text fields (`editsText()`), so the items stay enabled for typing.
    @FocusedValue(\.editsText) private var editsText
    private let keyWindow = KeyWindowWatcher.shared

    public init(model: AppModel) {
        self.model = model
    }

    public var body: some Commands {
        // Same rule as the actions: in a sheet or a text field the items are about the typing.
        let local = keyWindow.isSheet || editsText == true
        CommandGroup(replacing: .undoRedo) {
            Button(local ? L("Undo") : model.undoLabel.map { L("Undo \(UndoText.label($0))") } ?? L("Undo")) { undo() }
                .keyboardShortcut("z")
                .disabled(!local && model.undoLabel == nil)
            Button(local ? L("Redo") : model.redoLabel.map { L("Redo \(UndoText.label($0))") } ?? L("Redo")) { redo() }
                .keyboardShortcut("z", modifiers: [.command, .shift])
                .disabled(!local && model.redoLabel == nil)
        }
    }

    /// True when ⌘Z belongs to the core: the key window is not a sheet and no text is being edited.
    @MainActor
    private static var routesToCore: Bool {
        guard let window = NSApp.keyWindow else { return true }
        return window.sheetParent == nil && !(window.firstResponder is NSText)
    }

    @MainActor
    private func undo() {
        if Self.routesToCore {
            if model.undoLabel != nil { model.undo() }
        } else {
            Self.sendLocal("undo:") { $0.canUndo }
        }
    }

    @MainActor
    private func redo() {
        if Self.routesToCore {
            if model.redoLabel != nil { model.redo() }
        } else {
            Self.sendLocal("redo:") { $0.canRedo }
        }
    }

    /// Sends `action` down the responder chain when the front undo manager can take it.
    @MainActor
    private static func sendLocal(_ action: String, when available: (UndoManager) -> Bool) {
        if let manager = NSApp.keyWindow?.firstResponder?.undoManager, available(manager) {
            NSApp.sendAction(Selector((action)), to: nil, from: nil)
        } else {
            NSSound.beep()
        }
    }
}

/// Whether the key window is a sheet, kept current so menu commands can follow it.
@MainActor
@Observable
final class KeyWindowWatcher {
    static let shared = KeyWindowWatcher()

    private(set) var isSheet = false
    @ObservationIgnored private var tokens: [NSObjectProtocol] = []

    private init() {
        for name in [NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification] {
            tokens.append(NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.update() }
            })
        }
    }

    private func update() {
        isSheet = NSApp.keyWindow?.sheetParent != nil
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
    /// disabled and ⌘Z never reaches the field. The action itself never undoes the core
    /// while a field is edited or a sheet is in front.
    func editsText() -> some View {
        focusedValue(\.editsText, true)
    }
}

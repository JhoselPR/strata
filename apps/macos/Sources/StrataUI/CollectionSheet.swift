import SwiftUI
import StrataKit

/// Creates a collection (name, symbol, colour) or changes an existing one's symbol and colour.
struct CollectionSheet: View {
    let model: CollectionsModel
    /// The collection whose symbol and colour are edited; `nil` to create one.
    let editing: CollectionRecord?

    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var symbol = CollectionsModel.defaultSymbol
    @State private var color = CollectionsModel.palette[0]
    @State private var error: String?

    init(model: CollectionsModel, editing: CollectionRecord?) {
        self.model = model
        self.editing = editing
        if let editing {
            _symbol = State(initialValue: editing.symbol)
            _color = State(initialValue: editing.color)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(editing == nil ? L("New collection") : L("Symbol and color of “\(editing!.name)”"))
                .font(.headline)

            if editing == nil {
                TextField(L("Name"), text: $name)
                    .textFieldStyle(.roundedBorder)
            }

            ColorPalette(selection: $color)
            SymbolPicker(selection: $symbol, tint: Color(hex: color) ?? .accentColor)

            if let error {
                Text(error).font(.callout).foregroundStyle(.red)
            }

            HStack {
                Spacer()
                Button(L("Cancel")) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(editing == nil ? L("Create") : L("Save")) { save() }
                    .keyboardShortcut(.defaultAction)
                    .disabled(editing == nil && name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .padding(20)
        .frame(width: 380)
        .editsText()
    }

    private func save() {
        let failure: StrataError?
        if let editing {
            guard editing.symbol != symbol || editing.color != color else { return dismiss() }
            failure = model.setSymbolAndColor(id: editing.id, symbol: symbol, color: color)
        } else {
            failure = model.createCollection(name: name.trimmingCharacters(in: .whitespaces), symbol: symbol, color: color)
        }
        if let failure {
            error = ErrorText.message(failure)
        } else {
            dismiss()
        }
    }
}

/// Row of colour swatches from `CollectionsModel.palette`.
struct ColorPalette: View {
    @Binding var selection: String

    var body: some View {
        HStack(spacing: 6) {
            ForEach(CollectionsModel.palette, id: \.self) { hex in
                let isSelected = hex.caseInsensitiveCompare(selection) == .orderedSame
                Button { selection = hex } label: {
                    Circle()
                        .fill(Color(hex: hex) ?? .gray)
                        .frame(width: 20, height: 20)
                        .overlay(Circle().strokeBorder(Color.primary.opacity(isSelected ? 0.7 : 0), lineWidth: 2).padding(-3))
                        .padding(3)
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(hex)
                .accessibilityAddTraits(isSelected ? .isSelected : [])
            }
        }
    }
}

/// A single name field, for renaming a collection or a project.
struct RenameSheet: View {
    let title: String
    let initial: String
    let onSave: (String) -> StrataError?

    @Environment(\.dismiss) private var dismiss
    @State private var name: String
    @State private var error: String?

    init(title: String, initial: String, onSave: @escaping (String) -> StrataError?) {
        self.title = title
        self.initial = initial
        self.onSave = onSave
        _name = State(initialValue: initial)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(title).font(.headline)
            TextField(L("Name"), text: $name)
                .textFieldStyle(.roundedBorder)
            if let error {
                Text(error).font(.callout).foregroundStyle(.red)
            }
            HStack {
                Spacer()
                Button(L("Cancel")) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(L("Rename")) { save() }
                    .keyboardShortcut(.defaultAction)
                    .disabled(trimmed.isEmpty)
            }
        }
        .padding(20)
        .frame(width: 320)
        .editsText()
    }

    private var trimmed: String { name.trimmingCharacters(in: .whitespaces) }

    private func save() {
        guard trimmed != initial else { return dismiss() }
        if let failure = onSave(trimmed) {
            error = ErrorText.message(failure)
        } else {
            dismiss()
        }
    }
}

extension Color {
    /// Colour from "#RRGGBB"; nil for anything else.
    init?(hex: String) {
        var text = hex.trimmingCharacters(in: .whitespaces)
        if text.hasPrefix("#") { text.removeFirst() }
        guard text.count == 6, let value = UInt32(text, radix: 16) else { return nil }
        self.init(
            red: Double((value >> 16) & 0xFF) / 255,
            green: Double((value >> 8) & 0xFF) / 255,
            blue: Double(value & 0xFF) / 255
        )
    }
}

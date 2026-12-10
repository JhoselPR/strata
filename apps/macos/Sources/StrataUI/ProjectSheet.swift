import SwiftUI
import StrataKit

/// Creates a project: name, key (suggested from the name, editable), symbol and collection.
/// The collection picker offers "Nueva…", which creates the collection first.
struct ProjectSheet: View {
    let model: CollectionsModel

    private enum Choice: Hashable {
        case existing(String)
        case new
    }

    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var key = ""
    /// True once the user typed a key; until then it follows the name.
    @State private var keyEdited = false
    @State private var symbol = CollectionsModel.defaultSymbol
    @State private var choice: Choice
    @State private var newCollectionName = ""
    @State private var keyError: String?
    @State private var error: String?

    init(model: CollectionsModel, collectionId: String?) {
        self.model = model
        if let id = collectionId ?? model.collections.first?.id {
            _choice = State(initialValue: .existing(id))
        } else {
            _choice = State(initialValue: .new)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(L("New project")).font(.headline)

            Form {
                TextField(L("Name"), text: $name)
                    .onChange(of: name) { _, newName in
                        if !keyEdited { key = model.suggestKey(for: newName) }
                    }

                VStack(alignment: .leading, spacing: 4) {
                    TextField(L("Key"), text: keyBinding)
                    if let keyError {
                        Text(keyError).font(.callout).foregroundStyle(.red)
                    } else if key.isEmpty {
                        Text(L("Type a key of 2 to 4 letters")).font(.callout).foregroundStyle(.secondary)
                    }
                }

                Picker(L("Collection"), selection: $choice) {
                    ForEach(model.collections, id: \.id) { collection in
                        Text(collection.name).tag(Choice.existing(collection.id))
                    }
                    if !model.collections.isEmpty { Divider() }
                    Text(L("New…")).tag(Choice.new)
                }

                if choice == .new {
                    TextField(L("Collection name"), text: $newCollectionName)
                }
            }
            .formStyle(.columns)

            SymbolPicker(selection: $symbol)

            if let error {
                Text(error).font(.callout).foregroundStyle(.red)
            }

            HStack {
                Spacer()
                Button(L("Cancel")) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(L("Create")) { save() }
                    .keyboardShortcut(.defaultAction)
                    .disabled(!canSave)
            }
        }
        .padding(20)
        .frame(width: 400)
        .editsText()
    }

    /// Keeps the key to uppercase A–Z, at most 4 letters, and marks it as the user's own.
    private var keyBinding: Binding<String> {
        Binding(
            get: { key },
            set: { typed in
                let cleaned = String(typed.uppercased().filter { ("A"..."Z").contains($0) }.prefix(4))
                key = cleaned
                keyEdited = !cleaned.isEmpty
                keyError = nil
            }
        )
    }

    private func trimmed(_ s: String) -> String { s.trimmingCharacters(in: .whitespaces) }

    private var canSave: Bool {
        !trimmed(name).isEmpty && !key.isEmpty && (choice != .new || !trimmed(newCollectionName).isEmpty)
    }

    private func save() {
        keyError = nil
        error = nil
        let failure: StrataError?
        switch choice {
        case .existing(let id):
            failure = model.createProject(collectionId: id, name: trimmed(name), key: key, symbol: symbol)
        case .new:
            let before = Set(model.collections.map(\.id))
            failure = model.createProjectInNewCollection(
                collectionName: trimmed(newCollectionName), name: trimmed(name), key: key, symbol: symbol
            )
            // The collection may exist now even though the project failed: pick it, so
            // trying again does not create a second one.
            if failure != nil, let created = model.collections.first(where: { !before.contains($0.id) }) {
                choice = .existing(created.id)
            }
        }
        guard let failure else { return dismiss() }
        if let message = CollectionsModel.keyMessage(failure) {
            keyError = message
        } else {
            error = ErrorText.message(failure)
        }
    }
}

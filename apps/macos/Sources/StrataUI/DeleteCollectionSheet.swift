import SwiftUI
import StrataKit

/// Asks where the projects of a non-empty collection go before deleting it.
struct DeleteCollectionSheet: View {
    let model: CollectionsModel
    let collection: CollectionRecord

    @Environment(\.dismiss) private var dismiss
    @State private var destination: String?

    init(model: CollectionsModel, collection: CollectionRecord) {
        self.model = model
        self.collection = collection
        _destination = State(initialValue: model.collections.first { $0.id != collection.id }?.id)
    }

    private var others: [CollectionRecord] {
        model.collections.filter { $0.id != collection.id }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(L("Delete “\(collection.name)”")).font(.headline)

            if others.isEmpty {
                Text(L("This collection has projects and there's no other collection to move them to. Create another collection first."))
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                let projectCount = model.projectCount(in: collection.id)
                Text(projectCount == 1
                     ? L("It has 1 project. Choose the collection to move it to.")
                     : L("It has \(projectCount) projects. Choose the collection to move them to."))
                    .fixedSize(horizontal: false, vertical: true)
                Picker(L("Move to"), selection: $destination) {
                    ForEach(others, id: \.id) { Text($0.name).tag(Optional($0.id)) }
                }
            }

            HStack {
                Spacer()
                Button(L("Cancel")) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(L("Delete collection"), role: .destructive) {
                    if model.deleteCollection(id: collection.id, moveProjectsTo: destination) != .needsDestination {
                        dismiss()
                    }
                }
                .keyboardShortcut(.defaultAction)
                .disabled(destination == nil)
            }
        }
        .padding(20)
        .frame(width: 360)
    }
}

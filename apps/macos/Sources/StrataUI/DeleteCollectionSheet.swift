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

    private var projectCount: Int {
        (model.tree.first { $0.0.id == collection.id }?.1.count ?? 0)
            + model.archived.filter { $0.collectionId == collection.id }.count
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Eliminar «\(collection.name)»").font(.headline)

            if others.isEmpty {
                Text("Esta colección tiene proyectos y no hay otra a la que moverlos. Crea antes otra colección.")
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                Text(projectCount == 1
                     ? "Tiene 1 proyecto. Elige a qué colección moverlo."
                     : "Tiene \(projectCount) proyectos. Elige a qué colección moverlos.")
                    .fixedSize(horizontal: false, vertical: true)
                Picker("Mover a", selection: $destination) {
                    ForEach(others, id: \.id) { Text($0.name).tag(Optional($0.id)) }
                }
            }

            HStack {
                Spacer()
                Button("Cancelar") { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button("Eliminar colección", role: .destructive) {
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

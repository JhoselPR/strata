import SwiftUI
import StrataKit

/// General's "Archivados" view: archived projects with a way back. Archived tasks come in plan 4.
struct ArchivedView: View {
    let model: CollectionsModel

    var body: some View {
        if model.archived.isEmpty {
            VStack(spacing: 8) {
                Image(systemName: "archivebox")
                    .font(.system(size: 28))
                    .foregroundStyle(.tertiary)
                Text("No hay proyectos archivados").foregroundStyle(.secondary)
            }
        } else {
            List {
                Section("Proyectos archivados") {
                    ForEach(model.archived, id: \.id) { project in
                        HStack(spacing: 10) {
                            Image(systemName: SpaceSymbol.name(project.symbol))
                                .frame(width: 20)
                                .foregroundStyle(.secondary)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(project.name)
                                Text(subtitle(for: project))
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button("Restaurar") { model.restoreProject(id: project.id) }
                        }
                        .padding(.vertical, 3)
                    }
                }
            }
            .scrollContentBackground(.hidden)
        }
    }

    private func subtitle(for project: ProjectRecord) -> String {
        let collection = model.collections.first { $0.id == project.collectionId }?.name
        return [project.key, collection].compactMap { $0 }.joined(separator: " · ")
    }
}

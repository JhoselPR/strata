import SwiftUI
import StrataKit

/// The views of the General space's sidebar. Only Archivados works in this plan.
enum GeneralView: String, CaseIterable, Identifiable {
    case backlog, board, calendar, pinned, notes, archived

    var id: Self { self }

    var title: String {
        switch self {
        case .backlog: "Backlog"
        case .board: "Tablero"
        case .calendar: "Calendario"
        case .pinned: "Fijadas"
        case .notes: "Notas"
        case .archived: "Archivados"
        }
    }

    var symbol: String {
        switch self {
        case .backlog: "tray.full"
        case .board: "square.grid.2x2"
        case .calendar: "calendar"
        case .pinned: "pin"
        case .notes: "note.text"
        case .archived: "archivebox"
        }
    }
}

/// Sheets opened from the General space (tree, first run).
enum GeneralSheet: Identifiable {
    case newCollection
    case newProject(collectionId: String?)
    case renameCollection(CollectionRecord)
    case collectionAppearance(CollectionRecord)
    case deleteCollection(CollectionRecord)
    case renameProject(ProjectRecord)

    var id: String {
        switch self {
        case .newCollection: "new-collection"
        case .newProject(let id): "new-project-\(id ?? "")"
        case .renameCollection(let c): "rename-collection-\(c.id)"
        case .collectionAppearance(let c): "appearance-\(c.id)"
        case .deleteCollection(let c): "delete-\(c.id)"
        case .renameProject(let p): "rename-project-\(p.id)"
        }
    }
}

/// List of General's views at the top of the sidebar.
struct GeneralViewsList: View {
    @Binding var selection: GeneralView

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            ForEach(GeneralView.allCases) { view in
                let isSelected = view == selection
                Button { selection = view } label: {
                    Label(view.title, systemImage: view.symbol)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 5)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(isSelected ? Color.primary.opacity(0.10) : .clear, in: RoundedRectangle(cornerRadius: 6))
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isSelected ? .isSelected : [])
            }
        }
    }
}

/// General's work area: first run, the archived projects or a placeholder.
struct GeneralWorkArea: View {
    let model: CollectionsModel
    let view: GeneralView
    @Binding var sheet: GeneralSheet?

    var body: some View {
        if model.isEmpty {
            FirstRunView(sheet: $sheet)
        } else if view == .archived {
            ArchivedView(model: model)
        } else {
            ComingSoonView(view: view)
        }
    }
}

/// Placeholder for views that arrive in later plans.
struct ComingSoonView: View {
    let view: GeneralView

    var body: some View {
        VStack(spacing: 8) {
            Image(systemName: view.symbol)
                .font(.system(size: 28))
                .foregroundStyle(.tertiary)
            Text(view.title).font(.title3)
            Text("Llega pronto").foregroundStyle(.secondary)
        }
    }
}

/// Content of a `GeneralSheet`.
struct GeneralSheetView: View {
    let sheet: GeneralSheet
    let model: CollectionsModel

    var body: some View {
        switch sheet {
        case .newCollection:
            CollectionSheet(model: model, editing: nil)
        case .newProject(let collectionId):
            ProjectSheet(model: model, collectionId: collectionId)
        case .renameCollection(let collection):
            RenameSheet(title: "Renombrar colección", initial: collection.name) {
                model.rename(id: collection.id, name: $0)
            }
        case .collectionAppearance(let collection):
            CollectionSheet(model: model, editing: collection)
        case .deleteCollection(let collection):
            DeleteCollectionSheet(model: model, collection: collection)
        case .renameProject(let project):
            RenameSheet(title: "Renombrar proyecto", initial: project.name) {
                model.renameProject(id: project.id, name: $0)
            }
        }
    }
}

import SwiftUI
import StrataKit

/// Sheets opened from the General space (tree, first run).
enum GeneralSheet: Identifiable {
    case newCollection
    case newProject(collectionId: String?)
    case renameCollection(CollectionRecord)
    case collectionAppearance(CollectionRecord)
    case deleteCollection(CollectionRecord)
    case renameProject(ProjectRecord)
    case projectSymbol(ProjectRecord)

    var id: String {
        switch self {
        case .newCollection: "new-collection"
        case .newProject(let id): "new-project-\(id ?? "")"
        case .renameCollection(let c): "rename-collection-\(c.id)"
        case .collectionAppearance(let c): "appearance-\(c.id)"
        case .deleteCollection(let c): "delete-\(c.id)"
        case .renameProject(let p): "rename-project-\(p.id)"
        case .projectSymbol(let p): "project-symbol-\(p.id)"
        }
    }
}

/// General's work area: first run, the archived projects or a placeholder.
struct GeneralWorkArea: View {
    let model: CollectionsModel
    let view: SpaceView
    /// The project picked in Home's tree, shown as a summary instead of the view.
    var summary: ProjectRecord? = nil
    var app: AppModel? = nil
    /// The theme background is an image: board columns turn translucent.
    var translucent = false
    var onOpenSummary: () -> Void = {}
    @Binding var sheet: GeneralSheet?
    @Environment(\.titleBarLeading) private var titleBarLeading

    var body: some View {
        if model.isEmpty {
            FirstRunView(sheet: $sheet)
        } else {
            VStack(spacing: 0) {
                HStack(spacing: 8) {
                    Image(systemName: "house").foregroundStyle(.secondary)
                    Text(verbatim: "\(L("General")) › \(summary?.name ?? view.title)").font(.headline).lineLimit(1)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 16)
                .padding(.leading, titleBarLeading)
                .padding(.top, 10)
                .padding(.bottom, 8)
                Divider()
                Group {
                    if let summary, let app {
                        ProjectSummaryCard(model: app, project: summary, onOpen: onOpenSummary)
                    } else if view == .archived {
                        ArchivedView(model: model, app: app)
                    } else if view == .backlog || view == .pinned, let app {
                        TaskListHost(app: app, pinnedOnly: view == .pinned)
                    } else if view == .generalBoard, let app {
                        BoardHost(app: app, scope: nil, translucent: translucent)
                    } else {
                        ComingSoonView(view: view)
                    }
                }
                .id(summary?.id ?? view.rawValue)
                .transition(.opacity)
            }
            .animation(Motion.viewSwitch, value: view)
            .animation(Motion.viewSwitch, value: summary?.id)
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
            RenameSheet(title: L("Rename collection"), initial: collection.name) {
                model.rename(id: collection.id, name: $0)
            }
        case .collectionAppearance(let collection):
            CollectionSheet(model: model, editing: collection)
        case .deleteCollection(let collection):
            DeleteCollectionSheet(model: model, collection: collection)
        case .renameProject(let project):
            RenameSheet(title: L("Rename project"), initial: project.name) {
                model.renameProject(id: project.id, name: $0)
            }
        case .projectSymbol(let project):
            ProjectSymbolSheet(model: model, project: project)
        }
    }
}

/// Changes a project's icon.
struct ProjectSymbolSheet: View {
    let model: CollectionsModel
    let project: ProjectRecord

    @Environment(\.dismiss) private var dismiss
    @State private var symbol: String
    @State private var error: String?

    init(model: CollectionsModel, project: ProjectRecord) {
        self.model = model
        self.project = project
        _symbol = State(initialValue: project.symbol)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(L("Icon of “\(project.name)”")).font(.headline)
            SymbolPicker(selection: $symbol, tint: .accentColor)
            if let error {
                Text(error).font(.callout).foregroundStyle(.red)
            }
            HStack {
                Spacer()
                Button(L("Cancel")) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(L("Save")) {
                    guard symbol != project.symbol else { return dismiss() }
                    if let failure = model.setProjectSymbol(id: project.id, symbol: symbol) {
                        error = ErrorText.message(failure)
                    } else {
                        dismiss()
                    }
                }
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(20)
        .frame(width: 380)
    }
}

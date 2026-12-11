import SwiftUI
import StrataKit

/// General's "Archivados" view: archived projects and archived tasks, each with a way back.
struct ArchivedView: View {
    let model: CollectionsModel
    var app: AppModel? = nil

    var body: some View {
        if let app {
            ArchivedContent(model: model, tasks: ArchivedTasksHost(app: app))
        } else {
            ArchivedContent<EmptyView>(model: model, tasks: nil)
        }
    }
}

/// Owns the `ArchivedTasksModel` while the view is shown.
private struct ArchivedTasksHost: View {
    let app: AppModel
    @State private var model: ArchivedTasksModel

    // Created up front: a row-less Group inside a List never gets `onAppear`.
    init(app: AppModel) {
        self.app = app
        _model = State(initialValue: ArchivedTasksModel(app: app))
    }

    var body: some View {
        ArchivedTasksSection(model: model, app: app)
            .onAppear { model.start() }
            .onDisappear { model.stop() }
    }
}

private struct ArchivedContent<Tasks: View>: View {
    let model: CollectionsModel
    let tasks: Tasks?

    var body: some View {
        // The task section loads its own list, so it is always part of the List.
        List {
            if !model.archived.isEmpty || tasks == nil {
                Section(L("Archived projects")) {
                    if model.archived.isEmpty {
                        Text(L("No archived projects")).foregroundStyle(.secondary)
                    }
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
                            Button(L("Restore")) { model.restoreProject(id: project.id) }
                        }
                        .padding(.vertical, 3)
                    }
                }
            }
            tasks
        }
        .scrollContentBackground(.hidden)
    }

    private func subtitle(for project: ProjectRecord) -> String {
        let collection = model.collections.first { $0.id == project.collectionId }?.name
        return [project.key, collection].compactMap { $0 }.joined(separator: " · ")
    }
}

/// Archived tasks with a project filter and "Restaurar"; a click opens the read-only panel.
private struct ArchivedTasksSection: View {
    @Bindable var model: ArchivedTasksModel
    let app: AppModel
    @Environment(TaskPanelModel.self) private var panel: TaskPanelModel?

    var body: some View {
        Section {
            if model.tasks.isEmpty {
                Text(L("No archived tasks")).foregroundStyle(.secondary)
            }
            ForEach(model.tasks, id: \.id) { task in
                HStack(spacing: 10) {
                    Button {
                        panel?.open(task.id, siblings: model.tasks.map(\.id))
                    } label: {
                        HStack(spacing: 10) {
                            Text(verbatim: task.displayId)
                                .font(.caption.monospaced())
                                .foregroundStyle(.secondary)
                            Text(verbatim: task.title).lineLimit(1)
                            Spacer(minLength: 0)
                            if let name = model.projectName(of: task) {
                                Text(verbatim: name).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel([task.displayId, task.title, model.projectName(of: task)]
                        .compactMap { $0 }.joined(separator: ", "))
                    .accessibilityAddTraits(panel?.openTaskId == task.id ? .isSelected : [])
                    Button(L("Restore")) { model.restore(task.id) }
                }
                .padding(.vertical, 3)
            }
        } header: {
            HStack {
                Text(L("Archived tasks"))
                Spacer()
                Picker(L("Project"), selection: $model.projectFilter) {
                    Text(L("All projects")).tag(String?.none)
                    ForEach(app.projects + app.archivedProjects, id: \.id) { project in
                        Text(verbatim: project.name).tag(String?.some(project.id))
                    }
                }
                .pickerStyle(.menu)
                .fixedSize()
            }
        }
    }
}

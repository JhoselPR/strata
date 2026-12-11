import SwiftUI
import AppKit
import StrataKit

/// A project seen from Home (a single click in the tree): what it is, how it goes and what
/// comes next, with a way into its space. The task list arrives with plan 4.
struct ProjectSummaryCard: View {
    let model: AppModel
    let project: ProjectRecord
    var onOpen: () -> Void

    @Environment(TaskPanelModel.self) private var panel: TaskPanelModel?
    @State private var header: ProjectHeaderModel?
    @State private var tasks: [TaskRecord] = []
    @State private var phasesById: [String: PhaseRecord] = [:]
    /// Where "+" puts a new task: the first visible phase.
    @State private var firstPhaseId: String?
    private var reloadKey: String { "\(project.id)#\(model.reloadCount)" }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                HStack(spacing: 10) {
                    Image(systemName: SpaceSymbol.name(project.symbol))
                        .font(.title2)
                        .foregroundStyle(.secondary)
                    Text(header?.breadcrumb ?? project.name)
                        .font(.title2.weight(.semibold))
                        .lineLimit(1)
                    Spacer(minLength: 0)
                    Button(L("Open space"), action: onOpen)
                        .buttonStyle(.borderedProminent)
                        // With the panel showing over Home, ↩ belongs to it.
                        .keyboardShortcut(!(panel?.isOpen ?? false) ? .defaultAction : nil)
                    Button {
                        if let firstPhaseId { panel?.openDraft(scope: project.id, phaseId: firstPhaseId) }
                    } label: {
                        Image(systemName: "plus")
                    }
                    .help(L("New task"))
                    .accessibilityLabel(L("New task"))
                    .disabled(firstPhaseId == nil || panel == nil)
                }
                if let header {
                    if !header.shortDescription.isEmpty {
                        Text(header.shortDescription)
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    if !header.links.isEmpty {
                        VStack(alignment: .leading, spacing: 4) {
                            ForEach(header.links, id: \.self) { link in
                                Button { NSWorkspace.shared.open(link.url) } label: {
                                    Label(link.title, systemImage: "link")
                                }
                                .buttonStyle(.link)
                                .help(link.url.absoluteString)
                            }
                        }
                    }
                    VStack(alignment: .leading, spacing: 6) {
                        ProgressView(value: header.progress)
                            .frame(maxWidth: 260)
                        Text(header.progressLine)
                            .font(.callout)
                            .foregroundStyle(.secondary)
                        Text(header.summaryLine)
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    }
                    if let next = header.nextTask {
                        Text(L("Next: \(next)"))
                            .lineLimit(2)
                    }
                }
                if !tasks.isEmpty { taskList }
            }
            .padding(24)
            .frame(maxWidth: 560, alignment: .leading)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .task(id: reloadKey) {
            header = ProjectHeaderModel.load(app: model, project: project, today: ProjectHeaderModel.today())
            loadTasks()
        }
    }

    /// The open tasks, in "next task" order; a click opens the shared panel without leaving Home.
    private var taskList: some View {
        let ids = tasks.map(\.id)
        return VStack(alignment: .leading, spacing: 2) {
            HStack {
                Text(L("Open tasks")).font(.headline)
                Spacer(minLength: 0)
                Button(L("See all"), action: onOpen).buttonStyle(.link)
            }
            .padding(.bottom, 4)
            ForEach(tasks, id: \.id) { task in
                let isOpen = panel?.openTaskId == task.id
                Button { panel?.open(task.id, siblings: ids) } label: {
                    HStack(spacing: 10) {
                        Text(verbatim: task.displayId)
                            .font(.caption.monospaced())
                            .foregroundStyle(.secondary)
                        Text(verbatim: task.title).lineLimit(1)
                        Spacer(minLength: 0)
                        if let phase = phasesById[task.phaseId] {
                            Text(verbatim: phase.name).font(.caption).foregroundStyle(.secondary)
                        }
                        if let due = task.dueDate {
                            Text(verbatim: TaskDates.short(due))
                                .font(.caption)
                                .foregroundStyle(TaskDates.isPast(due) ? Color.red : .secondary)
                        }
                    }
                    .padding(.vertical, 4)
                    .padding(.horizontal, 6)
                    .contentShape(Rectangle())
                    .background(isOpen ? Color.accentColor.opacity(0.14) : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                }
                .buttonStyle(.plain)
                .accessibilityLabel(accessibilityText(task))
                .accessibilityAddTraits(isOpen ? .isSelected : [])
            }
        }
    }

    private func accessibilityText(_ task: TaskRecord) -> String {
        var parts = ["\(task.displayId) \(task.title)"]
        if let phase = phasesById[task.phaseId] { parts.append(phase.name) }
        if let due = task.dueDate { parts.append(L("Due date: \(TaskDates.short(due))")) }
        return parts.joined(separator: ", ")
    }

    private func loadTasks() {
        do {
            let all = try model.store.listTasks(scope: project.id, everywhere: false, pinnedOnly: false)
            let phases = try model.store.phases(scope: project.id)
            phasesById = Dictionary(phases.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
            firstPhaseId = phases.filter { !$0.hidden }.min { $0.sort < $1.sort }?.id
            tasks = ProjectHeaderModel.openTasks(all, phases: phases)
            model.clearLoadFailure(source: "project-tasks")
        } catch {
            model.reportLoadFailure(error, source: "project-tasks", title: L("Couldn't load"))
        }
    }
}

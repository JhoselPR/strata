import SwiftUI
import StrataKit

/// Owns the `BacklogModel` while the Backlog or Pinned list is on screen.
struct TaskListHost: View {
    let app: AppModel
    let pinnedOnly: Bool

    @Environment(TaskPanelModel.self) private var panel: TaskPanelModel?
    @State private var model: BacklogModel?

    var body: some View {
        Group {
            if let model {
                TaskListView(model: model, pinnedOnly: pinnedOnly, openTaskId: panel?.openTaskId) {
                    panel?.open($0, siblings: model.orderedTaskIds)
                }
            } else {
                Color.clear
            }
        }
        .onAppear {
            if let model { model.start() } else { model = BacklogModel(app: app, pinnedOnly: pinnedOnly) }
        }
        .onDisappear { model?.stop() }
    }
}

/// Tasks of every project in groups: Backlog (with a grouping choice) or Pinned.
struct TaskListView: View {
    @Bindable var model: BacklogModel
    let pinnedOnly: Bool
    let openTaskId: String?
    let onOpen: (String) -> Void

    var body: some View {
        let groups = model.groups
        VStack(spacing: 0) {
            if !pinnedOnly {
                HStack {
                    Spacer()
                    Picker(L("Group by"), selection: $model.grouping) {
                        Text(L("Collection and project")).tag(BacklogGrouping.collection)
                        Text(L("Due date")).tag(BacklogGrouping.dueDate)
                        Text(L("Priority")).tag(BacklogGrouping.priority)
                    }
                    .pickerStyle(.menu)
                    .fixedSize()
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 6)
                Divider()
            }
            if groups.isEmpty {
                VStack(spacing: 8) {
                    Image(systemName: pinnedOnly ? "pin" : "tray")
                        .font(.system(size: 28))
                        .foregroundStyle(.tertiary)
                    Text(pinnedOnly ? L("No pinned tasks") : L("No tasks")).foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List {
                    ForEach(groups) { group in
                        Section {
                            ForEach(group.tasks, id: \.id) { task in
                                TaskListRow(
                                    task: task, phase: model.phase(of: task), phases: model.phases(for: task),
                                    overdue: model.isOverdue(task), isOpen: openTaskId == task.id,
                                    onOpen: { onOpen(task.id) },
                                    onSetPhase: { model.setPhase(task.id, phaseId: $0) })
                            }
                        } header: {
                            Text(verbatim: group.title)
                        }
                    }
                }
                .scrollContentBackground(.hidden)
            }
        }
        .alert(
            L("Move blocked"),
            isPresented: Binding(get: { model.pendingMove != nil }, set: { if !$0 { model.cancelMove() } }),
            presenting: model.pendingMove
        ) { _ in
            Button(L("Cancel"), role: .cancel) { model.cancelMove() }
            Button(L("Move anyway")) { model.confirmMove() }
        } message: { move in
            Text(verbatim: move.message)
        }
    }
}

/// A task row: ID, title, phase chip, priority and due date.
struct TaskListRow: View {
    let task: TaskRecord
    let phase: PhaseRecord?
    let phases: [PhaseRecord]
    let overdue: Bool
    let isOpen: Bool
    let onOpen: () -> Void
    let onSetPhase: (String) -> Void

    var body: some View {
        HStack(spacing: 10) {
            Button(action: onOpen) {
                HStack(spacing: 10) {
                    Text(verbatim: task.displayId)
                        .font(.caption.monospaced())
                        .foregroundStyle(.secondary)
                    Text(verbatim: task.title).lineLimit(1)
                    Spacer(minLength: 0)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(accessibilityText)
            .accessibilityAddTraits(isOpen ? .isSelected : [])
            if let phase { chip(phase) }
            if task.priority > 0 {
                Image(systemName: "flag.fill")
                    .font(.caption)
                    .foregroundStyle(priorityColor)
                    .help(priorityName)
                    .accessibilityLabel(priorityName)
            }
            if let due = task.dueDate {
                Text(verbatim: TaskDates.short(due))
                    .font(.caption)
                    .foregroundStyle(overdue ? Color.red : .secondary)
                    .accessibilityLabel(L("Due date: \(TaskDates.short(due))"))
            }
        }
        .padding(.vertical, 3)
        .listRowBackground(isOpen ? Color.accentColor.opacity(0.14) : Color.clear)
        .opacity(phase?.done == true ? 0.6 : 1)
    }

    private func chip(_ current: PhaseRecord) -> some View {
        Menu {
            ForEach(phases, id: \.id) { option in
                Button {
                    onSetPhase(option.id)
                } label: {
                    if option.id == current.id {
                        Label(option.name, systemImage: "checkmark")
                    } else {
                        Text(verbatim: option.name)
                    }
                }
            }
        } label: {
            HStack(spacing: 4) {
                Circle().fill(Color(hex: current.color) ?? .gray).frame(width: 7, height: 7)
                Text(verbatim: current.name).font(.caption).lineLimit(1)
            }
            .padding(.horizontal, 7)
            .padding(.vertical, 2)
            .background(Color.primary.opacity(0.07), in: Capsule())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(L("Phase: \(current.name)"))
        .help(L("Change phase"))
    }

    private var priorityName: String {
        switch task.priority {
        case 1: L("Priority: low")
        case 2: L("Priority: medium")
        case 3: L("Priority: high")
        case 4: L("Priority: urgent")
        default: L("Priority: none")
        }
    }

    private var priorityColor: Color {
        switch task.priority {
        case 1: .blue
        case 2: .yellow
        case 3: .orange
        default: .red
        }
    }

    private var accessibilityText: String {
        var parts = [task.displayId, task.title]
        if let phase { parts.append(phase.name) }
        if task.priority > 0 { parts.append(priorityName) }
        if let due = task.dueDate { parts.append(L("Due date: \(TaskDates.short(due))")) }
        return parts.joined(separator: ", ")
    }
}

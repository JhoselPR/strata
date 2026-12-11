import SwiftUI
import StrataKit

/// One task on the board (spec §6): ID and title, labels, priority, due date, assignee,
/// checklist and pending dependencies. Dimmed in finished phases.
struct TaskCard: View {
    let task: TaskRecord
    let phase: PhaseRecord
    let labels: [String: LabelRecord]
    let people: [String: PersonRecord]
    let isSelected: Bool
    let onOpen: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Text(verbatim: task.displayId)
                    .font(.caption.monospaced())
                    .foregroundStyle(.secondary)
                Spacer(minLength: 0)
                if task.priority > 0 {
                    Image(systemName: "flag.fill")
                        .font(.caption)
                        .foregroundStyle(priorityColor)
                        .help(priorityName)
                }
            }
            Text(verbatim: task.title)
                .font(.callout)
                .lineLimit(3)
                .multilineTextAlignment(.leading)
            if !cardLabels.isEmpty {
                HStack(spacing: 4) {
                    ForEach(cardLabels.prefix(3), id: \.id) { label in
                        Text(verbatim: label.name)
                            .font(.caption2)
                            .lineLimit(1)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1)
                            .background((Color(hex: label.color) ?? .gray).opacity(0.25), in: Capsule())
                    }
                    if cardLabels.count > 3 {
                        Text(verbatim: "+\(cardLabels.count - 3)").font(.caption2).foregroundStyle(.secondary)
                    }
                }
            }
            footer
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.background.opacity(0.85), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(isSelected ? Color.accentColor : Color.primary.opacity(0.08), lineWidth: isSelected ? 2 : 1)
        }
        .hoverHighlight(cornerRadius: 8, isActive: isSelected)
        .opacity(phase.done ? 0.55 : 1)
        .contentShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibilityText)
        .accessibilityAddTraits(isSelected ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction(named: L("Open"), onOpen)
    }

    @ViewBuilder private var footer: some View {
        let assignee = task.assigneeId.flatMap { people[$0] }
        let hasInfo = task.dueDate != nil || task.checklistTotal > 0 || task.pendingDependencies > 0 || assignee != nil
        if hasInfo {
            HStack(spacing: 8) {
                if let due = task.dueDate {
                    Label { Text(verbatim: TaskDates.short(due)) } icon: { Image(systemName: "calendar") }
                        .foregroundStyle(isOverdue ? Color.red : .secondary)
                }
                if task.checklistTotal > 0 {
                    Label { Text(verbatim: "\(task.checklistDone)/\(task.checklistTotal)") } icon: { Image(systemName: "checklist") }
                        .foregroundStyle(.secondary)
                        .help(L("\(Int(task.checklistDone)) of \(Int(task.checklistTotal)) done"))
                }
                if task.pendingDependencies > 0 {
                    Text(verbatim: "⏳ \(task.pendingDependencies)")
                        .foregroundStyle(.secondary)
                        .help(L("Blocked by \(Int(task.pendingDependencies))"))
                }
                Spacer(minLength: 0)
                if let assignee {
                    Text(verbatim: PersonInitials.of(assignee.name))
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.white)
                        .frame(width: 20, height: 20)
                        .background(Color(hex: assignee.color) ?? .gray, in: Circle())
                        .help(assignee.name)
                }
            }
            .font(.caption)
        }
    }

    private var cardLabels: [LabelRecord] { task.labelIds.compactMap { labels[$0] } }

    private var isOverdue: Bool {
        guard let due = task.dueDate, !phase.done else { return false }
        return TaskDates.isPast(due)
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
        var parts = [task.displayId, task.title, phase.name]
        if task.priority > 0 { parts.append(priorityName) }
        if let due = task.dueDate { parts.append(L("Due date: \(TaskDates.short(due))")) }
        let names = cardLabels.map(\.name).joined(separator: ", ")
        if !names.isEmpty { parts.append(L("Labels: \(names)")) }
        if let assignee = task.assigneeId.flatMap({ people[$0] }) { parts.append(L("Assignee: \(assignee.name)")) }
        if task.checklistTotal > 0 { parts.append(L("\(Int(task.checklistDone)) of \(Int(task.checklistTotal)) done")) }
        if task.pendingDependencies > 0 { parts.append(L("Blocked by \(Int(task.pendingDependencies))")) }
        return parts.joined(separator: ", ")
    }
}

/// "YYYY-MM-DD" dates as the core stores them.
enum TaskDates {
    private static let parser: DateFormatter = {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd"
        return f
    }()

    static func short(_ iso: String) -> String {
        guard let date = parser.date(from: iso) else { return iso }
        return date.formatted(.dateTime.day().month(.abbreviated).locale(AppLanguage.locale))
    }

    /// True when the day is before today (local calendar).
    static func isPast(_ iso: String) -> Bool {
        iso < parser.string(from: Date())
    }
}

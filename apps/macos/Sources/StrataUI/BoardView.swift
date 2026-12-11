import SwiftUI
import StrataKit

/// Owns the `BoardModel` of one scope while the board is on screen.
struct BoardHost: View {
    let app: AppModel
    /// The project id, or nil for General.
    let scope: String?
    let translucent: Bool
    var onOpen: (String) -> Void = { _ in }

    @State private var model: BoardModel?

    var body: some View {
        Group {
            if let model {
                BoardView(model: model, translucent: translucent, onOpen: onOpen)
            } else {
                Color.clear
            }
        }
        .onAppear {
            if let model { model.start() } else { model = BoardModel(app: app, scope: scope) }
        }
        .onDisappear { model?.stop() }
    }
}

/// The kanban board: one column per visible phase.
struct BoardView: View {
    let model: BoardModel
    let translucent: Bool
    let onOpen: (String) -> Void

    @FocusState private var focused: Bool
    @State private var addingIn: String?
    @State private var targetedCard: String?

    var body: some View {
        ScrollView(.horizontal) {
            HStack(alignment: .top, spacing: 12) {
                ForEach(model.phases, id: \.id) { phase in
                    BoardColumn(
                        model: model, phase: phase, translucent: translucent,
                        addingIn: $addingIn, targetedCard: $targetedCard)
                }
            }
            .padding(12)
        }
        .scrollIndicators(.automatic)
        .focusable()
        .focused($focused)
        .focusEffectDisabled()
        .onKeyPress(phases: [.down, .repeat], action: handleKey)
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
        .alert(
            L("Other tasks depend on this one"),
            isPresented: Binding(get: { model.pendingArchive != nil }, set: { if !$0 { model.cancelArchive() } }),
            presenting: model.pendingArchive
        ) { _ in
            Button(L("Cancel"), role: .cancel) { model.cancelArchive() }
            Button(L("Archive anyway")) { model.confirmArchive() }
        } message: { pending in
            Text(verbatim: pending.dependents.joined(separator: "\n"))
        }
    }

    private func handleKey(_ press: KeyPress) -> KeyPress.Result {
        // A column's new-task field owns the keyboard while it is open.
        guard addingIn == nil else { return .ignored }
        let option = press.modifiers == .option
        let plain = press.modifiers.isEmpty
        switch press.key {
        case .leftArrow where option: model.shiftPhase(-1)
        case .rightArrow where option: model.shiftPhase(1)
        case .upArrow where option: model.reorder(-1)
        case .downArrow where option: model.reorder(1)
        case .leftArrow where plain: model.select(.left)
        case .rightArrow where plain: model.select(.right)
        case .upArrow where plain: model.select(.up)
        case .downArrow where plain: model.select(.down)
        case .return where plain:
            guard let id = model.selection else { return .ignored }
            onOpen(id)
        case .delete where press.modifiers == .command:
            guard let id = model.selection else { return .ignored }
            model.archive(id)
        default: return .ignored
        }
        return .handled
    }
}

private struct BoardColumn: View {
    let model: BoardModel
    let phase: PhaseRecord
    let translucent: Bool
    @Binding var addingIn: String?
    @Binding var targetedCard: String?

    @State private var columnTargeted = false

    private static let width: CGFloat = 270

    var body: some View {
        let tasks = model.tasks(in: phase.id)
        VStack(alignment: .leading, spacing: 0) {
            header(count: tasks.count)
            ScrollView {
                LazyVStack(spacing: 8) {
                    ForEach(tasks, id: \.id) { task in
                        card(task)
                    }
                    if columnTargeted && targetedCard == nil { dropMark }
                    Color.clear.frame(height: 24)
                }
                .padding(.horizontal, 8)
            }
            .scrollIndicators(.never)
            NewTaskField(model: model, phase: phase, addingIn: $addingIn)
                .padding(8)
        }
        .frame(width: Self.width)
        .frame(maxHeight: .infinity, alignment: .top)
        .background(columnBackground, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .dropDestination(for: TaskDragItem.self) { items, _ in
            guard let item = items.first else { return false }
            model.move(item.taskId, to: phase.id, before: nil)
            return true
        } isTargeted: { columnTargeted = $0 }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(phase.name)
    }

    private var columnBackground: AnyShapeStyle {
        translucent ? AnyShapeStyle(.ultraThinMaterial) : AnyShapeStyle(Color.primary.opacity(0.04))
    }

    private func header(count: Int) -> some View {
        let over = phase.wipLimit.map { count > Int($0) } ?? false
        return HStack(spacing: 6) {
            Circle().fill(Color(hex: phase.color) ?? .gray).frame(width: 8, height: 8)
            Text(verbatim: phase.name).font(.headline).lineLimit(1)
            Spacer(minLength: 0)
            Text(verbatim: phase.wipLimit.map { "\(count)/\($0)" } ?? "\(count)")
                .font(.caption.monospacedDigit())
                .foregroundStyle(over ? Color.red : .secondary)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
    }

    private func card(_ task: TaskRecord) -> some View {
        VStack(spacing: 0) {
            if targetedCard == task.id { dropMark.padding(.bottom, 4) }
            TaskCard(
                task: task, phase: phase, labels: model.labels, people: model.people,
                isSelected: model.selection == task.id)
        }
        .onTapGesture { model.select(taskId: task.id) }
        .draggable(TaskDragItem(taskId: task.id))
        .dropDestination(for: TaskDragItem.self) { items, _ in
            targetedCard = nil
            guard let item = items.first else { return false }
            model.move(item.taskId, to: phase.id, before: task.id)
            return true
        } isTargeted: { inside in
            if inside { targetedCard = task.id } else if targetedCard == task.id { targetedCard = nil }
        }
    }

    /// Where the dragged card will land.
    private var dropMark: some View {
        Capsule().fill(Color.accentColor).frame(height: 3).padding(.horizontal, 2)
            .transition(.opacity)
    }
}

/// "+ New task" at the foot of a column: a one-line field that stays open after ↩.
private struct NewTaskField: View {
    let model: BoardModel
    let phase: PhaseRecord
    @Binding var addingIn: String?

    @State private var title = ""
    @FocusState private var fieldFocused: Bool

    var body: some View {
        if addingIn == phase.id {
            TextField(L("Task title"), text: $title)
                .textFieldStyle(.roundedBorder)
                .focused($fieldFocused)
                .onSubmit {
                    if model.create(title: title, in: phase.id) != nil { title = "" }
                    fieldFocused = true
                }
                .onExitCommand {
                    title = ""
                    addingIn = nil
                }
                .onAppear { fieldFocused = true }
        } else {
            Button {
                addingIn = phase.id
            } label: {
                Label(L("New task"), systemImage: "plus")
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 4)
                    .hoverHighlight(cornerRadius: 6)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
        }
    }
}

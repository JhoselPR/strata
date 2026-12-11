import SwiftUI
import StrataKit

/// Owns the `BoardModel` of one scope while the board is on screen.
struct BoardHost: View {
    let app: AppModel
    /// The project id, or nil for General.
    let scope: String?
    let translucent: Bool

    @Environment(TaskPanelModel.self) private var panel: TaskPanelModel?
    @State private var model: BoardModel?

    var body: some View {
        Group {
            if let model {
                BoardView(model: model, translucent: translucent, openTaskId: panel?.openTaskId,
                          onOpen: { open($0, in: model) }, onClose: { panel?.close() })
            } else {
                Color.clear
            }
        }
        .onAppear {
            if let model { model.start() } else { model = BoardModel(app: app, scope: scope) }
        }
        .onDisappear { model?.stop() }
    }

    /// Opens the task in the panel; ↑/↓ there walk the task's own column.
    private func open(_ taskId: String, in model: BoardModel) {
        let column = model.phases.map { model.tasks(in: $0.id) }.first { $0.contains { $0.id == taskId } } ?? []
        panel?.open(taskId, siblings: column.map(\.id))
    }
}

/// The kanban board: one column per visible phase.
struct BoardView: View {
    let model: BoardModel
    let translucent: Bool
    /// The task open in the panel, if any: the board follows it and takes the keys back when it closes.
    let openTaskId: String?
    let onOpen: (String) -> Void
    let onClose: () -> Void

    @FocusState private var focused: Bool
    @State private var addingIn: String?
    @State private var targetedCard: String?
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView(.horizontal) {
                HStack(alignment: .top, spacing: 12) {
                    ForEach(model.phases, id: \.id) { phase in
                        BoardColumn(
                            model: model, phase: phase, translucent: translucent,
                            addingIn: $addingIn, targetedCard: $targetedCard,
                            onSelect: select,
                            onReveal: { reveal(phase.id, with: proxy) })
                            .id(phase.id)
                    }
                }
                .padding(12)
            }
        }
        .scrollIndicators(.automatic)
        .focusable()
        .focused($focused)
        .focusEffectDisabled()
        .onKeyPress(phases: [.down, .repeat], action: handleKey)
        // Esc on the board closes the open task: the panel never takes the keys back by itself.
        .onKeyPress(.escape) {
            guard addingIn == nil, openTaskId != nil else { return .ignored }
            onClose()
            return .handled
        }
        .onAppear { focused = true }
        .onChange(of: openTaskId) { _, new in
            if let new { model.select(taskId: new) } else { focused = true }
        }
        // Closing the new-task field hands the keyboard back to the board.
        .onChange(of: addingIn) { _, new in if new == nil { focused = true } }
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

    /// A click on a card: it closes any open "New task" field (an unsent title is discarded) and
    /// selects. The card already open in the panel keeps the keyboard where it is; otherwise
    /// the board takes it.
    private func select(_ taskId: String) {
        addingIn = nil
        model.select(taskId: taskId)
        if taskId != openTaskId { focused = true }
        onOpen(taskId)
    }

    /// Keeps the selected column on screen when it moves sideways.
    private func reveal(_ phaseId: String, with proxy: ScrollViewProxy) {
        withAnimation(Motion.move(Motion.peek, reduce: reduce)) { proxy.scrollTo(phaseId) }
    }

    private func handleKey(_ press: KeyPress) -> KeyPress.Result {
        // A column's new-task field owns the keyboard while it is open.
        guard addingIn == nil, let key = boardKey(press.key) else { return .ignored }
        // Only these four count: Caps Lock, numeric-pad and function flags are noise.
        var modifiers: BoardKeyModifiers = []
        if press.modifiers.contains(.shift) { modifiers.insert(.shift) }
        if press.modifiers.contains(.control) { modifiers.insert(.control) }
        if press.modifiers.contains(.option) { modifiers.insert(.option) }
        if press.modifiers.contains(.command) { modifiers.insert(.command) }
        guard let action = BoardKeyAction.resolve(key, modifiers: modifiers) else { return .ignored }
        switch action {
        case .select(let direction):
            model.select(direction)
            // The panel follows the board, so ↑/↓ never leave it showing another task.
            if openTaskId != nil, let id = model.selection, id != openTaskId { onOpen(id) }
        case .shiftPhase(let delta): model.shiftPhase(delta)
        case .reorder(let delta): model.reorder(delta)
        case .open:
            guard let id = model.selection else { return .ignored }
            onOpen(id)
        case .archive:
            guard let id = model.selection else { return .ignored }
            model.archive(id)
        }
        return .handled
    }

    private func boardKey(_ key: KeyEquivalent) -> BoardKey? {
        switch key {
        case .leftArrow: .left
        case .rightArrow: .right
        case .upArrow: .up
        case .downArrow: .down
        case .return: .return
        case .delete: .delete
        default: nil
        }
    }
}

private struct BoardColumn: View {
    let model: BoardModel
    let phase: PhaseRecord
    let translucent: Bool
    @Binding var addingIn: String?
    @Binding var targetedCard: String?
    let onSelect: (String) -> Void
    /// Called when the selection lands in this column, to bring it on screen.
    let onReveal: () -> Void

    @State private var columnTargeted = false
    @Environment(\.accessibilityReduceMotion) private var reduce

    private static let width: CGFloat = 270

    var body: some View {
        let tasks = model.tasks(in: phase.id)
        VStack(alignment: .leading, spacing: 0) {
            header(count: tasks.count)
            ScrollViewReader { proxy in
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
                // A created, moved or arrow-selected card stays visible. The key changes when the
                // selection enters this column or its place in it changes.
                .onChange(of: selectionKey(in: tasks)) { _, key in
                    guard let id = key?.id else { return }
                    onReveal()
                    withAnimation(Motion.move(Motion.peek, reduce: reduce)) { proxy.scrollTo(id) }
                }
            }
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

    private struct SelectionKey: Hashable {
        let id: String
        let index: Int
    }

    private func selectionKey(in tasks: [TaskRecord]) -> SelectionKey? {
        guard let id = model.selection, let index = tasks.firstIndex(where: { $0.id == id }) else { return nil }
        return SelectionKey(id: id, index: index)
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
                isSelected: model.selection == task.id, onOpen: { onSelect(task.id) })
        }
        .onTapGesture { onSelect(task.id) }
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
                .editsText()
                .onSubmit {
                    if model.create(title: title, in: phase.id) != nil { title = "" }
                    fieldFocused = true
                }
                .onExitCommand {
                    title = ""
                    addingIn = nil
                }
                // After the field is in the window: focusing in the same pass is lost.
                .task {
                    await Task.yield()
                    fieldFocused = true
                }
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

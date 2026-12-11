import SwiftUI
import UniformTypeIdentifiers
import StrataKit

extension UTType {
    /// A checklist item dragged to reorder (declared in Info.plist).
    static let strataChecklistItem = UTType(exportedAs: "dev.strata.checklist-item")
}

private struct ChecklistDragItem: Codable, Transferable {
    let itemId: String

    static var transferRepresentation: some TransferRepresentation {
        CodableRepresentation(contentType: .strataChecklistItem)
    }
}

/// Where the keyboard is inside the panel. `container` is "no text field": ↑/↓ and Esc act on the panel.
enum PanelFocus: Hashable {
    case container
    case title
    case description
    case checklist(String)
    case newChecklistItem

    var textField: TaskTextField? {
        switch self {
        case .title: .title
        case .description: .description
        case .checklist(let id): .checklist(id)
        case .container, .newChecklistItem: nil
        }
    }
}

/// Slides the open task in over the right of the work card, or fills the card in full screen.
struct TaskPanelOverlay: View {
    let panel: TaskPanelModel
    let app: AppModel
    /// The active theme and the window's mode: the panel sits on the same backdrop as the window edge.
    let theme: ThemeRecord
    let dark: Bool
    /// Where the window draws that backdrop, in global coordinates.
    let backdropFrame: CGRect
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var panelFrame: CGRect = .zero
    @State private var monitor = OutsideClickMonitor()
    /// The task a draft just became: its panel opens with the keyboard still in the title.
    @State private var titleFocusFor: String?

    static let width: CGFloat = 420

    var body: some View {
        ZStack(alignment: .trailing) {
            if panel.fullScreen, let detail = panel.detail {
                TaskPanelView(panel: panel, detail: detail, app: app, fullScreen: true)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .environment(\.colorScheme, textScheme)
                    .background(backdrop)
                    .transition(.opacity)
            } else if panel.isOpen {
                Group {
                    if let detail = panel.detail {
                        TaskPanelView(panel: panel, detail: detail, app: app, fullScreen: false,
                                      focusesTitle: titleFocusFor == detail.task?.id)
                    } else if let draft = panel.newTask {
                        TaskDraftView(panel: panel, app: app, draft: draft) { titleFocusFor = $0 }
                            .id(draft)
                    }
                }
                .frame(width: Self.width)
                .frame(maxHeight: .infinity)
                .overlay(Rectangle().strokeBorder(Color.primary.opacity(0.08), lineWidth: 1).allowsHitTesting(false))
                .environment(\.colorScheme, textScheme)
                .background(backdrop)
                .shadow(color: .black.opacity(0.25), radius: 14, x: -2, y: 0)
                .background(GeometryReader { proxy in
                    Color.clear.onAppear { panelFrame = proxy.frame(in: .global) }
                        .onChange(of: proxy.frame(in: .global)) { panelFrame = $1 }
                })
                .transition(Motion.slide(from: .trailing, reduce: reduce))
            }
        }
        // Fills the card so the panel hugs the trailing edge; empty, it passes clicks through.
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing)
        // The title focus is for the first showing of the task a draft became: once the
        // panel shows anything else (or closes), reopening that task starts in the container.
        .onChange(of: panel.openTaskId) { _, id in
            if id != titleFocusFor { titleFocusFor = nil }
        }
        .animation(Motion.move(Motion.panel, reduce: reduce), value: panel.isOpen)
        .animation(Motion.move(Motion.panel, reduce: reduce), value: panel.fullScreen)
        // A click that starts and ends outside the side panel closes it (never in full screen).
        // A draft closes the same way, creating its task if it has a title.
        .onChange(of: panel.isOpen && !panel.fullScreen, initial: true) { _, active in
            if active {
                monitor.start(panel: panel, frame: { panelFrame })
            } else {
                monitor.stop()
            }
        }
        .onDisappear { monitor.stop() }
    }

    /// The slice of the window's backdrop behind the panel: the gradient at the window's size,
    /// shifted by the panel's position, so it matches the edge beside the card. Drawn in the
    /// window's mode (the card may have switched its own).
    private var backdrop: some View {
        GeometryReader { proxy in
            let own = proxy.frame(in: .global)
            let window = backdropFrame.isEmpty ? own : backdropFrame
            ThemeBackground(theme: theme, ignoresSafeArea: false)
                .environment(\.colorScheme, dark ? .dark : .light)
                .frame(width: window.width, height: window.height)
                .offset(x: window.minX - own.minX, y: window.minY - own.minY)
        }
        .clipped()
        .allowsHitTesting(false)
    }

    /// The mode the panel's text takes so it reads on that backdrop, as the sidebar does.
    private var textScheme: ColorScheme { ThemeBackground.textScheme(theme, dark: dark) }
}

/// Closes the side panel on a click outside it. The event is always passed on, so the click
/// still does its job (navigates, selects, opens another card).
@MainActor
private final class OutsideClickMonitor {
    private var token: Any?
    private var downPoint: CGPoint?
    private var downOnScreen: CGPoint = .zero
    private var downOpenCount = 0
    private var downBlocked = false

    func start(panel: TaskPanelModel, frame: @escaping () -> CGRect) {
        guard token == nil else { return }
        token = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseUp]) { [weak self] event in
            // Local monitors run on the main thread.
            MainActor.assumeIsolated { self?.handle(event, panel: panel, frame: frame()) }
            return event
        }
    }

    func stop() {
        if let token { NSEvent.removeMonitor(token) }
        token = nil
        downPoint = nil
    }

    private func handle(_ event: NSEvent, panel: TaskPanelModel, frame: CGRect) {
        guard let window = event.window, window === NSApp.mainWindow, window.attachedSheet == nil,
              let content = window.contentView else { return }
        // SwiftUI's global space is top-left origin; window coordinates are bottom-left.
        let p = CGPoint(x: event.locationInWindow.x, y: content.bounds.height - event.locationInWindow.y)
        // The travel is measured on screen: dragging the window keeps the point still in it.
        let onScreen = window.convertPoint(toScreen: event.locationInWindow)
        switch event.type {
        case .leftMouseDown:
            downPoint = p
            downOnScreen = onScreen
            downOpenCount = panel.openCount
            // A popover is a child window; the click that dismisses it must not close the panel.
            downBlocked = !(window.childWindows ?? []).isEmpty || !window.isKeyWindow
        case .leftMouseUp:
            guard let start = downPoint else { return }
            downPoint = nil
            let startOnScreen = downOnScreen
            let before = downOpenCount
            let blocked = downBlocked
            // A click on a card opens it during this event; only if nothing opened do we close.
            DispatchQueue.main.async {
                if !panel.fullScreen, OutsideClick.shouldClose(
                    down: start, up: p, panel: frame, downOnScreen: startOnScreen, upOnScreen: onScreen,
                    openCountAtDown: before,
                    openCountNow: panel.openCount, blocked: blocked) { panel.close() }
            }
        default: break
        }
    }
}

private enum PanelTab { case details, history }

struct TaskPanelView: View {
    let panel: TaskPanelModel
    let detail: TaskDetailModel
    let app: AppModel
    let fullScreen: Bool
    /// Opens with the keyboard in the title (a draft just created this task) instead of the panel.
    var focusesTitle = false

    @State private var tab: PanelTab = .details
    @State private var showMove = false
    @FocusState private var focus: PanelFocus?

    var body: some View {
        VStack(spacing: 0) {
            header
            Group {
                if fullScreen {
                    HStack(alignment: .top, spacing: 0) {
                        ScrollView {
                            TaskDetailsContent(detail: detail, app: app, focus: $focus)
                                .frame(maxWidth: 680)
                                .frame(maxWidth: .infinity)
                                .padding(24)
                        }
                        TaskHistoryList(detail: detail, insets: EdgeInsets(top: 24, leading: 0, bottom: 24, trailing: 24))
                            .frame(width: 320)
                    }
                } else if tab == .details {
                    ScrollView {
                        TaskDetailsContent(detail: detail, app: app, focus: $focus)
                            .padding(.horizontal, 14).padding(.top, 4).padding(.bottom, 14)
                    }
                } else {
                    TaskHistoryList(detail: detail)
                }
            }
            // A new identity per task: field state, focus and pending saves never carry over.
            .id(detail.task?.id)
        }
        .focusable()
        .focused($focus, equals: .container)
        .focusEffectDisabled()
        .editsText()
        .onAppear { focus = .container }
        .task {
            guard focusesTitle else { return }
            // After the field is in the window: focusing in the same pass is lost.
            await Task.yield()
            focus = .title
            // Focus selects the whole title; the caret goes to the end so typing carries on.
            await Task.yield()
            if let editor = NSApp.keyWindow?.firstResponder as? NSTextView {
                editor.setSelectedRange(NSRange(location: (editor.string as NSString).length, length: 0))
            }
        }
        .onChange(of: panel.openTaskId) { focus = .container }
        .onKeyPress(.upArrow) { arrow { panel.showPrevious() } }
        .onKeyPress(.downArrow) { arrow { panel.showNext() } }
        .onKeyPress(.escape) {
            // First Esc leaves a text field; the next one closes (or leaves full screen).
            if focus != .container { focus = .container; return .handled }
            if fullScreen { panel.toggleFullScreen() } else { panel.close() }
            return .handled
        }
        .sheet(isPresented: $showMove) { MoveToScopeSheet(app: app, detail: detail) }
        .pendingMoveAlert(detail.pendingMove, cancel: { detail.cancelMove($0) }, confirm: { detail.confirmMove($0) })
        .alert(
            L("Other tasks depend on this one"),
            isPresented: Binding(get: { detail.pendingArchive != nil }, set: { if !$0 { detail.cancelArchive() } }),
            presenting: detail.pendingArchive
        ) { _ in
            Button(L("Cancel"), role: .cancel) { detail.cancelArchive() }
            Button(L("Archive anyway")) { detail.confirmArchive() }
        } message: { dependents in
            Text(verbatim: dependents.joined(separator: "\n"))
        }
    }

    /// ↑/↓ walk the list only when no text field has the keyboard.
    private func arrow(_ action: () -> Void) -> KeyPress.Result {
        guard focus == .container else { return .ignored }
        action()
        return .handled
    }

    private var header: some View {
        HStack(spacing: 6) {
            if fullScreen {
                Text(verbatim: detail.task?.displayId ?? "")
                    .font(.callout.monospaced()).foregroundStyle(.secondary)
            } else {
                Picker("", selection: $tab) {
                    Text(L("Details")).tag(PanelTab.details)
                    Text(L("History")).tag(PanelTab.history)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .frame(width: 180)
            }
            Spacer(minLength: 0)
            Button { panel.toggleFullScreen() } label: {
                Image(systemName: fullScreen
                      ? "arrow.down.right.and.arrow.up.left" : "arrow.up.left.and.arrow.down.right")
                    .iconButton()
            }
            .buttonStyle(.plain)
            .keyboardShortcut(.return, modifiers: .command)
            .help(fullScreen ? L("Back to panel (⌘↩)") : L("Full screen (⌘↩)"))
            .accessibilityLabel(fullScreen ? L("Back to panel") : L("Full screen"))
            if !detail.isReadOnly { actionsMenu }
            Button { panel.close() } label: { Image(systemName: "xmark").iconButton() }
                .buttonStyle(.plain)
                .help(L("Close (Esc)"))
                .accessibilityLabel(L("Close"))
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }

    private var actionsMenu: some View {
        Menu {
            Button(detail.task?.pinned == true ? L("Unpin") : L("Pin")) {
                detail.setPinned(!(detail.task?.pinned ?? false))
            }
            Button(L("Archive")) { detail.archive() }
            Divider()
            Button(L("Move to another project…")) { showMove = true }
        } label: {
            Image(systemName: "ellipsis").iconButton()
        }
        .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(L("More actions"))
    }
}

@MainActor private extension Image {
    /// A square icon target with the soft hover background.
    func iconButton() -> some View {
        self.font(.callout)
            .frame(width: 26, height: 26)
            .hoverHighlight(cornerRadius: 6)
            .contentShape(Rectangle())
    }
}

/// A new task before it exists: only its title can be written. It is created on ↩, when the
/// title loses the keyboard, after a short pause in typing, or when the panel closes.
private struct TaskDraftView: View {
    let panel: TaskPanelModel
    let app: AppModel
    let draft: TaskDraft
    /// Called with the new task's id when this view created it.
    let onCreated: (String) -> Void

    @FocusState private var focused: Bool
    @State private var saveTask: Task<Void, Never>?

    private static let pause: Duration = .milliseconds(800)

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Spacer(minLength: 0)
                Button { panel.close() } label: { Image(systemName: "xmark").iconButton() }
                    .buttonStyle(.plain)
                    .help(L("Close (Esc)"))
                    .accessibilityLabel(L("Close"))
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    TextField(L("Task title"), text: Binding(get: { panel.newTaskTitle }, set: { panel.newTaskTitle = $0 }),
                              axis: .vertical)
                        .textFieldStyle(.plain)
                        .font(.title2.weight(.semibold))
                        .lineLimit(1...6)
                        .focused($focused)
                        .onSubmit(create)
                        .onExitCommand { panel.close() }
                        .padding(.horizontal, 4).padding(.top, 4).padding(.bottom, 6)
                    properties
                }
                .padding(.horizontal, 14).padding(.top, 4).padding(.bottom, 14)
            }
        }
        .editsText()
        // After the field is in the window: focusing in the same pass is lost.
        .task {
            await Task.yield()
            focused = true
        }
        .onChange(of: focused) { _, now in if !now { create() } }
        .onChange(of: panel.newTaskTitle) {
            saveTask?.cancel()
            saveTask = Task { @MainActor in
                try? await Task.sleep(for: Self.pause)
                guard !Task.isCancelled else { return }
                create()
            }
        }
        .onDisappear { saveTask?.cancel() }
    }

    /// A blank title creates nothing and leaves the draft as it is.
    private func create() {
        saveTask?.cancel()
        // The panel may already have moved on (closed, or another task opened).
        guard panel.newTask == draft, let id = panel.commitDraft() else { return }
        onCreated(id)
    }

    /// The task's properties as they will start: the phase, and the rest dimmed until it exists.
    private var properties: some View {
        let phase = (try? app.store.phases(scope: draft.scope))?.first { $0.id == draft.phaseId }
        return PanelCard {
            VStack(alignment: .leading, spacing: 0) {
                PropertyRow(title: L("Phase")) {
                    HStack(spacing: 6) {
                        Circle().fill(Color(hex: phase?.color ?? "") ?? .gray).frame(width: 8, height: 8)
                        Text(verbatim: phase?.name ?? "")
                    }
                }
                Group {
                    PropertyRow(title: L("Priority")) { Text(L("No priority")) }
                    PropertyRow(title: L("Labels")) { Text(L("Add labels")) }
                    PropertyRow(title: L("Assignee")) { Text(L("No assignee")) }
                    PropertyRow(title: L("Start")) { Text(L("Add date")) }
                    PropertyRow(title: L("Due")) { Text(L("Add date")) }
                }
                .foregroundStyle(.tertiary)
                .disabled(true)
            }
        }
    }
}

/// One block of the panel: a rounded card with a translucent fill over the panel's backdrop.
struct PanelCard<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        content
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(12)
            .background(Color.primary.opacity(0.06), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}

/// The grey heading at the top of a card.
private struct CardHeading: View {
    let text: String
    var body: some View {
        Text(verbatim: text).font(.callout).foregroundStyle(.secondary)
    }
}

// MARK: - Details

/// Identifier, title and pin, then the property, description, checklist and dependency cards. Text goes through
/// `detail.draft`; it is saved on leaving the field and after a short pause while typing.
struct TaskDetailsContent: View {
    let detail: TaskDetailModel
    let app: AppModel
    var focus: FocusState<PanelFocus?>.Binding

    @State private var saveTask: Task<Void, Never>?
    @State private var newItem = ""
    @State private var addingDependency = false
    @State private var confirmDelete = false

    private static let pause: Duration = .milliseconds(600)

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if detail.isReadOnly { archivedBanner }
            titleHeader.padding(.horizontal, 4).padding(.bottom, 6)
            properties
            descriptionField
            checklistSection
            dependenciesSection
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onChange(of: focus.wrappedValue) { old, new in
            saveTask?.cancel()
            if let old, let field = old.textField, detail.editingField == field {
                detail.commit(field, text: detail.draft)
            }
            if let new, let field = new.textField { detail.beginEditing(field) }
        }
        .onChange(of: detail.draft) {
            // Typing (not the draft set when a field gains focus) starts the pause.
            guard let field = detail.editingField, detail.draft != stored(field) else { return }
            scheduleSave(field)
        }
        .onDisappear {
            saveTask?.cancel()
            if let field = detail.editingField { detail.commit(field, text: detail.draft) }
            // A half-typed checklist item is kept too. `detail` is this view's own task's model
            // (a new one per task), so on a switch it lands on the task being left.
            if !newItem.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                detail.addChecklistItem(newItem)
                newItem = ""
            }
        }
        .confirmationDialog(
            L("Delete this task permanently?"), isPresented: $confirmDelete, titleVisibility: .visible
        ) {
            Button(L("Delete permanently"), role: .destructive) { detail.deletePermanently() }
            Button(L("Cancel"), role: .cancel) {}
        } message: {
            Text(L("This can't be undone."))
        }
    }

    // MARK: Saving text

    private func stored(_ field: TaskTextField) -> String? {
        switch field {
        case .title: detail.task?.title
        case .description: detail.task?.descriptionMd
        case .checklist(let id): detail.checklist.first { $0.id == id }?.text
        }
    }

    /// After a pause the text is saved while the user keeps typing: `commit` ends the edit
    /// (and with it the protection from reloads), so the edit is begun again straight away
    /// and the draft put back exactly as typed.
    private func scheduleSave(_ field: TaskTextField) {
        saveTask?.cancel()
        saveTask = Task { @MainActor in
            try? await Task.sleep(for: Self.pause)
            guard !Task.isCancelled, detail.editingField == field else { return }
            let typed = detail.draft
            detail.commit(field, text: typed)
            detail.beginEditing(field)
            detail.draft = typed
        }
    }

    private func binding(_ field: TaskTextField) -> Binding<String> {
        Binding(
            get: { detail.editingField == field ? detail.draft : (stored(field) ?? "") },
            // Only the field being edited writes the draft; editing begins from the focus change.
            set: { if detail.editingField == field { detail.draft = $0 } })
    }

    // MARK: Sections

    private var archivedBanner: some View {
        PanelCard {
            VStack(alignment: .leading, spacing: 8) {
                Label(L("This task is archived"), systemImage: "archivebox")
                HStack {
                    Button(L("Restore")) { detail.restore() }
                    Button(L("Delete permanently"), role: .destructive) { confirmDelete = true }
                }
            }
        }
    }

    /// The identifier, then the title with the pin switch beside its first line.
    private var titleHeader: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(verbatim: detail.task?.displayId ?? "")
                .font(.callout.monospaced()).foregroundStyle(.secondary)
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                TextField(L("Task title"), text: binding(.title), axis: .vertical)
                    .textFieldStyle(.plain)
                    .font(.title2.weight(.semibold))
                    .lineLimit(1...6)
                    .focused(focus, equals: .title)
                    .onSubmit { focus.wrappedValue = .container }
                    .disabled(detail.isReadOnly)
                Toggle(L("Pinned"), isOn: Binding(get: { detail.task?.pinned ?? false }, set: { detail.setPinned($0) }))
                    .toggleStyle(.switch)
                    .controlSize(.small)
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .fixedSize()
                    .disabled(detail.isReadOnly)
            }
        }
    }

    private var properties: some View {
        PanelCard {
            VStack(alignment: .leading, spacing: 0) {
                PropertyRow(title: L("Phase")) { PhaseMenu(detail: detail) }
                PropertyRow(title: L("Priority")) { PriorityMenu(detail: detail) }
                PropertyRow(title: L("Labels")) { LabelsPicker(detail: detail) }
                PropertyRow(title: L("Assignee")) { AssigneePicker(detail: detail) }
                PropertyRow(title: L("Start")) {
                    DateField(value: detail.task?.startDate) { detail.setStart($0) }
                }
                PropertyRow(title: L("Due")) {
                    DateField(value: detail.task?.dueDate) { detail.setDue($0) }
                }
            }
        }
        .disabled(detail.isReadOnly)
    }

    private var descriptionField: some View {
        PanelCard {
            VStack(alignment: .leading, spacing: 6) {
                CardHeading(text: L("Description"))
                TextEditor(text: binding(.description))
                    .font(.body)
                    .scrollContentBackground(.hidden)
                    .focused(focus, equals: .description)
                    .frame(minHeight: 90)
                    .disabled(detail.isReadOnly)
            }
        }
    }

    /// "Checklist · 1/3" once it has items.
    private var checklistHeading: String {
        let items = detail.checklist
        guard !items.isEmpty else { return L("Checklist") }
        return L("Checklist") + " · \(items.filter(\.done).count)/\(items.count)"
    }

    private var checklistSection: some View {
        PanelCard {
            VStack(alignment: .leading, spacing: 4) {
                CardHeading(text: checklistHeading)
                ForEach(Array(detail.checklist.enumerated()), id: \.element.id) { index, item in
                    checklistRow(item, index: index)
                }
                if !detail.isReadOnly {
                    HStack(spacing: 6) {
                        Image(systemName: "plus").foregroundStyle(.secondary).frame(width: 20)
                        TextField(L("Add item"), text: $newItem)
                            .textFieldStyle(.plain)
                            .focused(focus, equals: .newChecklistItem)
                            .onSubmit {
                                detail.addChecklistItem(newItem)
                                newItem = ""
                            }
                    }
                    .padding(.vertical, 2)
                }
            }
        }
    }

    private func checklistRow(_ item: ChecklistItemRecord, index: Int) -> some View {
        HStack(spacing: 6) {
            Button { detail.setChecklistDone(item.id, !item.done) } label: {
                Image(systemName: item.done ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(item.done ? Color.accentColor : .secondary)
                    .frame(width: 20)
            }
            .buttonStyle(.plain)
            .disabled(detail.isReadOnly)
            .accessibilityLabel(item.text)
            .accessibilityValue(item.done ? L("Done") : L("Not done"))
            TextField("", text: binding(.checklist(item.id)))
                .accessibilityLabel(L("Checklist item"))
                .textFieldStyle(.plain)
                .strikethrough(item.done)
                .foregroundStyle(item.done ? .secondary : .primary)
                .focused(focus, equals: .checklist(item.id))
                .onSubmit { focus.wrappedValue = .container }
                .disabled(detail.isReadOnly)
            if !detail.isReadOnly {
                Button { detail.removeChecklistItem(item.id) } label: {
                    Image(systemName: "trash").foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .help(L("Delete item"))
                .accessibilityLabel(L("Delete item"))
                Image(systemName: "line.3.horizontal")
                    .foregroundStyle(.tertiary)
                    .draggable(ChecklistDragItem(itemId: item.id))
                    .help(L("Drag to reorder (⌥⌘↑/↓)"))
                    .accessibilityHidden(true)
            }
        }
        .padding(.vertical, 2)
        .hoverHighlight(cornerRadius: 5)
        // ⌥⌘↑/↓: the keyboard equivalent of dragging the row. Menu-style shortcuts run before
        // the text field's editor, which swallows plain key presses.
        .background {
            if !detail.isReadOnly, focus.wrappedValue == .checklist(item.id) {
                Group {
                    Button("") { moveChecklist(item, index: index, delta: -1) }
                        .keyboardShortcut(.upArrow, modifiers: [.option, .command])
                    Button("") { moveChecklist(item, index: index, delta: 1) }
                        .keyboardShortcut(.downArrow, modifiers: [.option, .command])
                }
                .frame(width: 0, height: 0).opacity(0).allowsHitTesting(false).accessibilityHidden(true)
            }
        }
        .dropDestination(for: ChecklistDragItem.self) { items, _ in
            guard let dragged = items.first else { return false }
            detail.moveChecklistItem(dragged.itemId, to: index)
            return true
        }
        .accessibilityElement(children: .contain)
        .accessibilityActions {
            if !detail.isReadOnly {
                if let up = ChecklistOrder.target(index: index, count: detail.checklist.count, delta: -1) {
                    Button(L("Move up")) { detail.moveChecklistItem(item.id, to: up) }
                }
                if let down = ChecklistOrder.target(index: index, count: detail.checklist.count, delta: 1) {
                    Button(L("Move down")) { detail.moveChecklistItem(item.id, to: down) }
                }
            }
        }
    }

    private func moveChecklist(_ item: ChecklistItemRecord, index: Int, delta: Int) {
        if let target = ChecklistOrder.target(index: index, count: detail.checklist.count, delta: delta) {
            detail.moveChecklistItem(item.id, to: target)
        }
    }

    private var dependenciesSection: some View {
        PanelCard {
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    CardHeading(text: L("Dependencies"))
                    Spacer(minLength: 0)
                    if !detail.isReadOnly {
                        Button { addingDependency = true } label: { Image(systemName: "plus") }
                            .buttonStyle(.plain)
                            .help(L("Add dependency"))
                            .accessibilityLabel(L("Add dependency"))
                            .popover(isPresented: $addingDependency, arrowEdge: .bottom) {
                                DependencyAdder(app: app, detail: detail) { addingDependency = false }
                            }
                    }
                }
                ForEach(detail.dependencies, id: \.id) { dependency in
                    dependencyRow(dependency)
                }
            }
        }
    }

    private func dependencyRow(_ dependency: DependencyRecord) -> some View {
        HStack(spacing: 6) {
            if dependency.kind == .task {
                // A task dependency resolves by itself when the other task is done.
                Image(systemName: dependency.resolved ? "checkmark.circle.fill" : "hourglass")
                    .foregroundStyle(.secondary).frame(width: 20)
            } else {
                Button { detail.setDependencyResolved(dependency.id, !dependency.resolved) } label: {
                    Image(systemName: dependency.resolved ? "checkmark.circle.fill" : "circle")
                        .foregroundStyle(dependency.resolved ? Color.accentColor : .secondary)
                        .frame(width: 20)
                }
                .buttonStyle(.plain)
                .disabled(detail.isReadOnly)
                .accessibilityLabel(dependency.label)
                .accessibilityValue(dependency.resolved ? L("Resolved") : L("Pending"))
            }
            VStack(alignment: .leading, spacing: 0) {
                Text(verbatim: dependency.label).strikethrough(dependency.resolved)
                if dependency.kind == .person, !dependency.note.isEmpty {
                    Text(verbatim: dependency.note).font(.caption).foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 0)
            if !detail.isReadOnly {
                Button { detail.removeDependency(dependency.id) } label: {
                    Image(systemName: "xmark").foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .help(L("Remove dependency"))
                .accessibilityLabel(L("Remove dependency"))
            }
        }
        .padding(.vertical, 2)
        .hoverHighlight(cornerRadius: 5)
    }
}

/// Popover to add a dependency: another task of the same scope, a person with a note, or an external action.
private struct DependencyAdder: View {
    let app: AppModel
    let detail: TaskDetailModel
    let done: () -> Void

    private enum Kind { case task, person, external }

    @State private var kind: Kind = .task
    @State private var query = ""
    @State private var candidates: [TaskRecord] = []
    @State private var personId: String?
    @State private var note = ""
    @State private var text = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Picker("", selection: $kind) {
                Text(L("Task")).tag(Kind.task)
                Text(L("Person")).tag(Kind.person)
                Text(L("External")).tag(Kind.external)
            }
            .pickerStyle(.segmented).labelsHidden()
            switch kind {
            case .task: taskList
            case .person: personForm
            case .external: externalForm
            }
        }
        .padding(12)
        .frame(width: 280)
        .editsText()
        .onAppear { loadCandidates() }
    }

    private var taskList: some View {
        VStack(alignment: .leading, spacing: 4) {
            TextField(L("Search tasks"), text: $query).textFieldStyle(.roundedBorder)
            let shown = candidates.filter {
                query.isEmpty || $0.title.localizedCaseInsensitiveContains(query)
                    || $0.displayId.localizedCaseInsensitiveContains(query)
            }
            ForEach(shown.prefix(8), id: \.id) { task in
                Button {
                    detail.addDependency(.task(taskId: task.id))
                    done()
                } label: {
                    Text(verbatim: "\(task.displayId) \(task.title)")
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.vertical, 2).padding(.horizontal, 4)
                        .hoverHighlight(cornerRadius: 5)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            if shown.isEmpty { Text(L("No matching tasks")).foregroundStyle(.secondary).font(.callout) }
        }
    }

    private var personForm: some View {
        VStack(alignment: .leading, spacing: 8) {
            Picker(L("Person"), selection: $personId) {
                Text(L("Choose…")).tag(String?.none)
                ForEach(detail.people, id: \.id) { Text(verbatim: $0.name).tag(Optional($0.id)) }
            }
            TextField(L("Note"), text: $note).textFieldStyle(.roundedBorder)
            Button(L("Add")) {
                guard let personId else { return }
                detail.addDependency(.person(personId: personId, note: note))
                done()
            }
            .disabled(personId == nil)
        }
    }

    private var externalForm: some View {
        VStack(alignment: .leading, spacing: 8) {
            TextField(L("What are you waiting for?"), text: $text).textFieldStyle(.roundedBorder)
                .onSubmit(addExternal)
            Button(L("Add"), action: addExternal)
                .disabled(text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        }
    }

    private func addExternal() {
        let value = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !value.isEmpty else { return }
        detail.addDependency(.external(text: value))
        done()
    }

    private func loadCandidates() {
        guard let task = detail.task else { return }
        let linked = Set(detail.dependencies.compactMap(\.targetTaskId))
        candidates = ((try? app.store.listTasks(scope: task.scope, everywhere: false, pinnedOnly: false)) ?? [])
            .filter { $0.id != task.id && !$0.archived && !linked.contains($0.id) }
            .sorted { DisplayId.precedes($0.displayId, $1.displayId) }
    }
}

// MARK: - History

struct TaskHistoryList: View {
    let detail: TaskDetailModel
    /// Room around the card: the side panel's by default.
    var insets = EdgeInsets(top: 4, leading: 14, bottom: 14, trailing: 14)

    var body: some View {
        ScrollView {
            PanelCard {
                if detail.history.isEmpty {
                    Text(L("No history yet")).foregroundStyle(.secondary)
                } else {
                    LazyVStack(alignment: .leading, spacing: 10) {
                        // The core already returns it newest first.
                        ForEach(detail.history) { line in
                            VStack(alignment: .leading, spacing: 2) {
                                Text(verbatim: line.text)
                                HStack(spacing: 6) {
                                    Text(verbatim: line.date.formatted(
                                        Date.FormatStyle(date: .abbreviated, time: .shortened).locale(AppLanguage.locale)))
                                    Text(line.byAgent ? L("Agent") : L("App"))
                                        .padding(.horizontal, 5)
                                        .background(
                                            (line.byAgent ? Color.purple : Color.secondary).opacity(0.18), in: Capsule())
                                }
                                .font(.caption).foregroundStyle(.secondary)
                            }
                            .accessibilityElement(children: .combine)
                        }
                    }
                }
            }
            .padding(insets)
        }
    }
}

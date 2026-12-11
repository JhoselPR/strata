import SwiftUI
import StrataKit

/// "yyyy-MM-dd" as the core stores dates, to and from `Date`.
extension TaskDates {
    private static let iso: DateFormatter = {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd"
        return f
    }()

    static func date(_ value: String) -> Date? { iso.date(from: value) }
    static func string(_ date: Date) -> String { iso.string(from: date) }
}

/// Just the level: the row's own title already says "Priority".
func priorityName(_ priority: UInt8) -> String {
    switch priority {
    case 1: L("Low")
    case 2: L("Medium")
    case 3: L("High")
    case 4: L("Urgent")
    default: L("No priority")
    }
}

/// A coloured dot, as phases and labels show.
private struct ColorDot: View {
    let hex: String
    var body: some View {
        Circle().fill(Color(hex: hex) ?? .gray).frame(width: 8, height: 8)
    }
}

/// A one-line row of a property: its name on the left, its control on the right.
struct PropertyRow<Control: View>: View {
    let title: String
    @ViewBuilder var control: Control

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            Text(verbatim: title).font(.callout).foregroundStyle(.secondary).frame(width: 84, alignment: .leading)
            control
            Spacer(minLength: 0)
        }
        .frame(minHeight: 28)
    }
}

/// A control that looks like a pill and opens a menu or popover.
private struct PillLabel<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        HStack(spacing: 4) { content }
            .font(.callout)
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .hoverHighlight(cornerRadius: 6)
            .contentShape(Rectangle())
    }
}

struct PhaseMenu: View {
    let detail: TaskDetailModel

    var body: some View {
        let current = detail.phases.first { $0.id == detail.task?.phaseId }
        Menu {
            ForEach(detail.phases.filter { !$0.hidden || $0.id == current?.id }, id: \.id) { phase in
                Button { detail.setPhase(phase.id) } label: {
                    if phase.id == current?.id { Label(phase.name, systemImage: "checkmark") } else { Text(verbatim: phase.name) }
                }
            }
        } label: {
            PillLabel {
                if let current { ColorDot(hex: current.color); Text(verbatim: current.name) }
            }
        }
        .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(L("Phase"))
    }
}

struct PriorityMenu: View {
    let detail: TaskDetailModel

    var body: some View {
        let current = detail.task?.priority ?? 0
        Menu {
            ForEach([UInt8](0...4), id: \.self) { value in
                Button { detail.setPriority(value) } label: {
                    if value == current {
                        Label(priorityName(value), systemImage: "checkmark")
                    } else {
                        Text(verbatim: priorityName(value))
                    }
                }
            }
        } label: {
            PillLabel {
                if current > 0 { Image(systemName: "flag.fill").foregroundStyle(priorityColor(current)) }
                Text(verbatim: priorityName(current))
            }
        }
        .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(L("Priority"))
    }

    private func priorityColor(_ p: UInt8) -> Color {
        switch p {
        case 1: .blue
        case 2: .yellow
        case 3: .orange
        default: .red
        }
    }
}

/// A one-line field that creates what is typed, for the pickers.
private struct CreateField: View {
    let prompt: String
    let onCreate: (String) -> Void
    @State private var text = ""

    var body: some View {
        TextField(prompt, text: $text)
            .textFieldStyle(.roundedBorder)
            .editsText()
            .onSubmit {
                let name = text.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !name.isEmpty else { return }
                onCreate(name)
                text = ""
            }
    }
}

struct LabelsPicker: View {
    let detail: TaskDetailModel
    @State private var open = false

    var body: some View {
        let selected = detail.task?.labelIds ?? []
        let chosen = detail.labels.filter { selected.contains($0.id) }
        Button { open = true } label: {
            PillLabel {
                if chosen.isEmpty {
                    Text(L("Add labels")).foregroundStyle(.secondary)
                } else {
                    ForEach(chosen, id: \.id) { label in
                        Text(verbatim: label.name)
                            .font(.caption)
                            .padding(.horizontal, 6).padding(.vertical, 1)
                            .background((Color(hex: label.color) ?? .gray).opacity(0.25), in: Capsule())
                    }
                }
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(L("Labels"))
        .popover(isPresented: $open, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: 4) {
                ForEach(detail.labels, id: \.id) { label in
                    let on = selected.contains(label.id)
                    Button {
                        detail.setLabels(on ? selected.filter { $0 != label.id } : selected + [label.id])
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: on ? "checkmark.square.fill" : "square")
                            ColorDot(hex: label.color)
                            Text(verbatim: label.name)
                            Spacer(minLength: 0)
                        }
                        .padding(.vertical, 2).padding(.horizontal, 4)
                        .hoverHighlight(cornerRadius: 5)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
                if detail.labels.isEmpty {
                    Text(L("No labels yet")).foregroundStyle(.secondary).font(.callout)
                }
                Divider()
                CreateField(prompt: L("New label")) { name in
                    if let created = detail.createLabel(named: name) {
                        detail.setLabels((detail.task?.labelIds ?? []) + [created.id])
                    }
                }
            }
            .padding(10)
            .frame(width: 230)
        }
    }
}

struct AssigneePicker: View {
    let detail: TaskDetailModel
    @State private var open = false

    var body: some View {
        let current = detail.people.first { $0.id == detail.task?.assigneeId }
        Button { open = true } label: {
            PillLabel {
                if let current {
                    PersonBadge(person: current)
                    Text(verbatim: current.name)
                } else {
                    Text(L("No assignee")).foregroundStyle(.secondary)
                }
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(L("Assignee"))
        .popover(isPresented: $open, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: 4) {
                row(person: nil, selected: current == nil)
                ForEach(detail.people, id: \.id) { row(person: $0, selected: $0.id == current?.id) }
                Divider()
                CreateField(prompt: L("New person")) { name in
                    if let created = detail.createPerson(named: name) {
                        detail.setAssignee(created.id)
                        open = false
                    }
                }
            }
            .padding(10)
            .frame(width: 230)
        }
    }

    private func row(person: PersonRecord?, selected: Bool) -> some View {
        Button {
            detail.setAssignee(person?.id)
            open = false
        } label: {
            HStack(spacing: 6) {
                if let person { PersonBadge(person: person); Text(verbatim: person.name) } else { Text(L("No assignee")) }
                Spacer(minLength: 0)
                if selected { Image(systemName: "checkmark") }
            }
            .padding(.vertical, 2).padding(.horizontal, 4)
            .hoverHighlight(cornerRadius: 5)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

struct PersonBadge: View {
    let person: PersonRecord
    var body: some View {
        Text(verbatim: PersonInitials.of(person.name))
            .font(.caption2.weight(.semibold))
            .foregroundStyle(.white)
            .frame(width: 20, height: 20)
            .background(Color(hex: person.color) ?? .gray, in: Circle())
    }
}

/// A date that can be empty: "Add date" until one is picked, then the date and a clear button.
/// Either pill opens a month grid; clicking any day writes it and closes (browsing months does not write).
struct DateField: View {
    let value: String?
    let onChange: (String?) -> Void
    @State private var open = false

    var body: some View {
        let date = value.flatMap(TaskDates.date)
        let shown = date.map { $0.formatted(.dateTime.day().month(.abbreviated).locale(AppLanguage.locale)) }
        HStack(spacing: 4) {
            Button { open = true } label: {
                PillLabel {
                    if let shown {
                        Text(verbatim: "📅 " + shown)
                    } else {
                        Text(L("Add date")).foregroundStyle(.secondary)
                    }
                }
            }
            .buttonStyle(.plain)
            .accessibilityLabel(shown ?? L("Add date"))
            .popover(isPresented: $open, arrowEdge: .bottom) {
                MonthGrid(selected: date) { picked in
                    onChange(TaskDates.string(picked))
                    open = false
                }
            }
            if value != nil {
                Button { onChange(nil) } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                    .buttonStyle(.plain)
                    .help(L("Remove date"))
                    .accessibilityLabel(L("Remove date"))
            }
        }
    }
}

/// A Monday-first month calendar. Today is only marked; the chosen day is filled.
private struct MonthGrid: View {
    let selected: Date?
    let onPick: (Date) -> Void
    @State private var month: Date

    private let calendar: Calendar = {
        var c = Calendar(identifier: .gregorian)
        c.firstWeekday = 2
        c.locale = AppLanguage.locale
        return c
    }()

    init(selected: Date?, onPick: @escaping (Date) -> Void) {
        self.selected = selected
        self.onPick = onPick
        var c = Calendar(identifier: .gregorian)
        c.firstWeekday = 2
        _month = State(initialValue: c.dateInterval(of: .month, for: selected ?? Date())?.start ?? Date())
    }

    private func shift(_ months: Int) {
        month = calendar.date(byAdding: .month, value: months, to: month) ?? month
    }

    /// The month's days, padded with nils so the first lines up under its weekday.
    private var cells: [Date?] {
        guard let days = calendar.range(of: .day, in: .month, for: month) else { return [] }
        let lead = (calendar.component(.weekday, from: month) - calendar.firstWeekday + 7) % 7
        return Array(repeating: nil, count: lead)
            + days.compactMap { calendar.date(byAdding: .day, value: $0 - 1, to: month) }
    }

    private var weekdays: [String] {
        let symbols = calendar.veryShortStandaloneWeekdaySymbols
        let start = calendar.firstWeekday - 1
        return Array(symbols[start...] + symbols[..<start])
    }

    var body: some View {
        VStack(spacing: 8) {
            HStack {
                Text(verbatim: month.formatted(.dateTime.month(.wide).year().locale(AppLanguage.locale)).capitalized)
                    .font(.headline)
                Spacer()
                Button { shift(-1) } label: { Image(systemName: "chevron.left") }
                    .accessibilityLabel(L("Previous month"))
                Button { shift(1) } label: { Image(systemName: "chevron.right") }
                    .accessibilityLabel(L("Next month"))
            }
            .buttonStyle(.plain)
            let columns = Array(repeating: GridItem(.fixed(30), spacing: 2), count: 7)
            LazyVGrid(columns: columns, spacing: 2) {
                ForEach(Array(weekdays.enumerated()), id: \.offset) { _, name in
                    Text(verbatim: name).font(.caption).foregroundStyle(.secondary)
                }
                ForEach(Array(cells.enumerated()), id: \.offset) { _, day in
                    if let day { dayButton(day) } else { Color.clear.frame(height: 28) }
                }
            }
        }
        .padding(12)
    }

    private func dayButton(_ day: Date) -> some View {
        let isSelected = selected.map { calendar.isDate($0, inSameDayAs: day) } ?? false
        let isToday = calendar.isDateInToday(day)
        return Button { onPick(day) } label: {
            Text(verbatim: String(calendar.component(.day, from: day)))
                .font(.callout.monospacedDigit())
                .foregroundStyle(isSelected ? Color.white : Color.primary)
                .frame(width: 30, height: 28)
                .background(isSelected ? Color.accentColor : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                .overlay {
                    if isToday && !isSelected {
                        RoundedRectangle(cornerRadius: 6).strokeBorder(Color.accentColor, lineWidth: 1)
                    }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(day.formatted(.dateTime.day().month(.wide).year().locale(AppLanguage.locale)))
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}

/// Sheet to move the task to another project (or General) and pick its phase there.
struct MoveToScopeSheet: View {
    let app: AppModel
    let detail: TaskDetailModel
    @Environment(\.dismiss) private var dismiss

    /// nil is General.
    @State private var destination: String?
    @State private var phaseId: String?
    @State private var phases: [PhaseRecord] = []

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(L("Move to another project")).font(.headline)
            Picker(L("Project"), selection: $destination) {
                if detail.task?.scope != nil { Text(L("General")).tag(String?.none) }
                ForEach(app.projects.filter { $0.id != detail.task?.scope }, id: \.id) { project in
                    Text(verbatim: project.name).tag(Optional(project.id))
                }
            }
            Picker(L("Phase"), selection: $phaseId) {
                ForEach(phases, id: \.id) { Text(verbatim: $0.name).tag(Optional($0.id)) }
            }
            HStack {
                Spacer()
                Button(L("Cancel"), role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                Button(L("Move")) {
                    detail.moveToScope(destination, phaseId: phaseId)
                    dismiss()
                }
                .keyboardShortcut(.defaultAction)
                .disabled(!canMove)
            }
        }
        .padding(20)
        .frame(width: 340)
        .onAppear {
            let current = detail.task?.scope
            destination = current == nil ? app.projects.first?.id : nil
            loadPhases()
        }
        .onChange(of: destination) { loadPhases() }
    }

    private var canMove: Bool {
        destination != detail.task?.scope && !phases.isEmpty
    }

    private func loadPhases() {
        let list = ((try? app.store.phases(scope: destination)) ?? [])
            .filter { !$0.hidden }.sorted { $0.sort < $1.sort }
        phases = list
        phaseId = list.first?.id
    }
}

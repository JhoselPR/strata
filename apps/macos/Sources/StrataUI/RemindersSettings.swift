import SwiftUI
import StrataKit

/// Global reminder hour and default reminder. `Default` is not offered: in the
/// core it means "use the global setting" and only applies per task.
struct RemindersSettings: View {
    let settings: SettingsModel

    private enum Mode: Hashable { case off, dueDay, daysBefore }

    private var mode: Mode {
        switch settings.defaultReminder {
        case .off: .off
        case .daysBefore(let days): days == 0 ? .dueDay : .daysBefore
        case .default: .dueDay
        }
    }

    private var days: Int {
        if case .daysBefore(let d) = settings.defaultReminder { return max(1, Int(d)) }
        return 1
    }

    var body: some View {
        Form {
            Picker(L("Reminder time"), selection: Binding(
                get: { Int(settings.hour) },
                set: { settings.setHour(UInt8($0)) }
            )) {
                ForEach(0..<24, id: \.self) { Text(String(format: "%02d:00", $0)).tag($0) }
            }
            .frame(maxWidth: 280)

            Picker(L("Default reminder"), selection: Binding(
                get: { mode },
                set: { newMode in
                    switch newMode {
                    case .off: settings.setDefaultReminder(.off)
                    case .dueDay: settings.setDefaultReminder(.daysBefore(days: 0))
                    case .daysBefore: settings.setDefaultReminder(.daysBefore(days: UInt8(days)))
                    }
                }
            )) {
                Text(L("No reminder")).tag(Mode.off)
                Text(L("On the due date")).tag(Mode.dueDay)
                Text(L("N days before")).tag(Mode.daysBefore)
            }
            .frame(maxWidth: 320)

            if mode == .daysBefore {
                Stepper(
                    value: Binding(
                        get: { days },
                        set: { settings.setDefaultReminder(.daysBefore(days: UInt8($0))) }
                    ),
                    in: 1...30
                ) {
                    Text(days == 1 ? L("1 day before") : L("\(days) days before"))
                }
            }

            Text(L("Each task can change it on its own."))
                .font(.callout)
                .foregroundStyle(.secondary)
        }
        .formStyle(.grouped)
    }
}

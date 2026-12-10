import Foundation
import Observation

/// Reminder settings shown in the Settings window. Reads the core after every
/// reload, so changes from the MCP server or an undo show up; writes go through
/// `AppModel`, so a failure becomes an alert.
@MainActor
@Observable
public final class SettingsModel {
    public private(set) var hour: UInt8 = 9
    /// Never `.default`: the core only accepts that per task.
    public private(set) var defaultReminder: ReminderRecord = .daysBefore(days: 0)

    @ObservationIgnored private let app: AppModel

    public init(app: AppModel) {
        self.app = app
        app.addReloadObserver { [weak self] in self?.refresh() }
        refresh()
    }

    public func refresh() {
        do {
            hour = try app.store.reminderHour()
            defaultReminder = try app.store.defaultReminder()
            app.clearLoadFailure(source: "settings")
        } catch {
            app.reportLoadFailure(error, source: "settings", title: "No se pudieron cargar los ajustes")
        }
    }

    public func setHour(_ value: UInt8) {
        app.perform { try $0.setReminderHour(hour: value) }
    }

    public func setDefaultReminder(_ value: ReminderRecord) {
        app.perform { try $0.setDefaultReminder(setting: value) }
    }
}

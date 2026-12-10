import Foundation
import Testing
@testable import StrataKit

@MainActor
@Test func reminder_settings_roundtrip_through_model() throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("strata-settings-\(UUID().uuidString)")
    let app = try AppModel(dataDir: dir)
    let settings = SettingsModel(app: app)
    settings.refresh()
    #expect(settings.hour == 9)
    #expect(settings.defaultReminder == .daysBefore(days: 0))

    settings.setHour(18)
    #expect(settings.hour == 18)
    settings.setDefaultReminder(.daysBefore(days: 3))
    #expect(settings.defaultReminder == .daysBefore(days: 3))
    settings.setDefaultReminder(.off)
    #expect(try app.store.defaultReminder() == .off)
    #expect(try app.store.reminderHour() == 18)

    // A change made behind the model's back shows after a reload (e.g. MCP or undo).
    try app.store.setReminderHour(hour: 7)
    app.reload()
    #expect(settings.hour == 7)

    // The core refuses `Default` as the global setting: it becomes an alert, not a change.
    settings.setDefaultReminder(.default)
    #expect(app.alert != nil)
    #expect(settings.defaultReminder == .off)

    // Out-of-range hour is refused by the core too.
    app.alert = nil
    settings.setHour(30)
    #expect(app.alert != nil)
    #expect(settings.hour == 7)
}

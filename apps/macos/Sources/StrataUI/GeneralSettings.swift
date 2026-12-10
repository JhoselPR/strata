import AppKit
import SwiftUI
import StrataKit

/// Settings › General: the app's language. A change applies on the next launch.
struct GeneralSettings: View {
    @State private var language = AppLanguage.current()
    @State private var askRestart = false

    var body: some View {
        Form {
            Picker(L("Language"), selection: Binding(get: { language }, set: { choose($0) })) {
                Text(L("System")).tag(AppLanguage.system)
                Text(verbatim: "English").tag(AppLanguage.english)
                Text(verbatim: "Español").tag(AppLanguage.spanish)
            }
        }
        .formStyle(.grouped)
        .alert(L("Restart Strata to change the language?"), isPresented: $askRestart) {
            Button(L("Restart now")) { Self.relaunch() }
            Button(L("Later"), role: .cancel) {}
        }
    }

    private func choose(_ new: AppLanguage) {
        guard new != language else { return }
        language = new
        new.apply()
        askRestart = true
    }

    /// Opens a fresh copy of the app, then quits this one.
    static func relaunch() {
        let config = NSWorkspace.OpenConfiguration()
        config.createsNewApplicationInstance = true
        NSWorkspace.shared.openApplication(at: Bundle.main.bundleURL, configuration: config) { _, _ in
            DispatchQueue.main.async { NSApp.terminate(nil) }
        }
    }
}

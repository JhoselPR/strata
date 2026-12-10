import SwiftUI
import StrataKit

/// Content of the Settings scene (⌘,).
public struct SettingsView: View {
    let settings: SettingsModel
    let dataDir: URL

    public init(settings: SettingsModel, dataDir: URL) {
        self.settings = settings
        self.dataDir = dataDir
    }

    public var body: some View {
        TabView {
            GeneralSettings()
                .tabItem { Label(L("General"), systemImage: "gearshape") }
            RemindersSettings(settings: settings)
                .tabItem { Label(L("Reminders"), systemImage: "bell") }
            McpSettings(dataDir: dataDir)
                .tabItem { Label("Claude (MCP)", systemImage: "sparkles") }
        }
        .frame(width: 520, height: 360)
        .onAppear { settings.refresh() }
    }
}

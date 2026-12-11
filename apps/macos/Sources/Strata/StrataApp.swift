import SwiftUI
import StrataKit
import StrataUI

@main
struct StrataApp: App {
    private let model: AppModel?
    private let spaces: SpacesModel?
    private let collections: CollectionsModel?
    private let theme: ThemeEditor?
    private let panel: TaskPanelModel?
    private let openError: String?
    private let settings: SettingsModel?
    private let dataDir: URL
    private let session: SessionSaver?
    @State private var sidebar: SidebarModel

    init() {
        let dir = DataDirectory.resolve(
            env: ProcessInfo.processInfo.environment,
            home: FileManager.default.homeDirectoryForCurrentUser
        )
        dataDir = dir
        let sidebarModel = SidebarModel()
        _sidebar = State(initialValue: sidebarModel)
        do {
            let app = try AppModel(dataDir: dir)
            model = app
            let spacesModel = SpacesModel(app: app)
            spaces = spacesModel
            collections = CollectionsModel(app: app)
            theme = ThemeEditor(app: app)
            let panelModel = TaskPanelModel(app: app)
            panel = panelModel
            settings = SettingsModel(app: app)
            openError = nil
            // Restored before the first frame so the window never flashes General.
            let saver = SessionSaver(app: app, spaces: spacesModel, sidebar: sidebarModel, panel: panelModel)
            saver.start()
            session = saver
        } catch {
            model = nil
            spaces = nil
            collections = nil
            theme = nil
            panel = nil
            settings = nil
            session = nil
            openError = ErrorText.message(error)
        }
    }

    var body: some Scene {
        WindowGroup {
            if let model, let spaces, let collections, let theme, let panel {
                RootView(model: model, sidebar: sidebar, spaces: spaces, collections: collections, theme: theme, panel: panel)
                    .onAppear {
                        // After the first frame is queued; the first reload ran in AppModel.init.
                        DispatchQueue.main.async { LaunchTiming.reportReadyOnce() }
                    }
            } else {
                OpenErrorView(message: openError ?? "")
            }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1200, height: 780)
        .commands {
            // One window: no File ▸ New Window (⌘N) to duplicate it.
            CommandGroup(replacing: .newItem) {}
            if let model, let spaces {
                UndoCommands(model: model)
                SidebarCommands(sidebar: sidebar)
                SpaceCommands(spaces: spaces)
                ViewCommands(model: model, spaces: spaces)
            }
        }

        Settings {
            if let settings {
                SettingsView(settings: settings, dataDir: dataDir)
            }
        }
    }
}

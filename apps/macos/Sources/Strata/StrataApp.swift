import SwiftUI
import StrataKit
import StrataUI

@main
struct StrataApp: App {
    private let model: AppModel?
    private let spaces: SpacesModel?
    private let collections: CollectionsModel?
    private let openError: String?
    @State private var sidebar = SidebarModel()

    init() {
        let dir = DataDirectory.resolve(
            env: ProcessInfo.processInfo.environment,
            home: FileManager.default.homeDirectoryForCurrentUser
        )
        do {
            let app = try AppModel(dataDir: dir)
            model = app
            spaces = SpacesModel(app: app)
            collections = CollectionsModel(app: app)
            openError = nil
        } catch {
            model = nil
            spaces = nil
            collections = nil
            openError = ErrorText.message(error)
        }
    }

    var body: some Scene {
        WindowGroup {
            if let model, let spaces, let collections {
                RootView(model: model, sidebar: sidebar, spaces: spaces, collections: collections)
            } else {
                OpenErrorView(message: openError ?? "")
            }
        }
        .windowStyle(.hiddenTitleBar)
        .commands {
            if let model, let spaces {
                UndoCommands(model: model)
                SidebarCommands(sidebar: sidebar)
                SpaceCommands(spaces: spaces)
                ViewCommands(model: model, spaces: spaces)
            }
        }
    }
}

import SwiftUI
import StrataKit
import StrataUI

@main
struct StrataApp: App {
    private let model: AppModel?
    private let openError: String?
    @State private var sidebar = SidebarModel()

    init() {
        let dir = DataDirectory.resolve(
            env: ProcessInfo.processInfo.environment,
            home: FileManager.default.homeDirectoryForCurrentUser
        )
        do {
            model = try AppModel(dataDir: dir)
            openError = nil
        } catch {
            model = nil
            openError = ErrorText.message(error)
        }
    }

    var body: some Scene {
        WindowGroup {
            if let model {
                RootView(model: model, sidebar: sidebar)
            } else {
                OpenErrorView(message: openError ?? "")
            }
        }
        .windowStyle(.hiddenTitleBar)
        .commands {
            if let model {
                UndoCommands(model: model)
                SidebarCommands(sidebar: sidebar)
            }
        }
    }
}

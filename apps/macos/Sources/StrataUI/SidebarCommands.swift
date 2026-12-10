import SwiftUI
import StrataKit

/// View-menu command to show or hide the sidebar.
public struct SidebarCommands: Commands {
    let sidebar: SidebarModel

    public init(sidebar: SidebarModel) {
        self.sidebar = sidebar
    }

    public var body: some Commands {
        CommandGroup(replacing: .sidebar) {
            Button(L("Show/Hide Sidebar")) { sidebar.toggle() }
                .keyboardShortcut("\\")
        }
    }
}

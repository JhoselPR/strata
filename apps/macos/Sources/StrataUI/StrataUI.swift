import SwiftUI
import AppKit
import StrataKit

/// Hosts the main window and keeps it in sync with changes made outside the app.
public struct RootView: View {
    @Bindable var model: AppModel
    @Bindable var sidebar: SidebarModel
    @Bindable var spaces: SpacesModel
    let collections: CollectionsModel
    let theme: ThemeEditor
    let panel: TaskPanelModel
    private let timer = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    public init(
        model: AppModel, sidebar: SidebarModel, spaces: SpacesModel,
        collections: CollectionsModel, theme: ThemeEditor, panel: TaskPanelModel
    ) {
        self.model = model
        self.sidebar = sidebar
        self.spaces = spaces
        self.collections = collections
        self.theme = theme
        self.panel = panel
    }

    public var body: some View {
        MainWindow(model: model, sidebar: sidebar, spaces: spaces, collections: collections, theme: theme, panel: panel)
            .background(WindowFrameSaver(name: "StrataMain"))
            .onReceive(timer) { _ in model.refreshIfChanged() }
            .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
                model.refreshIfChanged()
            }
            .alert(item: $model.alert) { alert in
                Alert(title: Text(alert.title), message: Text(alert.message))
            }
    }
}

/// Shown when the data folder cannot be opened.
public struct OpenErrorView: View {
    let message: String

    public init(message: String) {
        self.message = message
    }

    public var body: some View {
        VStack(spacing: 8) {
            Text(L("Couldn't open Strata's data")).font(.title2)
            Text(message).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .padding(24)
        .frame(minWidth: 360, minHeight: 200)
    }
}

/// Gives the hosting window an autosave name so macOS remembers its size and position.
struct WindowFrameSaver: NSViewRepresentable {
    let name: String

    func makeNSView(context: Context) -> NSView { FrameView(name: name) }

    /// Names the window as soon as it is attached, before it is first shown, so the saved
    /// frame is applied without a visible jump.
    private final class FrameView: NSView {
        let name: String
        init(name: String) {
            self.name = name
            super.init(frame: .zero)
        }
        required init?(coder: NSCoder) { nil }

        override func viewDidMoveToWindow() {
            guard let window, window.frameAutosaveName != name else { return }
            window.setFrameUsingName(name)
            window.setFrameAutosaveName(name)
        }
    }

    func updateNSView(_ nsView: NSView, context: Context) {}
}

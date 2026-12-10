import SwiftUI
import AppKit
import StrataKit

/// Minimal root view for the base app; replaced by the real window in later tasks.
public struct RootView: View {
    @Bindable var model: AppModel
    private let timer = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    public init(model: AppModel) {
        self.model = model
    }

    public var body: some View {
        VStack(spacing: 8) {
            Text("Strata").font(.largeTitle)
            Text("\(model.collections.count) colecciones").foregroundStyle(.secondary)
        }
        .frame(minWidth: 320, minHeight: 200)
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
            Text("No se pudieron abrir los datos de Strata").font(.title2)
            Text(message).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .padding(24)
        .frame(minWidth: 360, minHeight: 200)
    }
}

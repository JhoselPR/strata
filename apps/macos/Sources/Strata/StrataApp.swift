import SwiftUI
import StrataUI

@main
struct StrataApp: App {
    private let dataDir: URL = {
        if let path = ProcessInfo.processInfo.environment["STRATA_DATA_DIR"], !path.isEmpty {
            return URL(fileURLWithPath: path)
        }
        return FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Strata")
    }()

    var body: some Scene {
        WindowGroup {
            RootView(dataDir: dataDir)
        }
    }
}

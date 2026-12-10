import SwiftUI
import StrataKit

/// Minimal root view for the base app; replaced by the real UI in later tasks.
public struct RootView: View {
    private let collectionCount: Int

    public init(dataDir: URL) {
        let store = try? StrataStore.open(dataDir: dataDir.path)
        collectionCount = (try? store?.listCollections().count) ?? 0
    }

    public var body: some View {
        VStack(spacing: 8) {
            Text("Strata").font(.largeTitle)
            Text("\(collectionCount) colecciones").foregroundStyle(.secondary)
        }
        .frame(minWidth: 320, minHeight: 200)
    }
}

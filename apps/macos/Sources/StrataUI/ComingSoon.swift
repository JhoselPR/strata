import SwiftUI
import StrataKit

/// Placeholder for views that arrive in later plans.
struct ComingSoonView: View {
    let view: SpaceView

    var body: some View {
        VStack(spacing: 8) {
            Image(systemName: view.symbol)
                .font(.system(size: 28))
                .foregroundStyle(.tertiary)
            Text(view.title).font(.title3)
            Text(L("Coming soon")).foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

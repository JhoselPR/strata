import SwiftUI
import StrataKit

/// What General shows while there are no collections or projects yet.
struct FirstRunView: View {
    @Binding var sheet: GeneralSheet?

    var body: some View {
        VStack(spacing: 14) {
            Text(L("Start by creating a collection or a project"))
                .font(.title3)
            HStack(spacing: 10) {
                Button(L("New collection")) { sheet = .newCollection }
                Button(L("New project")) { sheet = .newProject(collectionId: nil) }
                    .buttonStyle(.borderedProminent)
            }
            .controlSize(.large)
        }
        .padding(24)
    }
}

import SwiftUI

/// What General shows while there are no collections or projects yet.
struct FirstRunView: View {
    @Binding var sheet: GeneralSheet?

    var body: some View {
        VStack(spacing: 14) {
            Text("Empieza creando una colección o un proyecto")
                .font(.title3)
            HStack(spacing: 10) {
                Button("Nueva colección") { sheet = .newCollection }
                Button("Nuevo proyecto") { sheet = .newProject(collectionId: nil) }
                    .buttonStyle(.borderedProminent)
            }
            .controlSize(.large)
        }
        .padding(24)
    }
}

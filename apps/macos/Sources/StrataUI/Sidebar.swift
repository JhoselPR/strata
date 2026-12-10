import SwiftUI

/// Full sidebar: header, views, the space's own content and the space selector slot.
struct Sidebar: View {
    static let width: CGFloat = 260
    /// Room for the traffic lights, which sit over the top of the sidebar.
    static let topInset: CGFloat = 28

    private let views = ["Hoy", "Próximas", "Bandeja"]

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("General")
                .font(.headline)
                .padding(.horizontal, 14)
                .padding(.top, Self.topInset)
                .padding(.bottom, 10)

            VStack(alignment: .leading, spacing: 2) {
                ForEach(views, id: \.self) { name in
                    Text(name)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 5)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(.horizontal, 6)

            // The space's own content (collection tree in General) goes here.
            Spacer(minLength: 0)

            // Placeholder for the SpaceSelector.
            Color.clear.frame(height: 44)
        }
        .frame(width: Self.width)
        .frame(maxHeight: .infinity)
    }
}

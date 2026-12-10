import SwiftUI
import StrataKit

/// Full sidebar: header, views, the space's own content and the space selector slot.
struct Sidebar: View {
    @Bindable var spaces: SpacesModel

    static let width: CGFloat = 260
    /// Room for the traffic lights, which sit over the top of the sidebar.
    static let topInset: CGFloat = 28

    private let views = ["Hoy", "Próximas", "Bandeja"]

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                Text(spaces.name(of: spaces.current))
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
            }
            // Swipes are caught above the selector only, so its own row can scroll.
            .background(SwipeCatcher { spaces.handle($0) })

            SpaceSelector(spaces: spaces)
        }
        .frame(width: Self.width)
        .frame(maxHeight: .infinity)
    }
}

import SwiftUI
import StrataKit

/// A project's work area: header, tabs and the current view.
struct ProjectSpace: View {
    @Bindable var model: AppModel
    let project: ProjectRecord
    /// The theme background is an image: board columns turn translucent.
    var translucent = false

    var body: some View {
        let space = Space.project(id: project.id)
        let current = model.currentView(for: space)
        VStack(spacing: 0) {
            // A new identity per project, so the previous header (and its links) never shows.
            ProjectHeader(model: model, project: project)
                .id(project.id)
            HStack(spacing: 4) {
                ForEach(Array(SpaceView.shortcutViews(for: space).enumerated()), id: \.element) { index, view in
                    Button { withAnimation(Motion.viewSwitch) { model.setView(view, for: space) } } label: {
                        Text(view.title)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 4)
                            .background(view == current ? Color.primary.opacity(0.10) : .clear, in: Capsule())
                            .hoverHighlight(cornerRadius: 12, isActive: view == current)
                            .contentShape(Capsule())
                    }
                    .buttonStyle(.plain)
                    .help("\(view.title) (⌘\(index + 1))")
                    .accessibilityAddTraits(view == current ? .isSelected : [])
                }
                Spacer()
            }
            .padding(.horizontal, 12)
            .padding(.bottom, 6)
            Divider()
            Group {
                if current == .board {
                    BoardHost(app: model, scope: project.id, translucent: translucent)
                } else {
                    ComingSoonView(view: current)
                }
            }
            .id(current)
            .transition(.opacity)
        }
        .animation(Motion.viewSwitch, value: current)
    }
}

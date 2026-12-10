import SwiftUI
import AppKit
import StrataKit

/// Always-visible strip above a project's views: where you are, what it is and how it goes.
struct ProjectHeader: View {
    let model: AppModel
    let project: ProjectRecord

    @State private var header: ProjectHeaderModel?

    /// Reload when the project changes or after any reload of the data (MCP edits included).
    private var reloadKey: String { "\(project.id)#\(model.reloadCount)" }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                Image(systemName: SpaceSymbol.name(project.symbol))
                    .foregroundStyle(.secondary)
                Text(header?.breadcrumb ?? project.name)
                    .font(.headline)
            }
            if let header {
                if !header.shortDescription.isEmpty {
                    Text(header.shortDescription).foregroundStyle(.secondary)
                }
                if !header.links.isEmpty {
                    HStack(spacing: 6) {
                        ForEach(header.links, id: \.self) { link in
                            Button { NSWorkspace.shared.open(link.url) } label: {
                                Label(link.title, systemImage: "link")
                                    .font(.caption)
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 3)
                                    .background(Color.primary.opacity(0.07), in: Capsule())
                            }
                            .buttonStyle(.plain)
                            .help(link.url.absoluteString)
                        }
                    }
                }
                HStack(spacing: 12) {
                    Text(header.summaryLine)
                    if let next = header.nextTask {
                        Text(L("Next: \(next)")).lineLimit(1)
                    }
                    Spacer(minLength: 0)
                    ProgressView(value: header.progress)
                        .frame(width: 90)
                        .accessibilityLabel(L("Progress"))
                }
                .font(.caption)
                .foregroundStyle(.secondary)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .task(id: reloadKey) {
            header = ProjectHeaderModel.load(app: model, project: project, today: ProjectHeaderModel.today())
        }
    }
}

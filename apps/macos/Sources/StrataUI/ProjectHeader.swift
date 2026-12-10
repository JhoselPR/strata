import SwiftUI
import AppKit
import StrataKit

/// Always-visible strip above a project's views: where you are, what it is and how it goes.
struct ProjectHeader: View {
    let model: AppModel
    let project: ProjectRecord

    @Environment(\.titleBarLeading) private var titleBarLeading
    @State private var header: ProjectHeaderModel?

    /// Reload when the project changes or after any reload of the data (MCP edits included).
    private var reloadKey: String { "\(project.id)#\(model.reloadCount)" }

    @State private var detailsOpen = false

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: SpaceSymbol.name(project.symbol))
                .foregroundStyle(.secondary)
            Button { detailsOpen.toggle() } label: {
                Text(header?.breadcrumb ?? project.name)
                    .font(.headline)
                    .lineLimit(1)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(L("Project details"))
            .popover(isPresented: $detailsOpen, arrowEdge: .bottom) {
                if let header { ProjectDetails(header: header) }
            }
            if let header {
                Text(header.compactSummary)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                Spacer(minLength: 8)
                ProgressView(value: header.progress)
                    .frame(width: 90)
                    .accessibilityLabel(L("Progress"))
            } else {
                Spacer(minLength: 0)
            }
        }
        .padding(.horizontal, 16)
        .padding(.leading, titleBarLeading)
        .padding(.top, 10)
        .padding(.bottom, 6)
        .frame(maxWidth: .infinity, alignment: .leading)
        .task(id: reloadKey) {
            header = ProjectHeaderModel.load(app: model, project: project, today: ProjectHeaderModel.today())
        }
    }
}

/// What the one-line header leaves out: description, links and the next task.
private struct ProjectDetails: View {
    let header: ProjectHeaderModel

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(header.breadcrumb).font(.headline)
            if !header.shortDescription.isEmpty {
                Text(header.shortDescription).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !header.links.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(header.links, id: \.self) { link in
                        Button { NSWorkspace.shared.open(link.url) } label: {
                            Label(link.title, systemImage: "link")
                        }
                        .buttonStyle(.link)
                        .help(link.url.absoluteString)
                    }
                }
            }
            if let next = header.nextTask {
                Text(L("Next: \(next)")).font(.callout).lineLimit(2)
            }
            Text(header.summaryLine).font(.caption).foregroundStyle(.secondary)
        }
        .padding(16)
        .frame(width: 300, alignment: .leading)
    }
}

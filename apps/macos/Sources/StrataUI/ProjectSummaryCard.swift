import SwiftUI
import AppKit
import StrataKit

/// A project seen from Home (a single click in the tree): what it is, how it goes and what
/// comes next, with a way into its space. The task list arrives with plan 4.
struct ProjectSummaryCard: View {
    let model: AppModel
    let project: ProjectRecord
    var onOpen: () -> Void

    @State private var header: ProjectHeaderModel?
    private var reloadKey: String { "\(project.id)#\(model.reloadCount)" }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                HStack(spacing: 10) {
                    Image(systemName: SpaceSymbol.name(project.symbol))
                        .font(.title2)
                        .foregroundStyle(.secondary)
                    Text(header?.breadcrumb ?? project.name)
                        .font(.title2.weight(.semibold))
                        .lineLimit(1)
                }
                if let header {
                    if !header.shortDescription.isEmpty {
                        Text(header.shortDescription)
                            .foregroundStyle(.secondary)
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
                    VStack(alignment: .leading, spacing: 6) {
                        ProgressView(value: header.progress)
                            .frame(maxWidth: 260)
                        Text(header.progressLine)
                            .font(.callout)
                            .foregroundStyle(.secondary)
                        Text(header.summaryLine)
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    }
                    if let next = header.nextTask {
                        Text(L("Next: \(next)"))
                            .lineLimit(2)
                    }
                }
                Button(L("Open space"), action: onOpen)
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.defaultAction)
                    .padding(.top, 4)
            }
            .padding(24)
            .frame(maxWidth: 560, alignment: .leading)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .task(id: reloadKey) {
            header = ProjectHeaderModel.load(app: model, project: project, today: ProjectHeaderModel.today())
        }
    }
}

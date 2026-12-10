import SwiftUI
import UniformTypeIdentifiers
import StrataKit

extension UTType {
    /// A collection or project dragged inside the tree (declared in Info.plist).
    static let strataTreeItem = UTType(exportedAs: "dev.strata.tree-item")
}

/// What is dragged around the collection tree.
struct TreeItem: Codable, Transferable {
    enum Kind: String, Codable { case collection, project }

    let kind: Kind
    let id: String

    static var transferRepresentation: some TransferRepresentation {
        CodableRepresentation(contentType: .strataTreeItem)
    }
}

/// General's sidebar content: collections (collapsible) with their projects.
struct CollectionTree: View {
    let model: CollectionsModel
    let spaces: SpacesModel
    @Binding var sheet: GeneralSheet?

    @State private var collapsed: Set<String> = []
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(L("Collections"))
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Spacer()
                Menu {
                    Button(L("New collection…")) { sheet = .newCollection }
                    Button(L("New project…")) { sheet = .newProject(collectionId: nil) }
                } label: {
                    Image(systemName: "plus")
                }
                .menuStyle(.borderlessButton)
                .menuIndicator(.hidden)
                .fixedSize()
                .help(L("New collection or project"))
            }
            .padding(.horizontal, 14)
            .padding(.top, 14)

            ScrollView {
                LazyVStack(alignment: .leading, spacing: 1) {
                    ForEach(Array(model.tree.enumerated()), id: \.element.0.id) { index, entry in
                        let (collection, projects) = entry
                        CollectionRow(
                            collection: collection,
                            isExpanded: !collapsed.contains(collection.id),
                            onToggle: { toggle(collection.id) },
                            onDrop: { drop($0, on: collection.id, at: index) }
                        )
                        .contextMenu { collectionMenu(collection) }

                        if !collapsed.contains(collection.id) {
                            ForEach(projects, id: \.id) { project in
                                ProjectRow(
                                    project: project,
                                    isCurrent: spaces.homeProject == project.id
                                        || (spaces.homeProject == nil && spaces.current == .project(id: project.id)),
                                    onSelect: { spaces.showInHome(project.id) },
                                    onOpen: { spaces.select(.project(id: project.id)) },
                                    onDrop: { drop($0, on: collection.id, at: index) }
                                )
                                .contextMenu { projectMenu(project) }
                                .transition(Motion.slide(from: .top, reduce: reduce))
                            }
                        }
                    }
                }
                .padding(.horizontal, 6)
                .padding(.bottom, 8)
            }
        }
    }

    private func toggle(_ id: String) {
        withAnimation(Motion.move(Motion.disclosure, reduce: reduce)) {
            if collapsed.contains(id) { collapsed.remove(id) } else { collapsed.insert(id) }
        }
    }

    /// A project dropped on a collection moves into it; a collection takes that one's place.
    private func drop(_ items: [TreeItem], on collectionId: String, at index: Int) -> Bool {
        var handled = false
        for item in items {
            switch item.kind {
            case .project:
                let current = model.tree.flatMap(\.1).first { $0.id == item.id }?.collectionId
                if current != collectionId {
                    model.moveProject(id: item.id, toCollection: collectionId)
                    handled = true
                }
            case .collection:
                if item.id != collectionId {
                    model.moveCollection(id: item.id, toIndex: index)
                    handled = true
                }
            }
        }
        return handled
    }

    @ViewBuilder
    private func collectionMenu(_ collection: CollectionRecord) -> some View {
        Button(L("Rename…")) { sheet = .renameCollection(collection) }
        Button(L("Color…")) { sheet = .collectionAppearance(collection) }
        Divider()
        Button(L("New project…")) { sheet = .newProject(collectionId: collection.id) }
        Button(L("New collection…")) { sheet = .newCollection }
        Divider()
        Button(L("Delete…")) {
            if model.deleteCollection(id: collection.id, moveProjectsTo: nil) == .needsDestination {
                sheet = .deleteCollection(collection)
            }
        }
    }

    @ViewBuilder
    private func projectMenu(_ project: ProjectRecord) -> some View {
        Button(L("Open")) { spaces.select(.project(id: project.id)) }
        Button(L("Rename…")) { sheet = .renameProject(project) }
        Button(project.pinned ? L("Unpin") : L("Pin")) {
            model.setPinned(id: project.id, pinned: !project.pinned)
        }
        Menu(L("Move to collection")) {
            ForEach(model.collections.filter { $0.id != project.collectionId }, id: \.id) { collection in
                Button(collection.name) { model.moveProject(id: project.id, toCollection: collection.id) }
            }
        }
        .disabled(model.collections.count < 2)
        Divider()
        Button(L("Archive")) { model.archiveProject(id: project.id) }
    }
}

/// Collection header: disclosure, symbol in its colour and name. Accepts drops.
private struct CollectionRow: View {
    let collection: CollectionRecord
    let isExpanded: Bool
    let onToggle: () -> Void
    let onDrop: ([TreeItem]) -> Bool

    @State private var isTargeted = false

    var body: some View {
        HStack(spacing: 6) {
            Button(action: onToggle) {
                Image(systemName: "chevron.right")
                    .font(.system(size: 9, weight: .semibold))
                    .rotationEffect(.degrees(isExpanded ? 90 : 0))
                    .frame(width: 12, height: 12)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
            .accessibilityLabel(isExpanded ? L("Collapse") : L("Expand"))

            // One shared icon for every collection, in its colour, so they never read as projects.
            Image(systemName: "folder.fill")
                .foregroundStyle(Color(hex: collection.color) ?? .secondary)
                .frame(width: 18)
            Text(collection.name)
                .fontWeight(.medium)
                .lineLimit(1)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 6)
        .padding(.vertical, 5)
        .background(isTargeted ? Color.accentColor.opacity(0.18) : .clear, in: RoundedRectangle(cornerRadius: 6))
        .hoverHighlight(cornerRadius: 6)
        .contentShape(Rectangle())
        .onTapGesture(count: 2, perform: onToggle)
        .draggable(TreeItem(kind: .collection, id: collection.id)) {
            Label(collection.name, systemImage: "folder.fill")
        }
        .dropDestination(for: TreeItem.self) { items, _ in onDrop(items) } isTargeted: { isTargeted = $0 }
    }
}

/// Project inside a collection. A click opens its space. A drop on it goes to its collection.
private struct ProjectRow: View {
    let project: ProjectRecord
    let isCurrent: Bool
    /// A single click: the project's summary in Home.
    let onSelect: () -> Void
    /// A double click: into the project's space.
    let onOpen: () -> Void
    let onDrop: ([TreeItem]) -> Bool

    @State private var isTargeted = false

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: SpaceSymbol.name(project.symbol))
                .foregroundStyle(.secondary)
                .frame(width: 18)
            Text(project.name).lineLimit(1)
            Spacer(minLength: 4)
            if project.pinned {
                Image(systemName: "pin.fill")
                    .font(.caption2)
                    .foregroundStyle(.tertiary)
                    .accessibilityLabel(L("a11y.pinned"))
            }
            Text(project.key)
                .font(.caption.monospaced())
                .foregroundStyle(.tertiary)
        }
        .padding(.leading, 24)
        .padding(.trailing, 6)
        .padding(.vertical, 4)
        .background(
            (isTargeted ? Color.accentColor.opacity(0.18) : isCurrent ? Color.primary.opacity(0.08) : .clear),
            in: RoundedRectangle(cornerRadius: 6)
        )
        .hoverHighlight(cornerRadius: 6, isActive: isCurrent || isTargeted)
        .contentShape(Rectangle())
        // The single click answers at once; a double click then opens the space.
        .onTapGesture(count: 2, perform: onOpen)
        .simultaneousGesture(TapGesture().onEnded(onSelect))
        .draggable(TreeItem(kind: .project, id: project.id)) {
            Label(project.name, systemImage: SpaceSymbol.name(project.symbol))
        }
        .dropDestination(for: TreeItem.self) { items, _ in onDrop(items) } isTargeted: { isTargeted = $0 }
        .accessibilityAction(named: L("Open"), onOpen)
    }
}

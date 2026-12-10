import SwiftUI
import StrataKit

/// Searchable grid of the curated SF Symbols.
struct SymbolPicker: View {
    @Binding var selection: String
    var tint: Color = .accentColor

    @State private var query = ""

    private let columns = Array(repeating: GridItem(.fixed(30), spacing: 4), count: 10)

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            TextField(L("Search symbols"), text: $query)
                .textFieldStyle(.roundedBorder)
            ScrollView {
                LazyVGrid(columns: columns, spacing: 4) {
                    ForEach(Symbols.search(query), id: \.self) { name in
                        let isSelected = name == selection
                        Button { selection = name } label: {
                            Image(systemName: name)
                                .frame(width: 30, height: 30)
                                .foregroundStyle(isSelected ? tint : .primary)
                                .background(isSelected ? tint.opacity(0.18) : .clear, in: RoundedRectangle(cornerRadius: 6))
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .help(name)
                        .accessibilityLabel(name)
                        .accessibilityAddTraits(isSelected ? .isSelected : [])
                    }
                }
                .padding(2)
            }
            .frame(height: 140)
            .overlay {
                if Symbols.search(query).isEmpty {
                    Text(L("No matching symbols")).foregroundStyle(.secondary)
                }
            }
        }
    }
}

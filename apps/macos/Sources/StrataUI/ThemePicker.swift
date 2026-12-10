import SwiftUI
import AppKit
import UniformTypeIdentifiers
import StrataKit

/// Popover to customise the current space: mode, colours, grain, intensity, background.
struct ThemePicker: View {
    @Bindable var editor: ThemeEditor

    enum BackgroundKind: Hashable { case none, color, image }

    private var kind: BackgroundKind {
        switch editor.draft.background {
        case .none: .none
        case .color: .color
        case .image: .image
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Picker(L("Mode"), selection: Binding(get: { editor.draft.mode }, set: { editor.setMode($0) })) {
                Text(L("Auto")).tag(ThemeModeRecord.auto)
                Text(L("Light")).tag(ThemeModeRecord.light)
                Text(L("Dark")).tag(ThemeModeRecord.dark)
            }
            .pickerStyle(.segmented)
            .labelsHidden()

            section(L("Colors (1 to 3)")) {
                HStack(spacing: 6) {
                    ForEach(Array(editor.draft.colors.enumerated()), id: \.offset) { index, hex in
                        Button { editor.removeColor(at: index) } label: {
                            Circle().fill(Color(hex: hex) ?? .gray)
                                .frame(width: 22, height: 22)
                                .overlay(Circle().strokeBorder(Color.primary.opacity(0.25)))
                        }
                        .buttonStyle(.plain)
                        .help(editor.draft.colors.count > 1 ? L("Remove \(hex)") : L("At least one color must remain"))
                        .accessibilityLabel(L("Remove color \(hex)"))
                    }
                    Spacer()
                }
                swatchGrid { editor.addColor($0) }
            }

            section(L("Grain")) {
                Slider(
                    value: Binding(get: { Double(editor.draft.grain) }, set: { editor.setGrain(Float($0), committing: false) }),
                    in: 0...1,
                    onEditingChanged: { if !$0 { editor.commitGesture() } }
                )
            }

            section(L("Intensity")) {
                Slider(
                    value: Binding(get: { Double(editor.draft.intensity) }, set: { editor.setIntensity(Float($0), committing: false) }),
                    in: 0...1,
                    onEditingChanged: { if !$0 { editor.commitGesture() } }
                )
            }

            section(L("Work area background")) {
                Picker(L("Background"), selection: Binding(get: { kind }, set: { select($0) })) {
                    Text(L("None")).tag(BackgroundKind.none)
                    Text(L("Color")).tag(BackgroundKind.color)
                    Text(L("Image…")).tag(BackgroundKind.image)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                if kind == .image {
                    Button(L("Change image…")) { chooseImage() }
                }
                if kind == .color {
                    swatchGrid { editor.setBackgroundColor($0) }
                }
            }
        }
        .padding(16)
        .frame(width: 280)
        .onDisappear { editor.commitGesture() }
    }

    private func select(_ new: BackgroundKind) {
        switch new {
        case .none: editor.setBackgroundNone()
        case .color:
            if kind != .color { editor.setBackgroundColor(editor.draft.colors.first ?? ThemeEditor.palette[0]) }
        case .image: chooseImage()
        }
    }

    private func chooseImage() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.allowedContentTypes = ThemeEditor.imageExtensions.sorted().compactMap { UTType(filenameExtension: $0) }
        panel.message = L("Choose a background image")
        if panel.runModal() == .OK, let url = panel.url {
            editor.setBackgroundImage(url: url)
        }
    }

    private func section<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).font(.caption).foregroundStyle(.secondary)
            content()
        }
    }

    private func swatchGrid(pick: @escaping (String) -> Void) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.fixed(30), spacing: 6), count: 6), spacing: 6) {
            ForEach(ThemeEditor.palette, id: \.self) { hex in
                Button { pick(hex) } label: {
                    Circle().fill(Color(hex: hex) ?? .gray)
                        .frame(width: 24, height: 24)
                        .overlay(Circle().strokeBorder(Color.primary.opacity(0.2)))
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(hex)
            }
        }
    }
}

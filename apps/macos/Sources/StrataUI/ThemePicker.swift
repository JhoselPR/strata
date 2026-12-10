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
            Picker("Modo", selection: Binding(get: { editor.draft.mode }, set: { editor.setMode($0) })) {
                Text("Auto").tag(ThemeModeRecord.auto)
                Text("Claro").tag(ThemeModeRecord.light)
                Text("Oscuro").tag(ThemeModeRecord.dark)
            }
            .pickerStyle(.segmented)
            .labelsHidden()

            section("Colores (1 a 3)") {
                HStack(spacing: 6) {
                    ForEach(Array(editor.draft.colors.enumerated()), id: \.offset) { index, hex in
                        Button { editor.removeColor(at: index) } label: {
                            Circle().fill(Color(hex: hex) ?? .gray)
                                .frame(width: 22, height: 22)
                                .overlay(Circle().strokeBorder(Color.primary.opacity(0.25)))
                        }
                        .buttonStyle(.plain)
                        .help(editor.draft.colors.count > 1 ? "Quitar \(hex)" : "Debe quedar al menos un color")
                        .accessibilityLabel("Quitar color \(hex)")
                    }
                    Spacer()
                }
                swatchGrid { editor.addColor($0) }
            }

            section("Grano") {
                Slider(
                    value: Binding(get: { Double(editor.draft.grain) }, set: { editor.setGrain(Float($0), committing: false) }),
                    in: 0...1,
                    onEditingChanged: { if !$0 { editor.commitGesture() } }
                )
            }

            section("Intensidad") {
                Slider(
                    value: Binding(get: { Double(editor.draft.intensity) }, set: { editor.setIntensity(Float($0), committing: false) }),
                    in: 0...1,
                    onEditingChanged: { if !$0 { editor.commitGesture() } }
                )
            }

            section("Fondo del área de trabajo") {
                Picker("Fondo", selection: Binding(get: { kind }, set: { select($0) })) {
                    Text("Ninguno").tag(BackgroundKind.none)
                    Text("Color").tag(BackgroundKind.color)
                    Text("Imagen…").tag(BackgroundKind.image)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                if kind == .image {
                    Button("Cambiar imagen…") { chooseImage() }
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
        panel.message = "Elige una imagen de fondo"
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

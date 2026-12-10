import SwiftUI
import AppKit
import UniformTypeIdentifiers
import StrataKit

/// Popover to customise the current space: mode, colours, grain, intensity, background.
struct ThemePicker: View {
    @Bindable var editor: ThemeEditor
    @Environment(\.colorScheme) private var scheme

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
                    ForEach(Array(editor.colors.enumerated()), id: \.offset) { _, color in
                        Circle().fill(Color(color.rgb(dark: scheme == .dark)))
                            .frame(width: 22, height: 22)
                            .overlay(Circle().strokeBorder(Color.primary.opacity(0.25)))
                    }
                    Spacer()
                    Button { editor.removeLast() } label: { Image(systemName: "minus") }
                        .disabled(editor.colors.count <= 1)
                    Button { editor.addHarmonized() } label: { Image(systemName: "plus") }
                        .disabled(editor.colors.count >= ThemeEditor.maxColors)
                }
                hueRow { editor.rotate(toHue: $0) }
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
                    hueRow { editor.setBackgroundField(hue: $0, vividness: 0.4, committing: true) }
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
            if kind != .color {
                let p = editor.colors[0].fieldPosition
                editor.setBackgroundField(hue: p.hue, vividness: p.vividness, committing: true)
            }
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

    private func hueRow(pick: @escaping (Double) -> Void) -> some View {
        HStack(spacing: 6) {
            ForEach(ThemeEditor.quickHues, id: \.self) { hue in
                Button { pick(hue) } label: {
                    Circle().fill(Color(ThemeColor.field(hue: hue, vividness: 0.3).rgb(dark: scheme == .dark)))
                        .frame(width: 22, height: 22)
                        .overlay(Circle().strokeBorder(Color.primary.opacity(0.2)))
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
            }
        }
    }
}

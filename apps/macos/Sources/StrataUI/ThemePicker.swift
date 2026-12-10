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

    private var dark: Bool { scheme == .dark }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Picker(L("Mode"), selection: Binding(get: { editor.draft.mode }, set: { editor.setMode($0) })) {
                Text(L("Auto")).tag(ThemeModeRecord.auto)
                Text(L("Light")).tag(ThemeModeRecord.light)
                Text(L("Dark")).tag(ThemeModeRecord.dark)
            }
            .pickerStyle(.segmented)
            .labelsHidden()

            ColorField(points: editor.colors, dark: dark, onDrag: { index, position, delta in
                if index == 0 {
                    editor.moveSet(dHue: delta.hue, dVividness: delta.vividness, committing: false)
                } else {
                    editor.movePoint(index, to: position, committing: false)
                }
            }, onEnd: { editor.commitGesture() })

            HStack(spacing: 6) {
                ForEach(ThemeEditor.quickHues, id: \.self) { hue in
                    Button { editor.rotate(toHue: hue) } label: {
                        Circle().fill(Color(ThemeColor.field(hue: hue, vividness: 0.25).rgb(dark: dark)))
                            .frame(width: 20, height: 20)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(L("Quick color"))
                }
                Spacer(minLength: 4)
                Button { editor.removeLast() } label: { Image(systemName: "minus") }
                    .disabled(editor.colors.count <= 1)
                    .help(L("Remove the last color"))
                Button { editor.addHarmonized() } label: { Image(systemName: "plus") }
                    .disabled(editor.colors.count >= ThemeEditor.maxColors)
                    .help(L("Add a matching color"))
            }
            .buttonStyle(.borderless)

            section(L("Intensity")) {
                Slider(
                    value: Binding(get: { Double(editor.draft.intensity) }, set: { editor.setIntensity(Float($0), committing: false) }),
                    in: 0...1,
                    onEditingChanged: { if !$0 { editor.commitGesture() } }
                )
            }

            section(L("Grain")) {
                Slider(
                    value: Binding(get: { Double(editor.draft.grain) }, set: { editor.setGrain(Float($0), committing: false) }),
                    in: 0...1,
                    onEditingChanged: { if !$0 { editor.commitGesture() } }
                )
            }

            section(L("Exact color")) {
                ForEach(Array(editor.colors.enumerated()), id: \.offset) { index, color in
                    HexField(color: color, dark: dark,
                             apply: { editor.setExact(index, hex: $0, committing: $1) },
                             commit: { editor.commitGesture() })
                }
                if let warning {
                    Text(warning).font(.caption).foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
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
                if case .color(let stored) = editor.draft.background, let bg = ThemeColor(stored: stored) {
                    ColorField(points: [bg], dark: dark, onDrag: { _, position, _ in
                        editor.setBackgroundField(hue: position.hue, vividness: position.vividness, committing: false)
                    }, onEnd: { editor.commitGesture() })
                }
            }
        }
        .padding(16)
        .frame(width: 320)
        .onDisappear { editor.commitGesture() }
    }

    /// The note under the codes when an exact colour is outside the mode's range (§5.6.7).
    private var warning: String? {
        guard editor.colors.contains(where: { Legibility.isOutOfRange($0, dark: dark) }) else { return nil }
        return dark
            ? L("This color is lighter than usual in this mode; the text adjusts to stay readable.")
            : L("This color is darker than usual in this mode; the text adjusts to stay readable.")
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
}

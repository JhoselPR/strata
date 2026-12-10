import AppKit
import SwiftUI
import StrataKit

/// The exact code of one theme colour (spec §5.6.6): typed and confirmed with Return, or
/// picked in the macOS colour panel. An invalid code marks the field red and changes nothing.
struct HexField: View {
    let color: ThemeColor
    let dark: Bool
    /// Applies a code; false when it is not valid. `committing: false` comes from the panel.
    var apply: (_ hex: String, _ committing: Bool) -> Bool
    var commit: () -> Void

    @State private var text = ""
    @State private var invalid = false
    /// True while the text holds an edit the user has not confirmed yet.
    @State private var editing = false
    @State private var panel = ColorPanelLink()

    private var shownHex: String { color.rgb(dark: dark).hex }

    var body: some View {
        HStack(spacing: 6) {
            Circle().fill(Color(color.rgb(dark: dark))).frame(width: 14, height: 14)
            TextField("#RRGGBB", text: $text)
                .font(.body.monospaced())
                .textFieldStyle(.plain)
                .onSubmit {
                    invalid = !apply(text, true)
                    editing = invalid
                    if !invalid { text = shownHex }
                }
                .onChange(of: text) {
                    invalid = false
                    editing = text != shownHex
                }
                .padding(.horizontal, 6).padding(.vertical, 3)
                .background(RoundedRectangle(cornerRadius: 6).fill(Color.primary.opacity(0.06)))
                .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(invalid ? Color.red : .clear, lineWidth: 1.5))
                .accessibilityLabel(L("Exact color"))
            Button {
                panel.open(initial: shownHex, onChange: { _ = apply($0, false) }, onCommit: commit)
            } label: { Image(systemName: "eyedropper") }
                .buttonStyle(.borderless)
                .help(L("Open the macOS color picker"))
        }
        .onAppear { text = shownHex }
        // The code follows the colour (drags, undo, the panel) unless an edit is pending.
        .onChange(of: shownHex) { if !editing { text = shownHex } }
    }
}

/// Connects the shared `NSColorPanel` to one colour. Changes stream in as they happen and are
/// committed when the panel closes or after 0.3 s without changes.
@MainActor
final class ColorPanelLink: NSObject {
    private var onChange: ((String) -> Void)?
    private var onCommit: (() -> Void)?
    private var pending: DispatchWorkItem?
    private var closeObserver: NSObjectProtocol?

    func open(initial hex: String, onChange: @escaping (String) -> Void, onCommit: @escaping () -> Void) {
        self.onChange = onChange
        self.onCommit = onCommit
        let p = NSColorPanel.shared
        if let rgb = RGB(hex: hex) {
            p.color = NSColor(srgbRed: rgb.r / 255, green: rgb.g / 255, blue: rgb.b / 255, alpha: 1)
        }
        p.showsAlpha = false
        p.setTarget(self)
        p.setAction(#selector(changed(_:)))
        if let o = closeObserver { NotificationCenter.default.removeObserver(o) }
        closeObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.willCloseNotification, object: p, queue: .main
        ) { [weak self] _ in MainActor.assumeIsolated { self?.flush() } }
        p.orderFront(nil)
    }

    @objc private func changed(_ sender: NSColorPanel) {
        guard let c = sender.color.usingColorSpace(.sRGB) else { return }
        onChange?(RGB(r: c.redComponent * 255, g: c.greenComponent * 255, b: c.blueComponent * 255).hex)
        pending?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.flush() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3, execute: work)
    }

    private func flush() {
        pending?.cancel()
        pending = nil
        onCommit?()
    }
}

import Foundation
import Observation

/// Visual theme of one space and the writes that change it.
///
/// Every write goes through `AppModel.perform`, so undo labels, reloads and alerts
/// behave like any other change. Slider gestures only touch `draft` until they commit,
/// which makes one undo step per gesture.
@MainActor
@Observable
public final class ThemeEditor {
    public static let maxColors = 3
    /// Image extensions accepted as a background, lowercase.
    public static let imageExtensions: Set<String> = ["png", "jpg", "jpeg", "heic", "webp"]

    /// What the core returns for a space that never had a theme.
    public static let defaultTheme = ThemeRecord(
        mode: .auto, colors: ["field:232,0.55"], grain: 0.2, intensity: 0.5, background: .none
    )
    /// Quick colours: tapping one turns the set to that hue.
    public static let quickHues: [Double] = [0, 22, 43, 108, 162, 198, 223, 270, 317]
    static let fallbackColor = ThemeColor.field(hue: 232, vividness: 0.55)

    private let app: AppModel
    public private(set) var space: Space
    public private(set) var draft = ThemeEditor.defaultTheme
    /// True between the first uncommitted slider change and its commit.
    @ObservationIgnored private var gestureOpen = false
    /// Unrounded colours while a drag is open, so small steps add up before they are stored.
    private var live: [ThemeColor]?

    public init(app: AppModel, space: Space = .general) {
        self.app = app
        self.space = space
        load()
        app.addReloadObserver { [weak self] in self?.reloadIfIdle() }
    }

    /// Switches to another space's theme.
    public func show(_ space: Space) {
        self.space = space
        gestureOpen = false
        live = nil
        load()
    }

    /// Absolute path of the background image, if the theme has one.
    public var backgroundImagePath: String? {
        guard case .image(let rel) = draft.background else { return nil }
        return try? app.store.attachmentPath(rel: rel)
    }

    // MARK: - Reads

    /// The theme's colours; bare hexes saved before field colours read as field colours.
    public var colors: [ThemeColor] {
        live ?? draft.colors.map { ThemeColor(stored: $0) ?? Self.fallbackColor }
    }

    /// The colours as drawn in `dark` or light, with the text that reads on them. Writes nothing.
    public func rendered(dark: Bool) -> Legibility.Result {
        Legibility.resolve(colors, intensity: Double(draft.intensity), dark: dark)
    }

    /// Another space's theme, read only (the neighbour shown during a space swipe).
    public func preview(of space: Space) -> ThemeRecord {
        if space == self.space { return draft }
        return (try? app.store.theme(scope: space.scope)).map(Self.normalized) ?? Self.defaultTheme
    }

    /// Keeps what is stored within what the editor can show and fix: 1 to 3 colours.
    static func normalized(_ theme: ThemeRecord) -> ThemeRecord {
        var theme = theme
        theme.colors = Array(theme.colors.prefix(maxColors))
        if theme.colors.isEmpty { theme.colors = defaultTheme.colors }
        return theme
    }

    /// A reload (e.g. after a change over MCP or an undo) must not discard a slider
    /// gesture that is still going on.
    private func reloadIfIdle() {
        if !gestureOpen { load() }
    }

    private func load() {
        live = nil
        do {
            draft = Self.normalized(try app.store.theme(scope: space.scope))
            app.clearLoadFailure(source: "theme")
        } catch {
            draft = Self.defaultTheme
            app.reportLoadFailure(error, source: "theme", title: L("Couldn't load the theme"))
        }
    }

    // MARK: - Writes

    public func setMode(_ mode: ThemeModeRecord) {
        guard mode != draft.mode else { return }
        var theme = draft
        theme.mode = mode
        commit(theme)
    }

    /// Moves the set by the same amount, keeping its harmony. The main colour always moves
    /// (an exact one becomes a field colour, §5.6.6); exact secondary colours stay.
    public func moveSet(dHue: Double, dVividness: Double, committing: Bool) {
        setColors(colors.enumerated().map { i, c in
            if case .exact = c, i > 0 { return c }
            let p = c.fieldPosition
            return .field(hue: Self.wrap(p.hue + dHue), vividness: min(1, max(0, p.vividness + dVividness)))
        }, committing: committing)
    }

    /// Moves one colour to a point of the field; an exact colour becomes a field colour.
    public func movePoint(_ index: Int, to point: (hue: Double, vividness: Double), committing: Bool) {
        var cs = colors
        guard cs.indices.contains(index) else { return }
        cs[index] = .field(hue: Self.wrap(point.hue), vividness: min(1, max(0, point.vividness)))
        setColors(cs, committing: committing)
    }

    /// Turns the set so the main colour takes `hue`; the others keep their distance.
    public func rotate(toHue hue: Double) {
        moveSet(dHue: hue - colors[0].fieldPosition.hue, dVividness: 0, committing: true)
    }

    /// Adds a colour that goes with the main one: its hue +32° (second) or −32° (third), softer.
    public func addHarmonized() {
        var cs = colors
        guard cs.count < Self.maxColors else { return }
        let main = cs[0].fieldPosition
        let hue = main.hue + (cs.count == 1 ? 32 : -32)
        cs.append(.field(hue: Self.wrap(hue), vividness: min(0.95, main.vividness + 0.35)))
        setColors(cs, committing: true)
    }

    /// Removes the last colour; the main one stays.
    public func removeLast() {
        var cs = colors
        guard cs.count > 1 else { return }
        cs.removeLast()
        setColors(cs, committing: true)
    }

    /// Uses a typed code as is: 3 or 6 hex digits, with or without `#`. Returns false and
    /// writes nothing for anything else. `committing: false` (the macOS colour panel) keeps
    /// the change open until `commitGesture()`, so a whole panel session is one undo step.
    @discardableResult
    public func setExact(_ index: Int, hex: String, committing: Bool = true) -> Bool {
        let code = hex.trimmingCharacters(in: .whitespaces)
        guard let rgb = RGB(hex: code.hasPrefix("#") ? code : "#" + code), colors.indices.contains(index)
        else { return false }
        var cs = colors
        cs[index] = .exact(hex: rgb.hex)
        setColors(cs, committing: committing)
        return true
    }

    /// The work area's background colour, from the same field.
    public func setBackgroundField(hue: Double, vividness: Double, committing: Bool) {
        var theme = draft
        theme.background = .color(hex: ThemeColor.field(hue: Self.wrap(hue), vividness: min(1, max(0, vividness))).stored)
        guard theme != draft else { return }
        slide(theme, committing: committing)
    }

    public func setGrain(_ value: Float, committing: Bool) {
        var theme = draft
        theme.grain = min(max(value, 0), 1)
        slide(theme, committing: committing)
    }

    public func setIntensity(_ value: Float, committing: Bool) {
        var theme = draft
        theme.intensity = min(max(value, 0), 1)
        slide(theme, committing: committing)
    }

    /// Ends a slider gesture: writes the draft only if a gesture is open, so a slider
    /// released without changes (or a picker closed mid-gesture, twice) adds no undo step.
    public func commitGesture() {
        guard gestureOpen else { return }
        commit(draft)
    }

    private func setColors(_ cs: [ThemeColor], committing: Bool) {
        var theme = draft
        theme.colors = cs.map(\.stored)
        if committing {
            commit(theme)
        } else {
            live = cs
            slide(theme, committing: false)
        }
    }

    static func wrap(_ hue: Double) -> Double {
        let h = hue.truncatingRemainder(dividingBy: 360)
        return h < 0 ? h + 360 : h
    }

    public func setBackgroundNone() {
        guard draft.background != .none else { return }
        var theme = draft
        theme.background = .none
        commit(theme)
    }

    /// Copies the image into the data folder and uses it as background. Any other
    /// extension raises an alert and writes nothing.
    public func setBackgroundImage(url: URL) {
        let ext = url.pathExtension.lowercased()
        guard Self.imageExtensions.contains(ext) else {
            app.alert = AppAlert(
                title: L("Unsupported image"),
                message: L("Use a png, jpg, jpeg, heic or webp image.")
            )
            return
        }
        var theme = draft
        let scope = space.scope
        gestureOpen = false
        app.perform { store in
            let bytes = try Data(contentsOf: url)
            let rel = try store.importAttachment(bytes: bytes, ext: ext)
            theme.background = .image(path: rel)
            try store.setTheme(scope: scope, theme: theme)
        }
    }

    // MARK: - Private

    private func slide(_ theme: ThemeRecord, committing: Bool) {
        if committing {
            commit(theme)
        } else {
            draft = theme
            gestureOpen = true
        }
    }

    /// Writes `theme`; the reload that follows resets `draft` to what the core holds,
    /// so a refused write leaves the editor on the stored theme.
    private func commit(_ theme: ThemeRecord) {
        draft = theme
        gestureOpen = false
        live = nil
        let scope = space.scope
        app.perform { try $0.setTheme(scope: scope, theme: theme) }
    }
}

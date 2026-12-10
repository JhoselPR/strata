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
    /// 24 preset colours (hex), in rows of 6.
    public static let palette = [
        "#E5534B", "#F07F3C", "#F2B33D", "#E9D24A", "#8BBF3F", "#2EAD7B",
        "#2BA6A0", "#3FA7D6", "#5B7CFA", "#4A4E69", "#7A5BD6", "#9B6DDB",
        "#D45D9E", "#F28DB2", "#C0392B", "#A0522D", "#6B8E23", "#1F6F5C",
        "#1E3A5F", "#2C2C54", "#8A8F98", "#B8BCC4", "#3A3A3C", "#F2E6D0",
    ]
    public static let maxColors = 3
    /// Image extensions accepted as a background, lowercase.
    public static let imageExtensions: Set<String> = ["png", "jpg", "jpeg", "heic", "webp"]

    /// What the core returns for a space that never had a theme.
    public static let defaultTheme = ThemeRecord(
        mode: .auto, colors: ["#4A4E69"], grain: 0.2, intensity: 0.5, background: .none
    )

    private let app: AppModel
    public private(set) var space: Space
    public private(set) var draft = ThemeEditor.defaultTheme
    /// True between the first uncommitted slider change and its commit.
    @ObservationIgnored private var gestureOpen = false

    public init(app: AppModel, space: Space = .general) {
        self.app = app
        self.space = space
        load()
        app.addReloadObserver { [weak self] in
            MainActor.assumeIsolated { self?.reloadIfIdle() }
        }
    }

    /// Switches to another space's theme.
    public func show(_ space: Space) {
        self.space = space
        gestureOpen = false
        load()
    }

    /// Absolute path of the background image, if the theme has one.
    public var backgroundImagePath: String? {
        guard case .image(let rel) = draft.background else { return nil }
        return try? app.store.attachmentPath(rel: rel)
    }

    // MARK: - Reads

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
        do {
            draft = Self.normalized(try app.store.theme(scope: space.scope))
            app.clearLoadFailure(source: "theme")
        } catch {
            draft = Self.defaultTheme
            app.reportLoadFailure(error, source: "theme", title: "No se pudo cargar el tema")
        }
    }

    // MARK: - Writes

    public func setMode(_ mode: ThemeModeRecord) {
        guard mode != draft.mode else { return }
        var theme = draft
        theme.mode = mode
        commit(theme)
    }

    /// Adds a colour; ignores repeats (any case) and a fourth colour.
    public func addColor(_ hex: String) {
        guard draft.colors.count < Self.maxColors,
              !draft.colors.contains(where: { $0.caseInsensitiveCompare(hex) == .orderedSame })
        else { return }
        var theme = draft
        theme.colors.append(hex)
        commit(theme)
    }

    /// Removes a colour; the last one stays.
    public func removeColor(at index: Int) {
        guard draft.colors.count > 1, draft.colors.indices.contains(index) else { return }
        var theme = draft
        theme.colors.remove(at: index)
        commit(theme)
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

    public func setBackgroundNone() {
        guard draft.background != .none else { return }
        var theme = draft
        theme.background = .none
        commit(theme)
    }

    public func setBackgroundColor(_ hex: String) {
        var theme = draft
        theme.background = .color(hex: hex)
        guard theme != draft else { return }
        commit(theme)
    }

    /// Copies the image into the data folder and uses it as background. Any other
    /// extension raises an alert and writes nothing.
    public func setBackgroundImage(url: URL) {
        let ext = url.pathExtension.lowercased()
        guard Self.imageExtensions.contains(ext) else {
            app.alert = AppAlert(
                title: "Imagen no admitida",
                message: "Usa una imagen png, jpg, jpeg, heic o webp."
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
        let scope = space.scope
        app.perform { try $0.setTheme(scope: scope, theme: theme) }
    }
}

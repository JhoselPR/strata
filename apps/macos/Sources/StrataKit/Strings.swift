import Foundation

/// The app's text catalog (`en.lproj` / `es.lproj` in StrataKit). Every visible
/// string goes through `L`, so the UI follows the language macOS picked for the app.
public enum Strings {
    /// The catalog bundle; the language is chosen by the system at launch. In the app it is
    /// the copy in Contents/Resources (SwiftPM's `.module` only looks at the .app root and at
    /// this machine's build folder); in tests and `swift run`, `.module`.
    public static let bundle: Bundle = resourceBundle(resourceURL: Bundle.main.resourceURL) ?? .module

    /// The catalog bundle inside `resourceURL`, if it is there.
    static func resourceBundle(resourceURL: URL?) -> Bundle? {
        guard let url = resourceURL?.appendingPathComponent("Strata_StrataKit.bundle"),
              FileManager.default.fileExists(atPath: url.path) else { return nil }
        return Bundle(url: url)
    }

    /// The catalog for one language (`"en"`, `"es"`), for tests and previews.
    public static func bundle(for language: String) -> Bundle? {
        bundle.path(forResource: language, ofType: "lproj").flatMap(Bundle.init(path:))
    }

    /// The text for `key` in `bundle`, or nil when the catalog has no such key.
    static func lookup(_ key: String, bundle: Bundle) -> String? {
        let missing = "\u{1}missing"
        let value = bundle.localizedString(forKey: key, value: missing, table: nil)
        return value == missing ? nil : value
    }

    /// The catalog text for `key` with `args` filled in; the key itself when missing.
    static func format(_ key: String, _ args: [CVarArg], bundle: Bundle) -> String {
        let template = lookup(key, bundle: bundle) ?? key
        return args.isEmpty ? template : String(format: template, arguments: args)
    }
}

/// Localized text from the app catalog. Interpolations become `%@` / `%lld` in the key.
public func L(_ key: String.LocalizationValue, bundle: Bundle = Strings.bundle) -> String {
    String(localized: key, bundle: bundle)
}

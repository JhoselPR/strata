import Foundation

/// The language the user picked for the app in Settings. `system` follows macOS.
public enum AppLanguage: String, CaseIterable, Sendable {
    case system
    case english = "en"
    case spanish = "es"

    /// Our own record of the choice (AppleLanguages alone can't tell "system"
    /// from a global setting, since it falls through to the global domain).
    static let choiceKey = "StrataLanguage"

    public static func current(defaults: UserDefaults = .standard) -> AppLanguage {
        defaults.string(forKey: choiceKey).flatMap(AppLanguage.init(rawValue:)) ?? .system
    }

    /// `"en"` or `"es"`: the first of the preferred languages the app has, else English.
    public static func effective(preferred: [String] = Locale.preferredLanguages) -> String {
        for tag in preferred {
            let code = Locale(identifier: tag).language.languageCode?.identifier ?? tag
            if code == "en" || code == "es" { return code }
        }
        return "en"
    }

    /// Stores the choice; it takes effect the next time the app launches.
    public func apply(defaults: UserDefaults = .standard) {
        switch self {
        case .system:
            defaults.removeObject(forKey: Self.choiceKey)
            defaults.removeObject(forKey: "AppleLanguages")
        case .english, .spanish:
            defaults.set(rawValue, forKey: Self.choiceKey)
            defaults.set([rawValue], forKey: "AppleLanguages")
        }
    }

    /// The locale to format dates and numbers with.
    public static var locale: Locale { Locale(identifier: effective()) }
}

import Foundation

/// The letters shown for a person on a card.
public enum PersonInitials {
    /// First letters of the first two words, uppercased; empty for a blank name.
    public static func of(_ name: String) -> String {
        name.split(whereSeparator: \.isWhitespace).prefix(2).compactMap(\.first)
            .map { String($0).uppercased() }.joined()
    }
}

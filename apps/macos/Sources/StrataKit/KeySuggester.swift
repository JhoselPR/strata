import Foundation

/// Suggests a project key (2–4 letters A–Z) from a project name.
public enum KeySuggester {
    /// Key the core keeps for the General space.
    static let reserved = "GEN"

    /// Tries, in order: the words' initials (2–4 of them), the first 2, 3 and 4 letters
    /// of the first word, then the initials plus one letter A–Z. Returns the first
    /// candidate not in `taken` (case-insensitive) and not `GEN`, or "" if none fits.
    public static func suggest(name: String, taken: Set<String>) -> String {
        let words = name
            .folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "en_US_POSIX"))
            .uppercased()
            .split(whereSeparator: { !$0.isLetter })
            .map { String($0.filter { ("A"..."Z").contains($0) }) }
            .filter { !$0.isEmpty }
        guard let first = words.first else { return "" }

        let initials = String(words.prefix(4).compactMap(\.first))
        var candidates: [String] = []
        if initials.count >= 2 { candidates.append(initials) }
        for n in 2...4 where first.count >= n {
            candidates.append(String(first.prefix(n)))
        }
        if initials.count < 4 {
            candidates += (UnicodeScalar("A").value...UnicodeScalar("Z").value)
                .map { initials + String(UnicodeScalar($0)!) }
        }

        let used = Set(taken.map { $0.uppercased() })
        return candidates.first { (2...4).contains($0.count) && $0 != reserved && !used.contains($0) } ?? ""
    }
}

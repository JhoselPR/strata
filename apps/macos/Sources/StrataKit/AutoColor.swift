import Foundation

/// Colours handed out automatically to new labels and people.
public enum AutoColor {
    public static let palette = ["#E5484D", "#F76B15", "#FFC53D", "#46A758", "#12A594", "#0090FF", "#8E4EC6", "#D6409F"]

    /// The first palette colour not in `used`; when all are used, the least used (ties: the first).
    public static func next(used: [String]) -> String {
        let counts = palette.map { color in used.filter { $0.caseInsensitiveCompare(color) == .orderedSame }.count }
        let least = counts.min() ?? 0
        return palette[counts.firstIndex(of: least) ?? 0]
    }
}

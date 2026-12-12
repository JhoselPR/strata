import Foundation

/// The calendar's month heading ("Diciembre de 2026", "December 2026").
public enum MonthTitle {
    public static func string(for date: Date, locale: Locale) -> String {
        let f = DateFormatter()
        f.locale = locale
        f.setLocalizedDateFormatFromTemplate("LLLL yyyy")
        let s = f.string(from: date)
        return s.prefix(1).uppercased() + s.dropFirst()
    }
}

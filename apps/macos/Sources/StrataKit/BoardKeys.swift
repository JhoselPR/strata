import Foundation

public enum BoardKey { case left, right, up, down, `return`, delete }

/// The modifiers that change what a board key means. Caps Lock, numeric-pad and function
/// flags are not part of it, so the UI leaves them out when it builds this set.
public struct BoardKeyModifiers: OptionSet, Sendable {
    public let rawValue: Int
    public init(rawValue: Int) { self.rawValue = rawValue }
    public static let shift = BoardKeyModifiers(rawValue: 1)
    public static let control = BoardKeyModifiers(rawValue: 2)
    public static let option = BoardKeyModifiers(rawValue: 4)
    public static let command = BoardKeyModifiers(rawValue: 8)
}

/// What a key does on the focused board.
public enum BoardKeyAction: Equatable {
    case select(BoardDirection)
    case shiftPhase(Int)
    case reorder(Int)
    case open
    case archive

    public static func resolve(_ key: BoardKey, modifiers: BoardKeyModifiers) -> BoardKeyAction? {
        switch (key, modifiers) {
        case (.left, []): .select(.left)
        case (.right, []): .select(.right)
        case (.up, []): .select(.up)
        case (.down, []): .select(.down)
        case (.left, [.option]): .shiftPhase(-1)
        case (.right, [.option]): .shiftPhase(1)
        case (.up, [.option]): .reorder(-1)
        case (.down, [.option]): .reorder(1)
        case (.return, []): .open
        case (.delete, [.command]): .archive
        default: nil
        }
    }
}

import AppKit

enum SpaceSymbol {
    /// The project's SF Symbol name, or "folder" when the system does not know it.
    static func name(_ symbol: String) -> String {
        NSImage(systemSymbolName: symbol, accessibilityDescription: nil) == nil ? "folder" : symbol
    }
}

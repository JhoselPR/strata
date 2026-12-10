import AppKit
import Testing
@testable import StrataKit

@Test func symbols_are_valid_and_searchable() {
    #expect(Symbols.all.count >= 150)
    #expect(Set(Symbols.all).count == Symbols.all.count)
    for name in Symbols.all {
        #expect(NSImage(systemSymbolName: name, accessibilityDescription: nil) != nil, "\(name)")
    }
    #expect(Symbols.search("fold").contains("folder"))
    #expect(Symbols.search("FOLD").contains("folder"))
    #expect(Symbols.search("").count == Symbols.all.count)
    #expect(Symbols.search("zzzz-nothing").isEmpty)
}

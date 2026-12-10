import Testing
@testable import StrataKit

@Test func suggest_key_from_name() {
    #expect(KeySuggester.suggest(name: "Cliente X", taken: []) == "CX")
    #expect(KeySuggester.suggest(name: "Strata", taken: []) == "ST")
    #expect(KeySuggester.suggest(name: "Proyecto de mi casa", taken: []) == "PDMC")
    #expect(KeySuggester.suggest(name: "Ñandú Éxito", taken: []) == "NE")
    #expect(KeySuggester.suggest(name: "", taken: []) == "")
    #expect(KeySuggester.suggest(name: "東京", taken: []) == "")
}

@Test func suggest_key_avoids_taken_and_gen() {
    #expect(KeySuggester.suggest(name: "Cliente X", taken: ["CX"]) == "CL")
    #expect(KeySuggester.suggest(name: "Cliente X", taken: ["cx"]) == "CL")
    let gen = KeySuggester.suggest(name: "Gestión Eventos Nuevos", taken: [])
    #expect(gen != "GEN")
    #expect(gen == "GE")
    // First-word prefixes taken: falls back to initials plus a letter.
    #expect(KeySuggester.suggest(name: "Cliente X", taken: ["CX", "CL", "CLI", "CLIE"]) == "CXA")
}

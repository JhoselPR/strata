import Foundation

/// Curated catalogue of SF Symbols offered for collections and projects.
public enum Symbols {
    public static let all: [String] = [
        "folder", "folder.fill", "tray", "tray.full", "tray.2", "archivebox", "doc", "doc.text",
        "doc.richtext", "note.text", "book", "book.closed", "books.vertical", "bookmark",
        "magazine", "newspaper", "list.bullet", "list.number", "checklist", "checkmark.circle",
        "checkmark.square", "square.stack", "square.grid.2x2", "rectangle.stack", "calendar",
        "clock", "alarm", "timer", "hourglass", "stopwatch",
        "briefcase", "case", "bag", "cart", "creditcard", "banknote", "dollarsign.circle",
        "eurosign.circle", "chart.bar", "chart.pie", "chart.line.uptrend.xyaxis", "building.2",
        "building.columns", "house", "house.fill", "sofa", "bed.double", "lamp.desk", "lightbulb",
        "fan",
        "person", "person.2", "person.3", "person.crop.circle", "figure.walk", "figure.run",
        "heart", "heart.fill", "cross.case", "pills", "stethoscope", "bandage",
        "brain.head.profile", "lungs", "eye", "ear", "hand.raised", "hand.thumbsup",
        "star", "star.fill", "flag", "flag.fill", "bell", "tag", "pin", "mappin", "map", "globe",
        "globe.americas", "location", "paperplane", "airplane", "car", "bus", "tram", "bicycle",
        "sailboat", "fuelpump",
        "house.lodge", "tent", "mountain.2", "leaf", "tree", "flame", "drop", "bolt", "sun.max",
        "moon", "cloud", "cloud.rain", "snowflake", "wind", "tornado", "sparkles",
        "hammer", "wrench.and.screwdriver", "screwdriver", "paintbrush", "paintbrush.pointed",
        "pencil", "pencil.and.ruler", "ruler", "scissors", "paperclip", "link", "lock", "key",
        "shield", "gearshape", "gearshape.2", "slider.horizontal.3", "cpu", "memorychip",
        "desktopcomputer", "laptopcomputer", "iphone", "ipad", "applewatch", "keyboard", "printer",
        "server.rack", "externaldrive", "internaldrive", "opticaldiscdrive", "tv", "display",
        "terminal", "chevron.left.forwardslash.chevron.right", "curlybraces", "function", "number",
        "at", "envelope", "phone", "message", "bubble.left", "bubble.left.and.bubble.right",
        "quote.bubble", "megaphone", "antenna.radiowaves.left.and.right", "wifi", "network",
        "music.note", "music.mic", "headphones", "speaker.wave.2", "film", "camera", "photo",
        "video", "gamecontroller", "puzzlepiece", "theatermasks", "paintpalette", "guitars",
        "pianokeys",
        "graduationcap", "studentdesk", "backpack", "pencil.circle", "text.book.closed",
        "character.book.closed", "globe.europe.africa",
        "fork.knife", "cup.and.saucer", "wineglass", "birthday.cake", "carrot",
        "takeoutbag.and.cup.and.straw",
        "pawprint", "hare", "tortoise", "bird", "fish", "ladybug", "ant",
        "gift", "party.popper", "balloon", "trophy", "medal", "crown", "rosette", "target", "scope",
        "binoculars",
        "cube", "shippingbox", "cube.box", "archivebox.fill", "trash", "bin.xmark",
        "tray.and.arrow.down", "square.and.arrow.up", "arrow.triangle.2.circlepath",
        "arrow.clockwise",
        "circle", "square", "triangle", "diamond", "hexagon", "seal", "app.badge",
        "rectangle.on.rectangle",
        "dumbbell", "sportscourt", "soccerball", "basketball", "tennis.racket", "figure.yoga",
        "lightbulb.fill", "wand.and.stars", "atom", "testtube.2", "flask",
    ]

    /// Symbols whose name contains `query`, ignoring case. An empty query returns all.
    public static func search(_ query: String) -> [String] {
        let q = query.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return all }
        return all.filter { $0.localizedCaseInsensitiveContains(q) }
    }
}

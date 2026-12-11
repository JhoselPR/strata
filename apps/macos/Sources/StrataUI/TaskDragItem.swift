import SwiftUI
import UniformTypeIdentifiers

extension UTType {
    /// A task card dragged on the board (declared in Info.plist).
    static let strataTask = UTType(exportedAs: "dev.strata.task")
}

/// What is dragged around the board.
struct TaskDragItem: Codable, Transferable {
    let taskId: String

    static var transferRepresentation: some TransferRepresentation {
        CodableRepresentation(contentType: .strataTask)
    }
}

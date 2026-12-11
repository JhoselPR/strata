import SwiftUI
import StrataKit

extension View {
    /// The confirmation shown when a move waits for the user: a refused phase rule, or a task
    /// finished while it still depends on unfinished ones. Cancel is the default button (↩).
    func pendingMoveAlert(_ move: PendingMove?, cancel: @escaping () -> Void, confirm: @escaping () -> Void) -> some View {
        let isDependencies: Bool = { if case .dependencies = move?.kind { return true } else { return false } }()
        return alert(
            Self.pendingMoveTitle(move),
            isPresented: Binding(get: { move != nil }, set: { if !$0 { cancel() } }),
            presenting: move
        ) { _ in
            Button(L("Cancel"), role: .cancel, action: cancel)
                .keyboardShortcut(.defaultAction)
            Button(isDependencies ? L("Complete anyway") : L("Move anyway"), action: confirm)
        } message: { move in
            Text(verbatim: Self.pendingMoveMessage(move))
        }
    }

    private static func pendingMoveTitle(_ move: PendingMove?) -> String {
        if case .dependencies(let labels)? = move?.kind {
            let n = labels.count
            return L("This task depends on \(Int(n)) unfinished task(s)")
        }
        return L("Move blocked")
    }

    private static func pendingMoveMessage(_ move: PendingMove) -> String {
        guard case .dependencies(let labels) = move.kind else { return move.message }
        var lines = Array(labels.prefix(5))
        if labels.count > 5 {
            let more = labels.count - 5
            lines.append(L("and \(Int(more)) more"))
        }
        return lines.joined(separator: "\n")
    }
}

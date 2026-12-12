import SwiftUI
import StrataKit

extension View {
    /// The confirmation shown when a move waits for the user: a refused phase rule, or a task
    /// finished while it still depends on unfinished ones. Cancel is the default button (↩), and
    /// Esc cancels too: giving Cancel the default-action shortcut replaces the one its role brings,
    /// so Esc is handled by a key monitor that lives while the alert is up.
    ///
    /// Both closures get the move the alert showed. Dismissing cancels only that move. Confirming
    /// runs one main-queue hop after the dismissal, so a move it raises in turn (a full WIP limit
    /// after "Complete anyway") is presented as a new alert instead of being dismissed with this one.
    func pendingMoveAlert(
        _ move: PendingMove?, cancel: @escaping (PendingMove) -> Void, confirm: @escaping (PendingMove) -> Void
    ) -> some View {
        let isDependencies: Bool = { if case .dependencies = move?.kind { return true } else { return false } }()
        return escapeCancels(move, cancel: cancel).alert(
            Self.pendingMoveTitle(move),
            isPresented: Binding(get: { move != nil }, set: { if !$0, let move { cancel(move) } }),
            presenting: move
        ) { shown in
            Button(L("Cancel"), role: .cancel) { cancel(shown) }
                .keyboardShortcut(.defaultAction)
            Button(isDependencies ? L("Complete anyway") : L("Move anyway")) {
                DispatchQueue.main.async { confirm(shown) }
            }
        } message: { move in
            Text(verbatim: Self.pendingMoveMessage(move))
        }
    }

    private func escapeCancels(_ move: PendingMove?, cancel: @escaping (PendingMove) -> Void) -> some View {
        modifier(EscapeCancelsPendingMove(move: move, cancel: cancel))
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

private struct EscapeCancelsPendingMove: ViewModifier {
    let move: PendingMove?
    let cancel: (PendingMove) -> Void
    @State private var monitor: Any?

    func body(content: Content) -> some View {
        content
            .onChange(of: move, initial: true) { _, _ in
                if let m = monitor { NSEvent.removeMonitor(m); monitor = nil }
                guard let shown = move else { return }
                monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
                    guard event.keyCode == 53 else { return event }  // Esc
                    cancel(shown)
                    return nil
                }
            }
            .onDisappear { if let m = monitor { NSEvent.removeMonitor(m); monitor = nil } }
    }
}

import Foundation

/// Finishing a task that still depends on open tasks asks first, unless the target phase already
/// refuses that outright (the core then reports the rule).
public enum DoneGuard {
    /// The labels of the dependencies still pending when `taskId` moves into a done phase;
    /// empty when it does not apply.
    public static func blockers(store: StrataStore, taskId: String, from: PhaseRecord?, to: PhaseRecord) throws -> [String] {
        if from?.done == true || !to.done || to.blockPendingDeps { return [] }
        return try store.dependencies(taskId: taskId).filter { !$0.resolved }.map(\.label)
    }
}

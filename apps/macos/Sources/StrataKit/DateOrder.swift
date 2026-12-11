/// Keeps a task's start on or before its due date. Dates are "yyyy-MM-dd", so
/// comparing them as text is comparing them in time.
public enum DateOrder {
    /// The user picked a start: a due date before it moves up to it.
    public static func withStart(_ start: String?, due: String?) -> (start: String?, due: String?) {
        if let start, let due, due < start { return (start, start) }
        return (start, due)
    }

    /// The user picked a due date: a start after it moves back to it.
    public static func withDue(_ due: String?, start: String?) -> (start: String?, due: String?) {
        if let due, let start, start > due { return (due, due) }
        return (start, due)
    }
}

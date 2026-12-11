import Foundation
import Testing
@testable import StrataKit

private let ctx = HistoryContext(
    phases: ["p1": "Por hacer", "p2": "En curso", "p3": "Hecho"],
    labels: ["l1": "bug", "l2": "ui"],
    people: ["u1": "Ana"],
    tasks: ["t2": "CX-3 Diseño"]
)

private func event(
    _ field: String, table: String = "tasks", id: String = "t1",
    old: String? = nil, new: String? = nil, origin: String = "user"
) -> HistoryEventRecord {
    HistoryEventRecord(
        at: "2026-12-10T10:00:00Z", origin: origin, table: table, entityId: id,
        field: field, oldJson: old, newJson: new
    )
}

private func texts(_ events: [HistoryEventRecord], _ language: String) throws -> [String] {
    let bundle = try #require(Strings.bundle(for: language))
    return HistoryText.lines(events, taskId: "t1", context: ctx, bundle: bundle).map(\.text)
}

@Test func created() throws {
    let e = event("*", new: "{\"title\":\"x\"}")
    #expect(try texts([e], "en") == ["Created"])
    #expect(try texts([e], "es") == ["Creada"])
}

@Test func phase_change() throws {
    let e = event("phase_id", old: "\"p1\"", new: "\"p2\"")
    #expect(try texts([e], "en") == ["Moved from Por hacer to En curso"])
    #expect(try texts([e], "es") == ["Movida de Por hacer a En curso"])
}

@Test func priority_change() throws {
    let e = event("priority", old: "0", new: "3")
    #expect(try texts([e], "en") == ["Priority: high"])
    #expect(try texts([e], "es") == ["Prioridad: alta"])
    #expect(try texts([event("priority", new: "4")], "en") == ["Priority: urgent"])
    #expect(try texts([event("priority", new: "0")], "es") == ["Prioridad: ninguna"])
}

@Test func labels_change() throws {
    let e = event("label_ids", old: "[]", new: "[\"l1\",\"l2\"]")
    #expect(try texts([e], "en") == ["Labels: bug, ui"])
    #expect(try texts([e], "es") == ["Etiquetas: bug, ui"])
    #expect(try texts([event("label_ids", old: "[\"l1\"]", new: "[]")], "en") == ["Labels removed"])
}

@Test func assignee_cleared() throws {
    let e = event("assignee_id", old: "\"u1\"", new: "null")
    #expect(try texts([e], "en") == ["Assignee removed"])
    #expect(try texts([e], "es") == ["Responsable quitado"])
    #expect(try texts([event("assignee_id", new: "\"u1\"")], "en") == ["Assignee: Ana"])
}

@Test func due_date_set() throws {
    let e = event("due_date", old: "null", new: "\"2026-12-12\"")
    #expect(try texts([e], "en") == ["Due date: 12 Dec"])
    #expect(try texts([e], "es") == ["Fecha de fin: 12 dic"])
}

@Test func checklist_added_and_done() throws {
    let add = event("*", table: "checklist_items", id: "c1", new: "{\"text\":\"Pintar\",\"done\":false,\"task_id\":\"t1\"}")
    let done = event("done", table: "checklist_items", id: "c1", old: "false", new: "true")
    #expect(try texts([done, add], "en") == ["Checklist: “Pintar” done", "Checklist: added “Pintar”"])
    #expect(try texts([done, add], "es") == ["Checklist: «Pintar» hecho", "Checklist: añadido «Pintar»"])
}

@Test func dependency_resolved_by_hand() throws {
    let add = event("*", table: "dependencies", id: "d1", new: "{\"kind\":\"text\",\"text\":\"Llamar a Ana\",\"task_id\":\"t1\",\"resolved_manual\":false}")
    let resolved = event("resolved_manual", table: "dependencies", id: "d1", old: "false", new: "true")
    #expect(try texts([resolved, add], "en").first == "Dependency resolved: Llamar a Ana")
    #expect(try texts([resolved, add], "es").first == "Dependencia resuelta: Llamar a Ana")
}

@Test func target_task_done() throws {
    let e = event("phase_id", id: "t2", old: "\"p2\"", new: "\"p3\"")
    #expect(try texts([e], "en") == ["CX-3 Diseño moved to Hecho"])
    #expect(try texts([e], "es") == ["CX-3 Diseño pasó a Hecho"])
}

@Test func rule_override() throws {
    let e = event("rule_override", new: "null")
    #expect(try texts([e], "en") == ["Moved despite a phase rule"])
    #expect(try texts([e], "es") == ["Movida pese a una regla de fase"])
}

@Test func agent_origin_marked() throws {
    let bundle = try #require(Strings.bundle(for: "en"))
    let lines = HistoryText.lines(
        [event("pinned", new: "true", origin: "mcp"), event("pinned", new: "true")],
        taskId: "t1", context: ctx, bundle: bundle
    )
    #expect(lines.map(\.byAgent) == [true, false])
    #expect(lines[0].date == ISO8601DateFormatter().date(from: "2026-12-10T10:00:00Z"))
}

@Test func unknown_field_is_generic() throws {
    #expect(try texts([event("mystery", new: "1")], "en") == ["Updated"])
    #expect(try texts([event("mystery", new: "1")], "es") == ["Actualizada"])
}

@Test func updated_at_is_skipped() throws {
    #expect(try texts([event("updated_at", new: "\"2026-12-10T10:00:00Z\"")], "en") == [])
}

@Test func title_is_worded() throws {
    let e = event("title", old: "\"Viejo\"", new: "\"Pintar\"")
    #expect(try texts([e], "en") == ["Title: “Pintar”"])
    #expect(try texts([e], "es") == ["Título: «Pintar»"])
}

@Test func description_is_worded() throws {
    let e = event("description_md", old: "\"a\"", new: "\"b\"")
    #expect(try texts([e], "en") == ["Description changed"])
    #expect(try texts([e], "es") == ["Descripción cambiada"])
}

@Test func lone_sort_is_reordered() throws {
    let e = event("sort", old: "1", new: "2")
    #expect(try texts([e], "en") == ["Reordered"])
    #expect(try texts([e], "es") == ["Reordenada"])
}

@Test func sort_with_phase_change_is_skipped() throws {
    let move = event("phase_id", old: "\"p1\"", new: "\"p2\"")
    let sort = event("sort", old: "1", new: "2")
    #expect(try texts([sort, move], "en") == ["Moved from Por hacer to En curso"])
    // A sort at another moment is still a reorder.
    var later = sort
    later.at = "2026-12-10T11:00:00Z"
    #expect(try texts([later, move], "en") == ["Reordered", "Moved from Por hacer to En curso"])
}

@Test func write_burst_reads_in_words() throws {
    let events = [
        event("updated_at", new: "\"x\""), event("pinned", new: "true"),
        event("archived_at", new: "\"2026-12-10T10:00:00Z\""),
        event("archived_at", old: "\"2026-12-10T10:00:00Z\"", new: "null"),
        event("start_date", new: "\"2026-12-01\""),
    ]
    let t = try texts(events, "es")
    #expect(!t.contains("Actualizada"))
    #expect(t == ["Tarea fijada", "Tarea archivada", "Restaurada", "Fecha de inicio: 1 dic"])
}

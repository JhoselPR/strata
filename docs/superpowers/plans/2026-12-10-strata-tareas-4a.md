# Plan 4a: tareas en la app (macOS), plan de implementación

> **Para agentes:** SUB-SKILL REQUERIDA: superpowers:subagent-driven-development (recomendada) o superpowers:executing-plans. Los pasos usan casillas (`- [ ]`).

**Objetivo:** que la app sirva para el trabajo diario con tareas: tablero, panel de tarea, Backlog, Fijadas y Archivados, resumen de Home con tareas, y volver a la tarea abierta.

**Arquitectura:** el núcleo Rust ya tiene la lógica de tareas. Este plan añade tres consultas al núcleo (proyectos archivados sin tareas, contadores de tarjeta en lote, historial de una tarea con sus hijos), expone tareas en `strata-ffi` con métodos finos y crea en StrataKit modelos observables probados (`BoardModel`, `TaskDetailModel`, `TaskPanelModel`, `BacklogModel`, `HistoryText`). Las vistas de StrataUI solo pintan esos modelos.

**Tecnología:** Rust (rusqlite, UniFFI), SwiftUI en macOS 26, Swift Testing.

**Spec:** `docs/specs/2026-12-10-strata-tareas-4a-design.md` (y la v1, `docs/specs/2026-12-09-strata-design.md`, §5–§6 y §10).

**Rama:** `feat/macos-tareas`, desde `main`.

## Restricciones globales
- Toda la lógica de negocio en el núcleo; la app solo presenta. Lo que falte se añade al núcleo con tests.
- Convenciones del puente (cabecera de `crates/strata-ffi/src/lib.rs`): ids como strings UUID, fechas `YYYY-MM-DD`, ámbito como `scope_: Option<String>` (`None` = General). Cada método es una conversión fina sobre una llamada del núcleo.
- Rendimiento (v1 §10): cambio de vista < 100 ms, respuesta a una acción < 50 ms percibidos, con 10.000 tareas y 100 proyectos.
- Cada texto visible pasa por `L()`; tras añadir textos, `python3 scripts/l10n/catalog.py` (español en su diccionario `ES`) debe terminar con `missing []`.
- Animaciones por `Motion` (respetan Reducir movimiento). Accesibilidad: tarjetas y filas con etiqueta para VoiceOver; todo arrastre tiene equivalente con teclado.
- Tests: `cargo test --workspace` para Rust y `./scripts/test-app.sh` para la app (regenera el puente).
- No se sube nada a GitHub sin permiso del usuario.

## Revisión: en qué fijarse
1. **Claude (MCP) cambia la tarea abierta mientras el usuario escribe su descripción:** lo escrito no se pisa; los demás campos se refrescan. Test `editing_field_is_not_overwritten_by_reload` (Task 7).
2. **La tarea abierta se archiva o se borra desde fuera:** el panel se cierra sin error. Test `panel_closes_when_task_vanishes` (Task 8).
3. **Soltar una tarjeta en su mismo sitio, o ⌥← en la primera fase:** no escribe nada ni crea un paso de deshacer. Test `move_to_same_place_writes_nothing` (Task 5).
4. **Crear una tarea con el título vacío o solo espacios:** no crea nada ni muestra alerta; el campo sigue abierto. Test `empty_title_creates_nothing` (Task 5).
5. **Restaurar la sesión con una tarea abierta de un proyecto que se archivó:** no se abre nada. Test `restore_drops_open_task_of_archived_project` (Task 10).

---

### Task 1: Pendientes del núcleo y del puente

Cubre los pendientes 1–3 del diseño.

**Archivos:**
- Modificar: `crates/strata-core/src/model/project.rs`, `crates/strata-core/src/model/task.rs`, `crates/strata-mcp/src/tools/tasks.rs`, los demás constructores de `NewTask` (`export.rs`, `quick_add.rs`, `undo.rs`, `reminders.rs`, `db.rs`), `crates/strata-ffi/src/lib.rs`, `apps/macos/Sources/StrataKit/ErrorText.swift`, `scripts/l10n/catalog.py`
- Tests: `crates/strata-core/tests/t09_archive.rs`, `t04_tasks.rs`, `crates/strata-ffi/tests/t01_ffi.rs`, `apps/macos/Tests/StrataKitTests/LocalizationTests.swift`

**Interfaces:**
- Produce: `Store::archived_projects(&self) -> Result<Vec<Project>>`; `NewTask.description_md: String` (por defecto vacío); `StrataError::DependencyCycle` y `StrataError::HasDependents { tasks: Vec<String> }` (cada elemento `"CX-3 Título"`).

- [ ] **Step 1: Tests que fallan**
  - `t09_archive.rs`: `archived_projects_reads_no_tasks` — archiva un proyecto y una tarea suelta; `archived_projects()` devuelve solo el proyecto.
  - `t04_tasks.rs`: `create_with_description_is_one_undo_step` — `create_task(NewTask { description_md: "d".into(), .. })` guarda `"d"`; un `undo()` deja cero tareas.
  - `t01_ffi.rs`: `has_dependents_names_the_tasks` — B depende de A (vía el núcleo); archivar A sin `force` da `HasDependents { tasks: ["GEN-2 B"] }` (o el id que toque); `dependency_cycle_is_its_own_error`.
  - `LocalizationTests.swift`: `dependency_errors_are_localized` — en es, `.DependencyCycle` y `.HasDependents` dan texto en español, distinto del inglés.
- [ ] **Step 2:** `cargo test --workspace` y `./scripts/test-app.sh` → FALLAN por lo que falta.
- [ ] **Step 3: Implementar**
  - `archived_projects`: una sola consulta de proyectos; `list_archived_projects` del puente la usa en vez de `list_archived(None)`.
  - `description_md` en `NewTask`, escrito en el mismo `write` de `create_task_in`; los demás constructores lo dejan vacío salvo `strata-mcp`, que pasa la descripción ahí y quita su segunda escritura.
  - `From<Error>` del puente: `DependencyCycle` y `HasDependents(ids)` a sus variantes (resuelve `display_id` y título de cada id).
  - `ErrorText`: textos "That would create a dependency cycle." y "Other tasks depend on this one: %@." (con la lista unida por ", ").
- [ ] **Step 4:** los dos comandos de test → PASAN.
- [ ] **Step 5: Commit** `fix: pendientes del núcleo para el plan 4a`

### Task 2: Contadores de tarjeta en lote e historial de una tarea (núcleo)

**Archivos:**
- Modificar: `crates/strata-core/src/queries.rs`, `crates/strata-core/src/history.rs`, `crates/strata-core/src/lib.rs`
- Tests: `crates/strata-core/tests/t11_queries.rs`, nuevo `crates/strata-core/tests/t20_task_history.rs`

**Interfaces:**
- Produce: `pub struct TaskStats { pub task_id: Id, pub checklist_done: u32, pub checklist_total: u32, pub pending_dependencies: u32 }`; `Store::task_stats(&self, ids: &[Id]) -> Result<Vec<TaskStats>>` (mismo orden que `ids`); `Store::task_history(&self, task_id: Id) -> Result<Vec<Event>>` (más reciente primero).

- [ ] **Step 1: Tests que fallan**
  - `task_stats_counts`: tarea con 3 elementos de checklist (1 hecho) y 2 dependencias (una de tarea cuyo destino está en fase `done`, una externa sin resolver) → `(1, 3, 1)`; tarea sin nada → `(0, 0, 0)`.
  - `task_stats_scales`: 10.000 tareas en 100 proyectos; `task_stats` de todas tarda < 1 s en debug (mide con `Instant`).
  - `t20_task_history.rs`:
    - `history_includes_checklist_and_dependencies`: crear tarea, añadir y marcar un elemento de checklist, añadir una dependencia externa, marcarla resuelta → los eventos de esos hijos están en `task_history`, más recientes primero.
    - `history_keeps_removed_children`: un elemento de checklist borrado sigue apareciendo (su alta y su baja).
    - `history_shows_automatic_resolution`: A depende de B; mover B a una fase `done` → `task_history(A)` incluye el evento `phase_id` de B.
- [ ] **Step 2:** `cargo test -p strata-core` → FALLAN.
- [ ] **Step 3: Implementar**
  - `task_stats`: consultas agrupadas (no una por tarea): checklist con `GROUP BY task_id`; dependencias pendientes con el mismo criterio que `count_pending` (tarea: destino fuera de fase `done`; otras: `resolved_manual = 0`).
  - `task_history`: eventos cuyo `entity_id` es la tarea; más los de las entidades de `checklist_items` y `dependencies` cuyo evento `*` (alta o baja) lleva `task_id` igual a la tarea (`json_extract` sobre `new`/`old`); más los eventos `phase_id` de las tareas destino de sus dependencias de tipo tarea, desde que se creó la dependencia.
- [ ] **Step 4:** `cargo test -p strata-core` → PASA.
- [ ] **Step 5: Commit** `feat(core): contadores de tarjeta e historial de tarea`

### Task 3: Tareas en el puente

**Archivos:**
- Modificar: `crates/strata-ffi/src/lib.rs`
- Test: `crates/strata-ffi/tests/t02_tasks.rs` (nuevo)

**Interfaces:**
- Consume: Task 1 y Task 2.
- Produce (Rust; en Swift con camelCase):
  - Registros:
    - `TaskRecord { id, scope: Option<String>, display_id, title, description_md, phase_id, sort: f64, priority: u8 (0 ninguna … 4 urgente), label_ids: Vec<String>, assignee_id: Option<String>, start_date: Option<String>, due_date: Option<String>, pinned, archived, checklist_done: u32, checklist_total: u32, pending_dependencies: u32 }`
    - `PhaseRecord { id, name, color, sort, done, hidden, wip_limit: Option<u32> }`
    - `LabelRecord { id, name, color }`, `PersonRecord { id, name, color }`
    - `ChecklistItemRecord { id, text, done }`
    - `enum DependencyKindRecord { Person, External, Task }`; `DependencyRecord { id, kind, person_id: Option<String>, note, text: Option<String>, target_task_id: Option<String>, resolved, label }`
    - `enum NewDependencyRecord { Person { person_id, note }, External { text }, Task { task_id } }`
    - `HistoryEventRecord { at: String (RFC 3339), origin: String ("user"/"mcp"), table, entity_id, field, old_json: Option<String>, new_json: Option<String> }`
  - Métodos de `StrataStore`:
    - Lectura: `list_tasks(scope_: Option<String>, everywhere: bool, pinned_only: bool) -> Vec<TaskRecord>` (`everywhere`: todas las no archivadas, ignora `scope_`), `task(id_) -> TaskRecord`, `list_archived_tasks(project: Option<String>) -> Vec<TaskRecord>`, `phases(scope_) -> Vec<PhaseRecord>`, `labels(scope_) -> Vec<LabelRecord>`, `people() -> Vec<PersonRecord>`, `checklist(task_id) -> Vec<ChecklistItemRecord>`, `dependencies(task_id) -> Vec<DependencyRecord>`, `task_history(task_id) -> Vec<HistoryEventRecord>`.
    - Escritura (cada una devuelve la `TaskRecord` nueva salvo indicación): `create_task(scope_, title, phase_id: Option<String>, description: String)`, `set_task_title(id_, title)`, `set_task_description(id_, text)`, `set_task_priority(id_, priority: u8)`, `set_task_labels(id_, label_ids)`, `set_task_assignee(id_, person_id: Option<String>)`, `set_task_dates(id_, start: Option<String>, due: Option<String>)`, `set_task_pinned(id_, pinned)`, `move_task(id_, phase_id, before: Option<String>, force: bool)`, `move_task_to_scope(id_, scope_, phase_id: Option<String>)`, `archive_task(id_, force: bool)`, `restore_task(id_)`, `delete_task_permanently(id_) -> ()`.
    - Hijos y catálogos: `create_label(scope_, name, color) -> LabelRecord`, `create_person(name, color) -> PersonRecord`, `add_checklist_item(task_id, text) -> ChecklistItemRecord`, `set_checklist_done(id_, done)`, `update_checklist_text(id_, text)`, `remove_checklist_item(id_)`, `reorder_checklist_item(id_, index: u32)`, `add_dependency(task_id, new: NewDependencyRecord) -> DependencyRecord`, `set_dependency_resolved(id_, resolved)`, `remove_dependency(id_)`.
  - Las listas de `TaskRecord` se arman con una sola llamada a `task_stats` y un mapa de claves de proyecto (no una consulta por tarea).

- [ ] **Step 1: Tests que fallan** en `t02_tasks.rs`:
  - `create_list_and_move`: crea dos tareas en General, `list_tasks(None, false, false)` las da con `display_id` y la fase primera; `move_task` a la segunda fase las cambia.
  - `rule_violation_then_force`: con `only_from` en una fase, `move_task(.., false)` falla con `RuleViolation` y con `true` mueve.
  - `card_counts_travel`: `checklist_done/total` y `pending_dependencies` llegan en `list_tasks`.
  - `setters_are_one_step_each`: cada `set_task_*` cambia su campo y un `undo` lo revierte.
  - `archived_tasks_and_delete`: `archive_task` → sale de `list_tasks` y está en `list_archived_tasks(None)`; `delete_task_permanently` de una no archivada da `NotArchived`.
  - `history_travels`: `task_history` tras un cambio de título trae un evento `title` con `origin == "user"`.
- [ ] **Step 2:** `cargo test -p strata-ffi` → FALLA.
- [ ] **Step 3:** Implementar los registros, conversiones y métodos anteriores.
- [ ] **Step 4:** `cargo test -p strata-ffi` y `./scripts/test-app.sh` (regenera los enlaces) → PASAN.
- [ ] **Step 5: Commit** `feat(ffi): tareas en el puente`

### Task 4: Colores automáticos y texto del historial (StrataKit)

**Archivos:**
- Crear: `apps/macos/Sources/StrataKit/AutoColor.swift`, `apps/macos/Sources/StrataKit/HistoryText.swift`
- Tests: `apps/macos/Tests/StrataKitTests/AutoColorTests.swift`, `HistoryTextTests.swift`

**Interfaces:**
- Produce:
  - `enum AutoColor { static let palette: [String]; static func next(used: [String]) -> String }`; `palette = ["#E5484D", "#F76B15", "#FFC53D", "#46A758", "#12A594", "#0090FF", "#8E4EC6", "#D6409F"]`; devuelve el primero no usado y, si todos lo están, el menos usado (empate: el primero).
  - `struct HistoryContext { phases: [String: String]; labels: [String: String]; people: [String: String]; tasks: [String: String] }` (id → nombre; `tasks`: id → "CX-3 Título").
  - `struct HistoryLine: Identifiable { id: String; text: String; date: Date; byAgent: Bool }`.
  - `enum HistoryText { static func lines(_ events: [HistoryEventRecord], taskId: String, context: HistoryContext, bundle: Bundle = Strings.bundle) -> [HistoryLine] }` — una línea por evento; los eventos `*` de la propia tarea con `new` dan "Created"; varios eventos del mismo grupo pueden dar varias líneas.

- [ ] **Step 1: Tests que fallan**
  - `AutoColorTests`: `first_unused_color`, `least_used_when_full`.
  - `HistoryTextTests` (en y es), uno por caso:
    - `phase_change` → "Moved from Por hacer to En curso" / "Movida de Por hacer a En curso";
    - `priority_change` → "Priority: high" / "Prioridad: alta";
    - `labels_change` → "Labels: bug, ui";
    - `assignee_cleared` → "Assignee removed";
    - `due_date_set` → "Due date: 12 Dec" (formato corto del idioma);
    - `checklist_added_and_done` → "Checklist: added “Pintar”", "Checklist: “Pintar” done";
    - `dependency_resolved_by_hand` → "Dependency resolved: Llamar a Ana";
    - `target_task_done` (evento `phase_id` de otra tarea) → "CX-3 Diseño moved to Hecho";
    - `rule_override` → "Moved despite a phase rule";
    - `agent_origin_marked` → `byAgent == true` para `origin == "mcp"`;
    - `unknown_field_is_generic` → "Updated".
- [ ] **Step 2:** `./scripts/test-app.sh` → FALLA.
- [ ] **Step 3:** Implementar; textos nuevos al catálogo.
- [ ] **Step 4:** `./scripts/test-app.sh` → PASA.
- [ ] **Step 5: Commit** `feat(macos): colores automáticos y texto del historial`

### Task 5: Modelo del tablero (StrataKit)

**Archivos:**
- Crear: `apps/macos/Sources/StrataKit/BoardModel.swift`
- Test: `apps/macos/Tests/StrataKitTests/BoardModelTests.swift`

**Interfaces:**
- Consume: Task 3.
- Produce:
  - `@MainActor @Observable final class BoardModel { init(app: AppModel, scope: String?) }`
  - Estado: `phases: [PhaseRecord]` (visibles, en orden), `tasks(in phaseId: String) -> [TaskRecord]` (por `sort`), `labels: [String: LabelRecord]`, `people: [String: PersonRecord]`, `selection: String?`, `pendingMove: PendingMove?`, `pendingArchive: PendingArchive?`.
  - `struct PendingMove { taskId: String; phaseId: String; before: String?; message: String }`; `struct PendingArchive { taskId: String; dependents: [String] }`.
  - Acciones: `load()` (también tras cada recarga de `AppModel`, vía `addReloadObserver`); `move(_ taskId: String, to phaseId: String, before: String?)`; `confirmMove()`; `cancelMove()`; `create(title: String, in phaseId: String) -> TaskRecord?` (selecciona la nueva); `archive(_ taskId: String)`; `confirmArchive()`; `cancelArchive()`; `select(_ direction: BoardDirection)` (`enum BoardDirection { up, down, left, right }`); `shiftPhase(_ delta: Int)` (⌥←/→ sobre la selección); `reorder(_ delta: Int)` (⌥↑/↓).
  - Un `RuleViolation` deja la tarea donde estaba y rellena `pendingMove` con `ErrorText`; `HasDependents` rellena `pendingArchive`. Otros errores, alerta de `AppModel`.

- [ ] **Step 1: Tests que fallan** (con un `AppModel` sobre un directorio temporal; las tareas se crean por el puente):
  - `columns_follow_phases_and_hide_hidden`;
  - `move_between_columns_and_within`;
  - `move_to_same_place_writes_nothing` (el `undoLabel` no cambia; ⌥← en la primera fase y ⌥↑ en la primera tarea tampoco);
  - `rule_violation_asks_then_forces` (`pendingMove` no nil, tarea en su sitio; `confirmMove()` la mueve);
  - `create_selects_new_task_at_column_end`;
  - `empty_title_creates_nothing` (`""` y `"   "` → nil, sin alerta);
  - `archive_with_dependents_asks` (`pendingArchive.dependents` con "GEN-2 B"; `confirmArchive()` archiva);
  - `arrow_selection_moves_across_columns` (derecha salta a la columna siguiente, a la misma altura o la última);
  - `reload_keeps_selection_and_drops_vanished` (si la tarea seleccionada desaparece, `selection` pasa a nil).
- [ ] **Step 2:** `./scripts/test-app.sh` → FALLA.
- [ ] **Step 3:** Implementar `BoardModel`.
- [ ] **Step 4:** `./scripts/test-app.sh` → PASA.
- [ ] **Step 5: Commit** `feat(macos): modelo del tablero`

### Task 6: Vista del tablero (StrataUI)

**Archivos:**
- Crear: `apps/macos/Sources/StrataUI/BoardView.swift` (columnas, campo de nueva tarea, teclado), `apps/macos/Sources/StrataUI/TaskCard.swift`, `apps/macos/Sources/StrataUI/TaskDragItem.swift`
- Modificar: `ProjectSpace.swift` (la pestaña Tablero muestra `BoardView`), `GeneralSpace.swift` (la vista `.generalBoard` muestra `BoardView` con `scope: nil`), `MainWindow.swift` (pasa si el fondo es imagen)

**Interfaces:**
- Consume: Task 5.
- Produce: `struct BoardView: View { init(model: BoardModel, translucent: Bool, onOpen: (String) -> Void) }`; `struct TaskDragItem: Codable, Transferable { let taskId: String }`, con un tipo de contenido propio, igual que `TreeItem` del árbol.

- [ ] **Step 1: Implementar** según el diseño (§ Tablero):
  - Columnas en `ScrollView(.horizontal)` con `LazyVStack` por columna. Cabecera: punto de color, nombre, número y "N/límite" en rojo si se pasa.
  - Fondo de columna: `.ultraThinMaterial` si `translucent`; si no, `Color.primary.opacity(0.04)`.
  - `TaskCard`: ID y título, etiquetas con color, prioridad, fin (rojo si vencida y la fase no es `done`), iniciales del responsable, "3/5", "⏳ N". Atenuada en fases `done`. Etiqueta de accesibilidad con título, fase y fecha.
  - Arrastre con `.draggable(TaskDragItem)` y `.dropDestination` por tarjeta (antes de ella) y al final de columna; marca del hueco mientras se arrastra.
  - "+ New task" al pie: ↩ crea y sigue abierto; Esc cierra.
  - Teclado del tablero enfocado: flechas → `select`; ↩ → `onOpen`; ⌥←/→ → `shiftPhase`; ⌥↑/↓ → `reorder`; ⌘⌫ → `archive`.
  - Alertas de `pendingMove` ("Cancel" / "Move anyway") y de `pendingArchive` ("Cancel" / "Archive anyway", con la lista).
- [ ] **Step 2:** `python3 scripts/l10n/catalog.py` → `missing []`; `./scripts/test-app.sh` → PASA.
- [ ] **Step 3: Comprobar en la app** (`./scripts/bundle-app.sh`, datos de prueba con tareas creadas por el puente o MCP):
  - arrastre entre columnas y dentro de una;
  - una regla bloquea y "Mover igualmente" mueve;
  - crear varias seguidas;
  - teclado completo;
  - columnas translúcidas con fondo de imagen;
  - en es y en.
- [ ] **Step 4: Commit** `feat(macos): tablero`

### Task 7: Modelo de la tarea abierta (StrataKit)

**Archivos:**
- Crear: `apps/macos/Sources/StrataKit/TaskDetailModel.swift`
- Test: `apps/macos/Tests/StrataKitTests/TaskDetailModelTests.swift`

**Interfaces:**
- Consume: Tasks 3 y 4.
- Produce:
  - `@MainActor @Observable final class TaskDetailModel { init(app: AppModel, taskId: String) }`
  - Estado: `task: TaskRecord?` (nil si ya no existe), `isReadOnly: Bool` (archivada), `phases`, `labels`, `people`, `checklist: [ChecklistItemRecord]`, `dependencies: [DependencyRecord]`, `history: [HistoryLine]`, `pendingArchive: [String]?`.
  - Edición de texto: `editingField: TaskTextField?` (`enum TaskTextField { title, description, checklist(String) }`); `beginEditing(_:)`, `commit(_ field: TaskTextField, text: String)`. Una recarga no cambia el texto del campo en edición.
  - Acciones (cada una, un paso de deshacer): `setPhase`, `setPriority`, `setLabels`, `setAssignee`, `setDates(start:due:)`, `setPinned`, `createLabel(named:) -> LabelRecord?` (color `AutoColor.next(used:)` entre las etiquetas del ámbito), `createPerson(named:) -> PersonRecord?`, operaciones de checklist (añadir, marcar, editar, mover a índice, borrar) y de dependencias (añadir de los tres tipos, marcar resuelta, quitar), `moveToScope(_ scope: String?, phaseId: String?)`, `archive()`, `confirmArchive()`, `restore()`, `deletePermanently()`.
  - Cambio de fase con regla: igual que el tablero (`pendingMove` y `confirmMove()`).

- [ ] **Step 1: Tests que fallan:**
  - `loads_task_children_and_history`;
  - `editing_field_is_not_overwritten_by_reload` (en edición de la descripción, otro `StrataStore.openAsAgent` cambia la descripción y el título; tras `app.reload()` el título nuevo se ve y el borrador no cambia);
  - `commit_writes_once` (el mismo texto no escribe);
  - `create_label_picks_unused_color`;
  - `dependency_kinds` (los tres tipos; el de tarea se resuelve al mover el destino a `done`);
  - `cycle_is_reported_in_words`;
  - `archived_task_is_read_only` (restaurar y borrar de verdad funcionan; los setters no escriben);
  - `move_to_general_and_back`.
- [ ] **Step 2:** `./scripts/test-app.sh` → FALLA.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `./scripts/test-app.sh` → PASA.
- [ ] **Step 5: Commit** `feat(macos): modelo de la tarea abierta`

### Task 8: Panel de tarea y pantalla completa (StrataUI)

**Archivos:**
- Crear: `apps/macos/Sources/StrataKit/TaskPanelModel.swift`, `apps/macos/Sources/StrataUI/TaskPanel.swift` (cabecera, detalles, historial, pantalla completa), `apps/macos/Sources/StrataUI/TaskPickers.swift` (fase, prioridad, etiquetas, responsable, fechas, destino al mover)
- Modificar: `MainWindow.swift` (el panel va superpuesto a la derecha de la `WorkArea`; la pantalla completa ocupa la tarjeta), `BoardView.swift` (`onOpen`)
- Test: `apps/macos/Tests/StrataKitTests/TaskPanelModelTests.swift`

**Interfaces:**
- Consume: Task 7.
- Produce:
  - `@MainActor @Observable final class TaskPanelModel { init(app: AppModel) }`
  - Estado: `openTaskId: String?`, `fullScreen: Bool`, `detail: TaskDetailModel?`.
  - Acciones: `open(_ taskId: String, siblings: [String])`, `close()`, `toggleFullScreen()`, `showNext()`, `showPrevious()` (dentro de `siblings`).
  - Se cierra solo cuando, tras una recarga, la tarea ya no existe (las archivadas sí se pueden abrir, de solo lectura).

- [ ] **Step 1: Tests que fallan:**
  - `open_next_previous_stay_in_list` (no pasa del primero ni del último);
  - `panel_closes_when_task_vanishes` (otro `StrataStore.openAsAgent` la borra tras archivarla);
  - `full_screen_toggle_keeps_task`.
- [ ] **Step 2:** `./scripts/test-app.sh` → FALLA.
- [ ] **Step 3: Implementar** el modelo y la vista según el diseño (§ Panel de tarea):
  - ancho 420 pt, deslizándose desde la derecha con `Motion` y sombra;
  - cabecera: Detalles | Historial, ⌘↩, menú ⋯ (Fijar, Archivar, Mover a otro proyecto…), cerrar con Esc;
  - Detalles en el orden del diseño;
  - selectores con creación en línea de etiquetas y personas;
  - ↑/↓ solo con el foco fuera de los campos de texto;
  - en modo solo lectura, "Restaurar" y "Eliminar definitivamente" (con confirmación);
  - pantalla completa: los detalles al centro y el historial en una columna fija.
- [ ] **Step 4:** catálogo `missing []`; `./scripts/test-app.sh` → PASA.
- [ ] **Step 5: Comprobar en la app:**
  - abrir desde el tablero con clic y con ↩;
  - editar cada propiedad y deshacer con ⌘Z;
  - checklist y dependencias;
  - Historial (con un cambio hecho por MCP, marcado como del agente);
  - ↑/↓, ⌘↩ y Esc;
  - mover a otro proyecto y a General.
- [ ] **Step 6: Commit** `feat(macos): panel de tarea`

### Task 9: Backlog, Fijadas y Archivados

**Archivos:**
- Crear: `apps/macos/Sources/StrataKit/BacklogModel.swift`, `apps/macos/Sources/StrataUI/TaskListViews.swift` (Backlog, Fijadas, fila con chip de fase)
- Modificar: `GeneralSpace.swift`, `ArchivedView.swift` (sección de tareas archivadas con filtro por proyecto y "Restaurar"; clic abre el panel de solo lectura), `AppModel.swift` (si hace falta exponer el nombre de colección por proyecto)
- Test: `apps/macos/Tests/StrataKitTests/BacklogModelTests.swift`

**Interfaces:**
- Consume: Tasks 3, 5 (fila y chip reutilizan `TaskCard` o sus piezas) y 8 (`TaskPanelModel.open`).
- Produce:
  - `enum BacklogGrouping: String, Codable { collection, dueDate, priority }`
  - `struct BacklogGroup: Identifiable { id: String; title: String; tasks: [TaskRecord] }`
  - `@MainActor @Observable final class BacklogModel { init(app: AppModel, pinnedOnly: Bool) }`, con `grouping: BacklogGrouping`, `groups: [BacklogGroup]` y `setPhase(_ taskId: String, phaseId: String)` (con la misma gestión de reglas que el tablero).

- [ ] **Step 1: Tests que fallan:**
  - `groups_by_collection_then_project_with_no_project_last` (grupo "No project" al final; título "Colección › Proyecto");
  - `groups_by_due_date` (Vencidas, Esta semana, Más adelante, Sin fecha);
  - `groups_by_priority` (Urgente → Ninguna);
  - `pinned_only_lists_pinned_everywhere`;
  - `phase_chip_change_respects_rules`.
- [ ] **Step 2:** `./scripts/test-app.sh` → FALLA.
- [ ] **Step 3:** Implementar el modelo y las vistas. La agrupación elegida se guarda por sesión, en la Task 10.
- [ ] **Step 4:** catálogo `missing []`; `./scripts/test-app.sh` → PASA.
- [ ] **Step 5: Comprobar en la app:** las tres agrupaciones; el chip de fase; Fijadas; las tareas archivadas con su filtro, Restaurar, y el panel de solo lectura con Eliminar definitivamente.
- [ ] **Step 6: Commit** `feat(macos): backlog, fijadas y archivados`

### Task 10: Resumen de Home con tareas y volver a la tarea abierta

**Archivos:**
- Modificar: `apps/macos/Sources/StrataUI/ProjectSummaryCard.swift`, `apps/macos/Sources/StrataKit/Session.swift`, `MainWindow.swift`
- Tests: `apps/macos/Tests/StrataKitTests/SessionTests.swift`, `ProjectHeaderModelTests.swift` (o un test nuevo del orden)

**Interfaces:**
- Consume: Tasks 3, 8 y 9.
- Produce:
  - `Session.openTask: OpenTaskSession?`, con `struct OpenTaskSession: Codable, Equatable { id: String; fullScreen: Bool }`, decodificado sin romper sesiones viejas.
  - `Session.backlogGrouping: BacklogGrouping`.
  - `static func openTasks(_ tasks: [TaskRecord], phases: [PhaseRecord], limit: Int = 10) -> [TaskRecord]` en `ProjectHeaderModel`: las abiertas (fase no `done`), ordenadas como "Siguiente tarea" de la v1 §6 (primero las que tienen fin, por fecha; luego por prioridad y orden).

- [ ] **Step 1: Tests que fallan:**
  - `open_tasks_follow_next_task_order` (y respeta el límite de 10);
  - `session_round_trips_open_task`;
  - `old_session_without_open_task_decodes`;
  - `restore_drops_open_task_of_archived_project`;
  - `restore_drops_missing_task`.
- [ ] **Step 2:** `./scripts/test-app.sh` → FALLA.
- [ ] **Step 3:** Implementar:
  - el resumen lista hasta 10 tareas con "See all", que abre el espacio;
  - un clic en una tarea abre el panel sin salir de Home;
  - la sesión guarda y restaura la tarea abierta y la agrupación del Backlog.
- [ ] **Step 4:** catálogo `missing []`; `./scripts/test-app.sh` → PASA.
- [ ] **Step 5: Comprobar en la app:** cerrar con una tarea abierta en pantalla completa y volver a abrir: aparece igual; el resumen de Home muestra las tareas.
- [ ] **Step 6: Commit** `feat(macos): tareas en el resumen de Home y en la sesión`

### Task 11: Revisión

- [ ] **Step 1:** `cargo test --workspace` y `./scripts/test-app.sh` tres veces seguidas → todo PASA.
- [ ] **Step 2: Pendiente 4 del diseño:** arrastrar un proyecto del árbol a otra colección. Si no funciona por el gesto de la sidebar (`highPriorityGesture` en `SidebarRail`), arreglarlo con un test o una comprobación a mano anotada.
- [ ] **Step 3: Rendimiento:** con 10.000 tareas sembradas, cambiar de vista entre Tablero y Backlog se siente inmediato (< 100 ms) y mover una tarjeta responde al instante. Si no, perfilar y ajustar antes de seguir.
- [ ] **Step 4: Recorrido completo en la app**, en es y en, en tema claro y oscuro, con un cambio por MCP a mitad.
- [ ] **Step 5:** No subir nada.

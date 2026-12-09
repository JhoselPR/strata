# Kanstra · Plan 1: núcleo en Rust (`kanstra-core`)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Construir la librería Rust que contiene todo el dominio de Kanstra (datos, fases, reglas, dependencias, historial y deshacer, búsqueda, recordatorios, backups, export/import), probada de punta a punta sin interfaz.

**Architecture:** Un crate de librería `kanstra-core` sobre SQLite (rusqlite, modo WAL). Toda escritura pasa por `Store::write`, que abre una transacción y registra cada cambio como evento (base del historial, del deshacer y de la futura sincronización). La app de macOS (planes 3–5) y `kanstra-mcp` (plan 2) solo consumen esta API.

**Tech Stack:** Rust stable (2021 edition), rusqlite (`bundled`, que incluye FTS5), uuid (`v7`, `serde`), serde, serde_json, chrono, thiserror, zip; tempfile solo para tests.

**Spec:** `docs/specs/2026-12-09-kanstra-design.md`

## Serie de planes

El diseño cubre varios subsistemas que se construyen y prueban por separado. Cada uno produce software funcional:

1. **Este plan:** el núcleo Rust.
2. **Servidor MCP** (`kanstra-mcp`, stdio) sobre el núcleo.
3. **App macOS, base:** enlaces UniFFI, ventana, los tres estados de la sidebar, selector de espacios y gestos, espacio General y árbol de colecciones, personalización visual, volver donde lo dejaste, ajustes.
4. **App macOS, tareas:** tablero, edición de fases y reglas, panel de tarea y pantalla completa, command bar, atajos.
5. **App macOS, el resto:** calendario semanal, notas y contexto (editor markdown), recordatorios (notificaciones), backups y export/import desde la interfaz.

Los planes 2 a 5 se escriben cuando termine el anterior, con la API real ya construida.

## Global Constraints

- Ningún crate con acceso a red. Todo es local.
- Todos los IDs son UUIDv7 (`Id`). Nunca se usa un entero autoincremental como identidad.
- SQLite con `journal_mode=WAL`, `foreign_keys=ON`, `busy_timeout=5000` y `synchronous=NORMAL`.
- Toda mutación pasa por `Store::write` y queda como evento con `origin` (`User` o `Mcp`).
- Fases por defecto, en este orden: `Por hacer` (#9CA3AF), `En curso` (#3B82F6) y `Hecho` (#22C55E, `done = true`). Se usan para cada proyecto nuevo y para el espacio General.
- Clave de proyecto: de 2 a 4 letras A–Z, se guarda en mayúsculas, es única y `GEN` está reservada para el espacio General.
- La semana empieza en lunes.
- Recordatorios: hora global por defecto 9 y recordatorio por defecto el día de fin (`DaysBefore(0)`).
- Backups: se conservan los 30 más recientes, más el último de cada una de las 12 semanas ISO más recientes.
- Formato de export: `{"format":"kanstra","version":1,…}`.
- Comparar nombres (etiquetas, fases, búsqueda) siempre sin distinguir mayúsculas ni acentos.

## Review Focus

1. **La app y el MCP escriben a la vez:** nunca debe aparecer "database is locked". *(Task 18: `concurrent_writers_do_not_fail`)*
2. **Acentos y mayúsculas:** "revision" encuentra "Revisión", y `#Diseño` coincide con la etiqueta "diseño". *(Task 8: `labels_mapped_by_name_ignoring_case_and_accents`; Task 12: `search_ignores_accents`; Task 15: `phase_prefix_matches_without_accents`)*
3. **Deshacer algo que otro cambió después:** se rechaza, no se pisa. *(Task 10: `undo_conflicts_when_other_origin_changed_field`)*
4. **Restaurar o importar un archivo corrupto o de una versión más nueva:** se rechaza sin tocar nada. *(Task 16: `restore_rejects_newer_schema`; Task 17: `import_rejects_newer_version_and_writes_nothing`)*
5. **Eliminar o archivar algo que está referenciado** (una fase usada en reglas, una persona asignada, una tarea de la que otras dependen): no quedan referencias colgando. *(Task 6: `deleting_phase_removes_it_from_only_from`; Task 7: `delete_person_unassigns_and_converts_dependencies`; Task 9: `delete_task_converts_dependents_to_external`)*

---

## Estructura de archivos

```
Cargo.toml                         # workspace
crates/kanstra-core/
  Cargo.toml
  migrations/NNNN_*.sql            # una por task que añade tablas
  src/lib.rs                       # re-exports públicos
  src/error.rs                     # Error, Result
  src/id.rs                        # Id (UUIDv7)
  src/db.rs                        # Store::open, migraciones, settings, ui_state, data_version
  src/write.rs                     # Store::write, Tx, Row, eventos
  src/history.rs                   # Event, history()
  src/undo.rs                      # undo/redo
  src/text.rs                      # normalize(): minúsculas y sin acentos
  src/model/{collection,project,phase,task,label,person,checklist,dependency,note,theme}.rs
  src/rules.rs                     # PhaseRules, Violation, evaluación
  src/queries.rs                   # list_tasks, project_summary, calendar_week, unscheduled
  src/search.rs                    # FTS5
  src/reminders.rs
  src/quick_add.rs
  src/backup.rs
  src/export.rs
  tests/*.rs                       # un archivo de tests de integración por task
```

---

### Task 1: Workspace, `Store::open`, `Id` y migraciones

**Files:**
- Create: `Cargo.toml`, `.gitignore` (`target/`, `.superpowers/`), `crates/kanstra-core/Cargo.toml`, `src/lib.rs`, `src/error.rs`, `src/id.rs`, `src/db.rs`, `migrations/0001_meta.sql`
- Test: `crates/kanstra-core/tests/t01_open.rs`

**Interfaces:**
- Produces:
  - `Id`: newtype de `uuid::Uuid` con `Id::new()` (v7), `Display`/`FromStr` (con guiones), `Serialize`/`Deserialize` como string, y `Ord`.
  - `enum Origin { User, Mcp }`.
  - `Store::open(data_dir: &Path, origin: Origin) -> Result<Store>`.
  - `Store::schema_version(&self) -> Result<u32>`.
  - `get_setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>>` y `set_setting<T: Serialize>(&mut self, key: &str, v: &T) -> Result<()>`.
  - `get_ui_state(&self, key: &str) -> Result<Option<String>>` y `set_ui_state(&mut self, key: &str, json: &str) -> Result<()>`.
  - `Store::data_dir(&self) -> &Path`.
  - `enum Error` (thiserror) con las variantes: `NotFound { kind: &'static str, id: String }`, `Validation(String)`, `InvalidKey(String)`, `DuplicateKey(String)`, `RuleViolation(Vec<Violation>)` (el tipo lo define la Task 6; hasta entonces es un placeholder `Vec<String>`), `DependencyCycle`, `HasDependents(Vec<Id>)`, `CollectionNotEmpty`, `NotArchived`, `Archived`, `UndoConflict`, `UnsupportedFormat(u32)`, `Db(#[from] rusqlite::Error)`, `Io(#[from] std::io::Error)`, `Json(#[from] serde_json::Error)`, `Zip(String)`.
  - `type Result<T> = std::result::Result<T, Error>`.

- [ ] **Step 0: Preparar el entorno.** `cargo` no está instalado en esta Mac: pedir confirmación al usuario e instalar rustup (`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y`). Ejecutar `git init` en la raíz del repositorio, la carpeta que contiene `docs/`. Añadir dependencias con `cargo add` (sin fijar versiones a mano).

- [ ] **Step 1: Escribir los tests que fallan**

```rust
#[test] fn open_creates_db_in_wal_mode() // journal_mode == "wal"; data_dir/kanstra.db existe
#[test] fn reopen_is_idempotent()        // abrir dos veces → schema_version() igual, sin error
#[test] fn ids_are_time_ordered()        // 1000 × Id::new() ya vienen ordenados
#[test] fn id_roundtrips_through_string()
#[test] fn settings_roundtrip()          // set_setting("x", &5u8) → get_setting::<u8>("x") == Some(5); clave ausente → None
#[test] fn ui_state_roundtrip()
```

- [ ] **Step 2: Ejecutar** `cargo test -p kanstra-core --test t01_open`. Esperado: FAIL (no compila).
- [ ] **Step 3: Implementar.**
  - Las migraciones son una lista `MIGRATIONS: &[&str]` hecha con `include_str!`, aplicadas en orden según `PRAGMA user_version`.
  - `0001_meta.sql` crea `settings(key TEXT PRIMARY KEY, value TEXT NOT NULL)` y `ui_state(key TEXT PRIMARY KEY, value TEXT NOT NULL)`.
  - `open` crea `data_dir` y `data_dir/attachments/` si no existen.
- [ ] **Step 4: Ejecutar** los tests. Esperado: PASS.
- [ ] **Step 5: Commit** `feat(core): store, ids y migraciones` (incluye `docs/`).

---

### Task 2: Registro de eventos, `Store::write` y colecciones

**Files:**
- Create: `src/write.rs`, `src/history.rs`, `src/text.rs`, `src/model/collection.rs`, `migrations/0002_events_collections.sql`
- Test: `tests/t02_collections.rs`

**Interfaces:**
- Produces:
  - `trait Row: Serialize + DeserializeOwned` con `const TABLE: &'static str`, `const JSON_COLUMNS: &'static [&'static str]` y `fn id(&self) -> Id`. Las columnas SQL llevan los mismos nombres que los campos serde.
  - `Store::write<T>(&mut self, label: &str, f: impl FnOnce(&mut Tx) -> Result<T>) -> Result<T>`: una transacción y un `group_id` nuevo.
  - `Tx` tiene estos métodos:
    - `insert<R: Row>(&mut self, r: &R)`: evento con `field = "*"`, `old = null` y `new` = la fila.
    - `update<R: Row>(&mut self, id: Id, field: &str, new: serde_json::Value)`: solo con campos que existen en `R`; si `old == new`, no hace nada.
    - `delete<R: Row>(&mut self, id: Id)`: evento con `old` = la fila completa.
    - `get<R: Row>(&self, id: Id) -> Result<R>`.
    - `query<R: Row>(&self, where_sql: &str, params: &[&dyn rusqlite::ToSql]) -> Result<Vec<R>>`.
    - `record(&mut self, table: &str, id: Id, field: &str, old: Value, new: Value)`: para eventos que no son de fila, como `rule_override`.
  - `struct Event { id, group_id: Id, at: DateTime<Utc>, origin: Origin, table: String, entity_id: Id, field: String, old: Option<Value>, new: Option<Value> }`.
  - `Store::history(&self, entity_id: Id) -> Result<Vec<Event>>`: lo más reciente primero.
  - `text::normalize(&str) -> String`: minúsculas, sin diacríticos (descomposición NFD y quitar las marcas) y con `trim`.
  - `Collection { id, name, symbol: String, color: String, sort: f64, created_at: DateTime<Utc> }`.
  - `NewCollection { name, symbol, color }` y `CollectionPatch { name: Option<String>, symbol: Option<String>, color: Option<String> }`.
  - `create_collection(NewCollection) -> Result<Collection>`, `update_collection(Id, CollectionPatch) -> Result<Collection>`, `list_collections() -> Result<Vec<Collection>>` (ordenadas por `sort`) y `reorder_collection(Id, index: usize) -> Result<()>`.
  - Validación de colores: `#RRGGBB`. Los nombres no pueden quedar vacíos tras `trim`; si lo están, `Error::Validation`.
- Tablas:
  - `events(id, group_id, at, origin, table_name, entity_id, field, old, new)`, con índice en `(entity_id)` y en `(group_id)`.
  - `undo_groups(group_id PRIMARY KEY, seq INTEGER, origin, at, label, undone INTEGER DEFAULT 0, undo_of TEXT NULL)`.
  - `collections`.
- Los valores `sort` de todas las entidades ordenables son `f64`. Insertar entre dos usa el punto medio; al final, `max + 1.0`.

- [ ] **Step 1: Tests**

```rust
#[test] fn create_collection_records_created_event() // history(id).len()==1, field=="*", old==None, origin==User
#[test] fn update_records_old_and_new()              // rename "Trabajo"→"Work": old==json!("Trabajo")
#[test] fn noop_update_records_nothing()
#[test] fn mcp_origin_is_recorded()                  // Store abierto con Origin::Mcp
#[test] fn rejects_empty_name_and_bad_color()        // "  " y "red" → Error::Validation
#[test] fn failed_write_is_atomic()                  // write que hace insert y luego devuelve Err → 0 colecciones, 0 eventos
#[test] fn normalize_strips_accents_and_case()       // normalize(" Revisión ") == "revision"
```

- [ ] **Step 2:** Ejecutar `cargo test -p kanstra-core --test t02_collections`. Esperado: FAIL.
- [ ] **Step 3:** Implementar. `Tx` genérico: serializar `R` a un objeto JSON y armar el `INSERT`/`UPDATE` con esas claves. Las `JSON_COLUMNS` se guardan como texto JSON y se parsean al leer.
- [ ] **Step 4:** Ejecutar los tests. Esperado: PASS.
- [ ] **Step 5:** Commit `feat(core): event log y colecciones`.

---

### Task 3: Proyectos, ámbitos y fases por defecto

**Files:**
- Create: `src/model/project.rs`, `src/model/phase.rs`, `migrations/0003_projects_phases.sql`
- Test: `tests/t03_projects.rs`

**Interfaces:**
- Consumes: `Store::write` y `Tx` (Task 2).
- Produces:
  - `enum Scope { General, Project(Id) }`. Se guarda como texto: `"general"` o el id del proyecto.
  - `Project { id, collection_id: Id, name, key: String, symbol, sort: f64, pinned: bool, archived_at: Option<DateTime<Utc>>, description_md: String, links: Vec<Link>, facts: Vec<Fact>, theme: Option<Theme>, next_number: u32, created_at }`.
  - `Link { title, url }` y `Fact { key, value }`. El tipo `Theme` se define en la Task 13; hasta entonces el campo es `Option<serde_json::Value>`.
  - `NewProject { collection_id, name, key, symbol }`.
  - `ProjectPatch { name, symbol, description_md, links, facts }`, todos `Option`.
  - Métodos de proyectos:
    - `create_project(NewProject) -> Result<Project>`: crea también las 3 fases por defecto.
    - `update_project(Id, ProjectPatch)`.
    - `project(Id)`.
    - `set_project_pinned(Id, bool)`.
    - `move_project_to_collection(Id, collection_id: Id)`.
    - `list_projects(include_archived: bool) -> Result<Vec<Project>>`: primero los fijados y luego por `sort`.
  - `Phase { id, scope: Scope, name, color, sort: f64, done: bool, hidden: bool, rules: PhaseRules }`. `PhaseRules` se define en la Task 6; hasta entonces es `serde_json::Value` con `{}` por defecto.
  - `phases(scope: Scope) -> Result<Vec<Phase>>`: por `sort`.
  - `Store::open` siembra las fases de General si no existen. Es dato del sistema, sin eventos.
  - El contador de General vive en el setting `general_next_number`.

- [ ] **Step 1: Tests**

```rust
#[test] fn create_project_has_default_phases_in_order() // ["Por hacer","En curso","Hecho"], done [f,f,t]
#[test] fn general_scope_has_default_phases_on_open()
#[test] fn key_is_uppercased_and_validated()            // "cx"→"CX"; "C","ABCDE","C1","GEN" → InvalidKey
#[test] fn duplicate_key_rejected()                     // "CX" y luego "cx" → DuplicateKey
#[test] fn pinned_projects_list_first()
#[test] fn move_project_to_collection_records_event()
#[test] fn context_fields_roundtrip()                   // links y facts sobreviven a reabrir
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t03_projects`: primero FAIL, implementar y luego PASS.
- [ ] **Step 5:** Commit `feat(core): proyectos y fases por defecto`.

---

### Task 4: Tareas, etiquetas y personas

**Files:**
- Create: `src/model/task.rs`, `src/model/label.rs`, `src/model/person.rs`, `migrations/0004_tasks.sql`
- Test: `tests/t04_tasks.rs`

**Interfaces:**
- Produces:
  - `enum Priority { None = 0, Low = 1, Medium = 2, High = 3, Urgent = 4 }`.
  - `Task { id, scope: Scope, number: u32, title, description_md, phase_id: Id, sort: f64, priority: Priority, label_ids: Vec<Id>, assignee_id: Option<Id>, start_date: Option<NaiveDate>, due_date: Option<NaiveDate>, pinned: bool, archived_at: Option<DateTime<Utc>>, reminder: ReminderSetting, snoozed_until: Option<NaiveDateTime>, created_at, updated_at }`. `ReminderSetting` se define en la Task 14; hasta entonces es `serde_json::Value` con `"Default"`.
  - `NewTask { scope, title, phase_id: Option<Id>, priority, label_ids, assignee_id, start_date, due_date }`, con `Default`.
  - `TaskPatch { title, description_md, priority, label_ids, assignee_id: Option<Option<Id>>, start_date: Option<Option<NaiveDate>>, due_date: Option<Option<NaiveDate>>, pinned }`.
  - Métodos de tareas:
    - `create_task(NewTask) -> Result<Task>`: va a la primera fase si no se indica y al final de la columna.
    - `update_task(Id, TaskPatch) -> Result<Task>`.
    - `task(Id)`.
    - `display_id(&Task) -> Result<String>`: por ejemplo `"CX-14"` o `"GEN-3"`.
    - `task_by_display_id(&str) -> Result<Task>`: sin distinguir mayúsculas.
  - `MoveTo { phase_id: Id, before: Option<Id> }` y `move_task(Id, MoveTo, force: bool) -> Result<Task>`. Las reglas llegan en la Task 6; aquí `force` todavía no tiene efecto.
  - `Label { id, scope, name, color }`: `create_label(scope, name, color)`, `update_label(Id, name: Option, color: Option)` y `list_labels(scope)`.
  - `Person { id, name, color }`: `create_person(name, color)`, `update_person(...)` y `list_people()`.
  - Validaciones, todas con `Error::Validation`:
    - `start_date <= due_date`.
    - Las etiquetas pertenecen al ámbito de la tarea.
    - La fase pertenece al ámbito de la tarea.
    - El título no puede quedar vacío.
  - Mutar una tarea de un proyecto archivado devuelve `Error::Archived` (lo prueba la Task 9).

- [ ] **Step 1: Tests**

```rust
#[test] fn task_numbers_increment_per_scope()   // CX-1, CX-2; GEN-1 independiente
#[test] fn new_task_defaults_to_first_phase_end_of_column()
#[test] fn move_task_before_other_reorders()    // orden [a,b,c], mover c antes de a → [c,a,b]
#[test] fn move_task_to_other_phase_appends()
#[test] fn rejects_start_after_due()
#[test] fn rejects_label_from_other_scope()
#[test] fn task_by_display_id_is_case_insensitive() // "cx-2"
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t04_tasks`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): tareas, etiquetas y personas`.

---

### Task 5: Edición de fases

**Files:**
- Modify: `src/model/phase.rs`
- Test: `tests/t05_phases.rs`

**Interfaces:**
- Produces:
  - `create_phase(scope, name, color) -> Result<Phase>`: se añade al final.
  - `PhasePatch { name, color, done, hidden }` y `update_phase(Id, PhasePatch)`.
  - `reorder_phase(Id, index: usize)`.
  - `delete_phase(Id, move_tasks_to: Id) -> Result<()>`: el destino tiene que ser del mismo ámbito y distinto de la fase que se elimina. No se puede eliminar la última fase de un ámbito (`Error::Validation`). Las tareas, archivadas incluidas, pasan al final del destino.

- [ ] **Step 1: Tests**

```rust
#[test] fn delete_phase_moves_tasks_to_target()
#[test] fn cannot_delete_last_phase()
#[test] fn delete_phase_rejects_target_in_other_scope()
#[test] fn reorder_phase_changes_order()
#[test] fn rename_phase_records_event()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t05_phases`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): edición de fases`.

---

### Task 6: Reglas por fase

**Files:**
- Create: `src/rules.rs`
- Modify: `src/model/phase.rs`, `src/model/task.rs` (`move_task`)
- Test: `tests/t06_rules.rs`

**Interfaces:**
- Produces:
  - `PhaseRules { only_from: Vec<Id>, wip_limit: Option<u32>, required: Vec<RequiredField>, block_pending_deps: bool }`, con `Default` vacío.
  - `enum RequiredField { Assignee, StartDate, DueDate }`.
  - `enum Violation { OnlyFrom { allowed: Vec<String> }, WipLimit { limit: u32 }, MissingField(RequiredField), PendingDependencies(u32) }`. `allowed` contiene nombres de fase.
  - `set_phase_rules(Id, PhaseRules)`.
- Comportamiento de `move_task`:
  - Cuando la fase cambia, evalúa las reglas de la fase destino.
  - Si hay violaciones y `!force`, devuelve `Err(RuleViolation(v))` sin cambiar nada.
  - Si `force`, mueve la tarea y además registra `record("tasks", id, "rule_override", null, json!(v))`.
  - Reordenar dentro de la misma fase no evalúa reglas.
  - El límite WIP cuenta las tareas no archivadas de la fase destino, sin contar la que se mueve.
  - `PendingDependencies` se implementa en la Task 7.
- `delete_phase` quita la fase eliminada de `only_from` en todas las fases del ámbito.

- [ ] **Step 1: Tests**

```rust
#[test] fn only_from_blocks_then_force_moves_and_records_override()
#[test] fn wip_limit_counts_other_tasks_only()
#[test] fn required_due_date_blocks_without_date()
#[test] fn reorder_within_phase_ignores_rules()
#[test] fn deleting_phase_removes_it_from_only_from()
#[test] fn no_rules_means_free_movement()        // cualquier fase → cualquier fase
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t06_rules`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): reglas opcionales por fase`.

---

### Task 7: Checklist y dependencias

**Files:**
- Create: `src/model/checklist.rs`, `src/model/dependency.rs`, `migrations/0007_checklist_deps.sql`
- Modify: `src/rules.rs` (`PendingDependencies`) y `src/model/person.rs` (`delete_person`)
- Test: `tests/t07_dependencies.rs`

**Interfaces:**
- Produces:
  - `ChecklistItem { id, task_id, text, done, sort }`, con estos métodos:
    - `add_checklist_item(task_id, text) -> Result<ChecklistItem>`.
    - `set_checklist_done(Id, bool)`.
    - `update_checklist_text(Id, text)`.
    - `remove_checklist_item(Id)`.
    - `reorder_checklist_item(Id, index)`.
    - `checklist(task_id)`.
  - `enum NewDependency { Person { person_id: Id, note: String }, External { text: String }, Task { task_id: Id } }`.
  - `Dependency { id, task_id, kind: DependencyKind, person_id: Option<Id>, note: String, text: Option<String>, target_task_id: Option<Id>, resolved_manual: bool, sort }`.
  - `DependencyView { dep: Dependency, resolved: bool, label: String }`. En una dependencia de tarea, `resolved` es `true` si la tarea destino está en una fase `done`; se calcula al leer y nunca se guarda. `label` es el nombre de la persona, el texto o `"CX-3 Título"`.
  - Métodos de dependencias:
    - `add_dependency(task_id, NewDependency) -> Result<Dependency>`.
    - `set_dependency_resolved(Id, bool)`: en las de tipo Task devuelve `Validation`.
    - `remove_dependency(Id)`.
    - `dependencies(task_id) -> Result<Vec<DependencyView>>`.
    - `pending_dependency_count(task_id) -> Result<u32>`.
  - Restricciones de las dependencias de tarea: mismo ámbito, nada de dependencias consigo misma y nada de ciclos (DFS sobre las aristas de tipo Task). Un ciclo devuelve `Error::DependencyCycle`.
  - `delete_person(Id)`: desasigna sus tareas y convierte sus dependencias de tipo Person en External, con `text = "{nombre}: {nota}"`.

- [ ] **Step 1: Tests**

```rust
#[test] fn task_dependency_resolves_when_target_done_and_reopens_when_moved_back()
#[test] fn direct_and_indirect_cycles_rejected()   // A→B + B→A; A→B→C + C→A
#[test] fn self_dependency_rejected()
#[test] fn cross_scope_task_dependency_rejected()
#[test] fn person_dependency_resolved_manually()
#[test] fn block_pending_deps_rule_reports_count()  // Violation::PendingDependencies(2)
#[test] fn delete_person_unassigns_and_converts_dependencies()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t07_dependencies`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): checklist y dependencias`.

---

### Task 8: Mover una tarea a otro ámbito

**Files:**
- Modify: `src/model/task.rs`
- Test: `tests/t08_move_scope.rs`

**Interfaces:**
- Produces: `move_task_to_scope(Id, target: Scope, phase_id: Option<Id>) -> Result<Task>`, que funciona así:
  - La tarea recibe un número nuevo en el destino y entra en la primera fase si no se indica otra.
  - Las etiquetas se conservan si en el destino existe una cuyo nombre coincide con `normalize`; las demás se descartan.
  - Las dependencias de tipo Task en las dos direcciones (las de esta tarea y las que otras tienen sobre ella) se convierten en External con `text = "{display_id_anterior} {título}"`.
  - Todo ocurre en un solo `write`.

- [ ] **Step 1: Tests**

```rust
#[test] fn labels_mapped_by_name_ignoring_case_and_accents() // "Diseño" ↔ "diseno"
#[test] fn unmatched_labels_dropped()
#[test] fn task_dependencies_become_external_both_directions()
#[test] fn gets_new_number_in_target_scope()
#[test] fn general_to_project_and_back()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t08_move_scope`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): mover tareas entre proyectos`.

---

### Task 9: Archivar, restaurar, borrar y eliminar colecciones

**Files:**
- Modify: `src/model/{project,task,collection}.rs`
- Test: `tests/t09_archive.rs`

**Interfaces:**
- Produces:
  - `archive_project(Id)` y `restore_project(Id)`. Cualquier mutación sobre un proyecto archivado o sus tareas devuelve `Error::Archived`.
  - `archive_task(Id, force: bool)`: si otras tareas no archivadas dependen de ella y `!force`, devuelve `Err(HasDependents(ids))`.
  - `restore_task(Id)`.
  - `delete_task_permanently(Id)`:
    - Si la tarea no está archivada, devuelve `Err(NotArchived)`.
    - Borra su checklist y sus dependencias.
    - Convierte en External las dependencias que otras tareas tenían sobre ella.
  - `delete_collection(Id, move_projects_to: Option<Id>)`: si tiene proyectos (archivados incluidos) y no se indica destino, devuelve `Err(CollectionNotEmpty)`.
  - `Archived { projects: Vec<Project>, tasks: Vec<Task> }` y `list_archived(project: Option<Id>) -> Result<Archived>`.

- [ ] **Step 1: Tests**

```rust
#[test] fn archived_project_hidden_and_read_only()
#[test] fn archive_task_with_dependents_requires_force()
#[test] fn delete_requires_archived()
#[test] fn delete_task_converts_dependents_to_external()
#[test] fn delete_nonempty_collection_requires_target()
#[test] fn list_archived_filters_by_project()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t09_archive`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): archivo y borrado`.

---

### Task 10: Deshacer y rehacer

**Files:**
- Create: `src/undo.rs`
- Test: `tests/t10_undo.rs`

**Interfaces:**
- Produces: `undo(&mut self) -> Result<Option<String>>` y `redo(&mut self) -> Result<Option<String>>`. Ambos devuelven el `label` del grupo, o `None` si no hay nada.
- Reglas:
  - Solo se deshacen grupos con `origin == User` que no sean ellos mismos un deshacer. Un `Store` con `Origin::Mcp` siempre devuelve `None`.
  - Para deshacer se aplican los eventos del grupo en orden inverso:
    - si `field == "*"`, se inserta o se borra la fila completa según `old` y `new`;
    - si no, se pone `old` en ese campo.
  - El deshacer se hace dentro de un `write` nuevo con `undo_of = group_id`, y marca el grupo original como `undone`.
  - **Conflicto:** antes de aplicar, cada campo afectado debe tener todavía el valor `new` del evento. Si alguno no lo tiene, devuelve `Err(UndoConflict)` y no cambia nada.
  - Rehacer reaplica el último grupo deshecho. Cualquier acción nueva del usuario vacía la pila de rehacer.
  - Como todo está en la base de datos, deshacer sobrevive a cerrar y reabrir.

- [ ] **Step 1: Tests**

```rust
#[test] fn undo_title_change()
#[test] fn undo_create_removes_task()
#[test] fn undo_permanent_delete_restores_task_and_checklist()
#[test] fn redo_reapplies_and_new_action_clears_redo()
#[test] fn undo_survives_reopen()
#[test] fn undo_conflicts_when_other_origin_changed_field() // Store User y Store Mcp sobre el mismo dir
#[test] fn mcp_store_cannot_undo()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t10_undo`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): deshacer y rehacer persistentes`.

---

### Task 11: Consultas: filtros, resumen y calendario

**Files:**
- Create: `src/queries.rs`
- Test: `tests/t11_queries.rs`

**Interfaces:**
- Produces:
  - `TaskQuery { scope: Option<Scope>, phase_id: Option<Id>, label_names: Vec<String>, assignee_id: Option<Id>, this_week_of: Option<NaiveDate>, pinned_only: bool, include_archived: bool }`, con `Default`. `scope: None` significa todos los proyectos no archivados más General. Las etiquetas se comparan por `normalize`.
  - `list_tasks(&TaskQuery) -> Result<Vec<Task>>`: ordenadas por fase y luego por `sort`.
  - **"Esta semana"** (semana de lunes a domingo que contiene la fecha): incluye las tareas cuyo rango `[start_date ?? due_date, due_date ?? start_date]` toca esa semana, más las vencidas (`due_date < lunes`) que están en una fase no terminada.
  - `ProjectSummary { open: u32, due_this_week: u32, next_task: Option<Id>, done: u32, total: u32 }` y `project_summary(scope, today) -> Result<ProjectSummary>`:
    - `total` cuenta las no archivadas y `done` las que están en fases terminadas.
    - `next_task` es la abierta con `due_date` mínima. Si ninguna tiene fecha, la de mayor prioridad, y a igual prioridad la de menor `sort`.
  - `CalendarItem { task_id, title, from: NaiveDate, to: NaiveDate, done: bool, scope: Scope }` y `calendar_week(scope: Option<Scope>, any_day: NaiveDate) -> Result<Vec<CalendarItem>>`:
    - Con inicio y fin, la tarea es una barra de inicio a fin. Solo con fin, o solo con inicio, ocupa un único día.
    - Solo incluye las que tocan la semana y no están archivadas.
  - `unscheduled(scope: Option<Scope>) -> Result<Vec<Task>>`: tareas sin fechas, no archivadas y en fases no terminadas.

- [ ] **Step 1: Tests**

```rust
#[test] fn week_starts_monday()                   // any_day 2026-12-13 (dom) → semana 7–13 dic
#[test] fn week_across_year_boundary()            // 2026-12-31 → 28 dic – 3 ene
#[test] fn range_task_is_bar_and_single_dates_are_one_day()
#[test] fn this_week_includes_overdue_open_not_overdue_done()
#[test] fn summary_next_task_prefers_due_then_priority()
#[test] fn filter_by_label_name_across_projects()
#[test] #[ignore] fn perf_10k_tasks()             // 100 proyectos × 100 tareas; list_tasks(scope) y calendar_week < 50 ms en release
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t11_queries`: primero FAIL y luego PASS. Además, `cargo test --release -p kanstra-core --test t11_queries -- --ignored` debe pasar.
- [ ] **Step 5:** Commit `feat(core): consultas, resumen y calendario`.

---

### Task 12: Búsqueda (FTS5)

**Files:**
- Create: `src/search.rs`, `migrations/0012_search.sql`
- Modify: `src/write.rs`: se añade al trait `Row` el método opcional `fn search_doc(&self) -> Option<SearchDoc>`, y `Tx` reindexa en `insert`, `update` y `delete`.
- Test: `tests/t12_search.rs`

**Interfaces:**
- Produces:
  - `enum SearchKind { Task, Project, Collection, Note }`.
  - `SearchHit { kind, id, title, snippet: String, archived: bool }`.
  - `search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>>`.
- Detalles:
  - Tabla virtual `search_index(kind UNINDEXED, entity_id UNINDEXED, title, body, tokenize = 'unicode61 remove_diacritics 2')`.
  - Cada término de la consulta se escapa entre comillas y se le añade `*` para buscar por prefijo.
  - Los resultados se ordenan con `bm25`, primero los no archivados.

- [ ] **Step 1: Tests**

```rust
#[test] fn partial_word_matches()        // "webh" → "Revisar webhook"
#[test] fn search_ignores_accents()      // "revision" → "Revisión del cliente"
#[test] fn fts_syntax_chars_do_not_error() // "\"foo* (bar" → Ok
#[test] fn update_reindexes_and_delete_removes()
#[test] fn finds_projects_collections_and_notes()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t12_search`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): búsqueda de texto completo`.

---

### Task 13: Notas, adjuntos y tema visual

**Files:**
- Create: `src/model/note.rs`, `src/model/theme.rs`, `migrations/0013_notes.sql`
- Test: `tests/t13_notes_theme.rs`

**Interfaces:**
- Produces:
  - `Note { id, scope, title, body_md, sort, created_at, updated_at }`, con estos métodos:
    - `create_note(scope, title) -> Result<Note>`.
    - `NotePatch { title, body_md }` y `update_note(Id, NotePatch)`.
    - `delete_note(Id)`: borrado permanente, pero se puede deshacer porque queda en eventos.
    - `list_notes(scope)`.
  - `extract_task_links(md: &str) -> Vec<String>`: encuentra `[[ABC-12]]` con la regex `\[\[([A-Za-z]{2,4}-\d+)\]\]`.
  - `import_attachment(&mut self, bytes: &[u8], ext: &str) -> Result<String>`: escribe `attachments/{Id}.{ext}` y devuelve esa ruta relativa. Las extensiones permitidas son png, jpg, jpeg, gif, webp y heic; cualquier otra da `Validation`.
  - `attachment_path(&self, rel: &str) -> Result<PathBuf>`: rechaza las rutas que escapen de `attachments/`.
  - `Theme { mode: ThemeMode, colors: Vec<String>, grain: f32, intensity: f32, background: Background }`, con `ThemeMode { Auto, Light, Dark }` y `Background { None, Color(String), Image(String) }`.
  - `set_theme(scope, Theme)` y `theme(scope) -> Result<Theme>`. El tema de General vive en el setting `theme.general`; el de un proyecto, en `projects.theme`.
  - Validación del tema: de 1 a 3 colores `#RRGGBB`, y `grain` e `intensity` dentro de `0.0..=1.0`. `Image` tiene que ser una ruta de adjunto existente.
  - Tema por defecto: `Auto`, `["#4A4E69"]`, grano 0.2, intensidad 0.5, sin fondo.

- [ ] **Step 1: Tests**

```rust
#[test] fn note_crud_records_history()
#[test] fn extract_task_links_finds_ids()      // "ver [[CX-14]] y [[gen-2]]" → ["CX-14","gen-2"]
#[test] fn attachment_saved_inside_data_dir()
#[test] fn attachment_rejects_bad_extension_and_path_traversal() // "exe"; "../x"
#[test] fn theme_validates_colors_and_ranges() // 0 o 4 colores; grain 1.5
#[test] fn default_theme_when_unset()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t13_notes_theme`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): notas, adjuntos y tema`.

---

### Task 14: Recordatorios y "marcar terminada"

**Files:**
- Create: `src/reminders.rs`
- Test: `tests/t14_reminders.rs`

**Interfaces:**
- Produces:
  - `enum ReminderSetting { Default, Off, DaysBefore(u8) }`: el campo `Task.reminder`, que se añade a `TaskPatch` como `reminder: Option<ReminderSetting>`.
  - Settings: `reminder_hour: u8` (por defecto 9) y `default_reminder: ReminderSetting` (por defecto `DaysBefore(0)`; no puede ser `Default`).
  - `snooze_reminder(task_id, until: NaiveDateTime)`. Cambiar `due_date` borra `snoozed_until`.
  - `ScheduledReminder { task_id, display_id, title, fire_at: NaiveDateTime }`.
  - `scheduled_reminders(&self, now: NaiveDateTime, limit: usize) -> Result<Vec<ScheduledReminder>>`:
    - Incluye las tareas con `due_date`, no archivadas, de un proyecto no archivado, en una fase no terminada y con un ajuste efectivo distinto de `Off`.
    - `fire_at = (due - n días) a las reminder_hour:00`, o `snoozed_until` si es posterior.
    - Solo devuelve `fire_at > now`, ordenadas de forma ascendente y hasta `limit`. La app usará 64, el máximo de notificaciones pendientes en macOS.
  - `complete_task(Id, force: bool) -> Result<Task>`: mueve la tarea a la primera fase `done` de su ámbito usando `move_task`, así que aplica las mismas reglas. Si el ámbito no tiene fase `done`, devuelve `Validation`.

- [ ] **Step 1: Tests**

```rust
#[test] fn default_reminder_fires_on_due_day_at_9()
#[test] fn days_before_and_off()
#[test] fn done_phase_and_archived_excluded()
#[test] fn snooze_moves_fire_time_and_due_change_clears_it()
#[test] fn respects_limit_and_order()
#[test] fn complete_task_moves_to_first_done_phase_with_rules()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t14_reminders`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): recordatorios`.

---

### Task 15: Sintaxis rápida de la command bar

**Files:**
- Create: `src/quick_add.rs`
- Test: `tests/t15_quick_add.rs`

**Interfaces:**
- Produces:
  - `QuickAdd { title: String, labels: Vec<String>, priority: Option<Priority>, assignee: Option<String>, due: Option<NaiveDate>, phase: Option<String> }`.
  - `parse_quick_add(input: &str, today: NaiveDate) -> QuickAdd`, función pura con estos tokens:
    - `#etiqueta`.
    - `!urgente`, `!alta`, `!media` o `!baja`.
    - `@persona`.
    - `>fase` o `>"fase con espacios"`.
    - `^hoy`, `^mañana`/`^manana`, `^lun … ^dom` (la próxima ocurrencia, y hoy cuenta si coincide), `^dd/mm` (este año, o el siguiente si ya pasó) y `^aaaa-mm-dd`.
    - Un token que no se reconoce se queda en el título. Los espacios del título se colapsan.
  - `ResolvedQuickAdd { task: NewTask, unresolved: Vec<String> }` y `resolve_quick_add(&mut self, scope: Scope, q: &QuickAdd) -> Result<ResolvedQuickAdd>`:
    - Las etiquetas se buscan por `normalize`, y las que no existen se crean en el ámbito.
    - La persona se busca por `normalize`; si no existe, va a `unresolved`.
    - La fase se busca por prefijo con `normalize`. Si hay varias coincidencias, se usa la primera por orden; si no hay ninguna, va a `unresolved`.

- [ ] **Step 1: Tests**

```rust
#[test] fn full_example()   // "Revisar webhook #bug !alta @ana ^vie >Revisión", today 2026-12-09 (mié)
                            // → title "Revisar webhook", labels ["bug"], High, "ana", due 2026-12-11, phase "Revisión"
#[test] fn weekday_today_counts()          // ^mie con today miércoles → today
#[test] fn past_day_month_rolls_to_next_year() // ^05/01 con today 2026-12-09 → 2027-01-05
#[test] fn quoted_phase_with_spaces()
#[test] fn lone_symbols_stay_in_title()     // "Precio # 3 !" → title intacto
#[test] fn phase_prefix_matches_without_accents() // >revis → "Revisión del cliente"
#[test] fn unknown_person_is_unresolved_and_labels_created()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t15_quick_add`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): sintaxis rápida`.

---

### Task 16: Backups diarios y restauración

**Files:**
- Create: `src/backup.rs`
- Test: `tests/t16_backup.rs`

**Interfaces:**
- Produces:
  - `run_backup_if_due(&mut self, dest: &Path, today: NaiveDate) -> Result<Option<PathBuf>>`:
    - Si ya existe `dest/kanstra-AAAA-MM-DD/`, devuelve `None`.
    - Si no, crea ese directorio con `VACUUM INTO 'kanstra.db'` más una copia de `attachments/`, y luego poda.
  - `prune_backups(dest: &Path, today: NaiveDate) -> Result<Vec<PathBuf>>`: devuelve lo borrado.
    - Se conservan los 30 backups más recientes, más el más reciente de cada una de las 12 semanas ISO más recientes que tengan backups.
    - Solo toca directorios cuyo nombre siga el patrón `kanstra-AAAA-MM-DD`.
  - `Store::restore_backup(backup_dir: &Path, data_dir: &Path) -> Result<()>`: función asociada que se llama con el `Store` cerrado.
    - Valida que el backup abre y que su `user_version` no es mayor que el actual; si lo es, devuelve `Err(UnsupportedFormat(v))` sin tocar nada.
    - Mueve los datos actuales a `data_dir/pre-restore-{timestamp}/` y copia el backup.
  - Setting `backup_dir: Option<String>`: lo usa la app.

- [ ] **Step 1: Tests**

```rust
#[test] fn backup_once_per_day()
#[test] fn backup_db_opens_with_same_data()
#[test] fn prune_keeps_30_recent_plus_12_weekly() // 200 dirs diarios simulados: comprobar el conjunto exacto según la regla; dirs ajenos intactos
#[test] fn restore_replaces_data_and_keeps_previous()
#[test] fn restore_rejects_newer_schema()        // user_version del backup = actual+1 → UnsupportedFormat, datos intactos
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t16_backup`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): backups y restauración`.

---

### Task 17: Export e import JSON

**Files:**
- Create: `src/export.rs`
- Test: `tests/t17_export.rs`

**Interfaces:**
- Produces:
  - `enum ExportScope { All, Project(Id) }`.
  - `export(&self, scope: ExportScope, dest_dir: &Path, with_attachments: bool) -> Result<PathBuf>`:
    - Sin adjuntos escribe `kanstra-export-AAAA-MM-DD.json`; con adjuntos, un `.zip` con `export.json` y `attachments/`.
    - El contenido es `{"format":"kanstra","version":1,"exported_at", "collections","projects","phases","labels","people","tasks","checklist_items","dependencies","notes","general":{"theme"}}`.
    - El historial no se exporta.
    - Al exportar un proyecto se incluyen su colección y las personas que referencia.
  - `ImportReport { projects: u32, tasks: u32, notes: u32 }` e `import(&mut self, path: &Path) -> Result<ImportReport>`:
    - Todo en un único `write`.
    - Todos los ids se reasignan.
    - Una colección o persona con el mismo nombre (`normalize`) se reutiliza.
    - Si la clave de un proyecto choca, se prueba añadiendo letras A–Z hasta 4 caracteres; si no se puede, `Validation`.
    - Las tareas de General y sus etiquetas van a General, emparejando por nombre.
    - Un `format` distinto da `Validation`, y una `version > 1` da `UnsupportedFormat`. En los dos casos no se escribe nada.

- [ ] **Step 1: Tests**

```rust
#[test] fn roundtrip_all_into_empty_store()   // mismos conteos, títulos, fases, estructura de dependencias
#[test] fn project_only_export_includes_collection_and_people()
#[test] fn key_collision_renamed()            // "CX" ya existe → "CXA"
#[test] fn import_rejects_newer_version_and_writes_nothing()
#[test] fn malformed_json_writes_nothing()
#[test] fn zip_export_contains_attachments_and_imports_them()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t17_export`: primero FAIL y luego PASS.
- [ ] **Step 5:** Commit `feat(core): export e import`.

---

### Task 18: Cambios externos y escritores concurrentes

**Files:**
- Modify: `src/db.rs`
- Test: `tests/t18_concurrency.rs`

**Interfaces:**
- Produces: `data_version(&self) -> Result<i64>`, mediante `PRAGMA data_version`. Cambia cuando **otra** conexión confirma cambios. La app lo consultará periódicamente para refrescar lo que escribe el MCP.

- [ ] **Step 1: Tests**

```rust
#[test] fn data_version_changes_on_other_connection_commit() // y no cambia con escrituras propias
#[test] fn concurrent_writers_do_not_fail()  // 2 hilos, cada uno con su Store (User y Mcp), 200 create_task cada uno → 400 tareas, 0 errores
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core --test t18_concurrency`: primero FAIL y luego PASS.
- [ ] **Step 5:** Ejecutar `cargo test -p kanstra-core` y `cargo clippy -p kanstra-core -- -D warnings`. Esperado: todo en verde.
- [ ] **Step 6:** Commit `feat(core): data_version y concurrencia`.

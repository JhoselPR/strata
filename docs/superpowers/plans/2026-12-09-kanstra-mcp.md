# Kanstra · Plan 2: servidor MCP (`kanstra-mcp`)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Un binario `kanstra-mcp` que habla MCP por stdio y deja a Claude (u otro cliente MCP) leer y modificar los datos de Kanstra a través de `kanstra-core`, con los límites del diseño.

**Architecture:**
- Un crate binario `crates/kanstra-mcp` con un bucle síncrono de JSON-RPC 2.0 sobre stdin/stdout, implementado a mano con `serde_json`. **[decisión de Claude]** No usa un SDK ni un runtime async: el protocolo que hace falta es pequeño (`initialize`, `ping`, `tools/list`, `tools/call`) y así el binario queda ligero y sin dependencias nuevas.
- Cada herramienta abre un `Store` con `Origin::Mcp` y lo cierra al terminar. **[decisión de Claude]** Así el servidor no retiene el lock compartido mientras espera, y la app puede restaurar un backup aunque Claude esté conectado.
- La lógica vive en una librería (`lib.rs`) que los tests llaman en proceso. `main.rs` solo conecta stdin/stdout.

**Tech Stack:** Rust stable (2021). `kanstra-core`, `serde`, `serde_json` y `chrono`, todas ya en el `Cargo.lock`. `tempfile` solo para tests. **Ningún crate nuevo.**

**Spec:** `docs/specs/2026-12-09-kanstra-design.md` (§8 Servidor MCP; §7 y §9 para datos y arquitectura).

## Global Constraints

- stdout lleva **solo** mensajes JSON-RPC, uno por línea (UTF-8, sin saltos de línea dentro de un mensaje). Los logs y diagnósticos van a stderr.
- Versiones de protocolo admitidas, de más nueva a más vieja: `2025-11-25`, `2025-06-18`, `2025-03-26`, `2024-11-05`. Si el cliente pide una admitida, se responde con esa; si no, con la más nueva.
- `serverInfo`: `{"name": "kanstra-mcp", "version": env!("CARGO_PKG_VERSION")}`. `capabilities`: `{"tools": {"listChanged": false}}`.
- Carpeta de datos: el argumento `--data-dir <ruta>`, si no la variable `KANSTRA_DATA_DIR`, y si no `$HOME/Library/Application Support/Kanstra`. **[decisión de Claude: la app del plan 3 usa la misma carpeta]**
- Todo cambio se hace con un `Store` abierto con `Origin::Mcp`.
- **Permitido** (§8): buscar y leer tareas, proyectos, colecciones, notas y contexto; crear, editar y mover tareas; marcar dependencias y elementos de la checklist; poner o quitar recordatorios; crear y editar notas.
- **Prohibido** (§8): borrar de forma definitiva (ni tareas, ni elementos de checklist, ni dependencias, ni notas); cambiar fases, reglas o personalización (temas, colores, símbolos); crear, archivar o borrar proyectos y colecciones; restaurar backups o importar. No existe ninguna herramienta para eso.
- Archivar y restaurar una tarea **sí** están permitidos: es reversible y no es un borrado. **[decisión de Claude]**
- Identificadores en los argumentos:
  - Tareas: ID visible (`CX-14`, sin distinguir mayúsculas) o UUID.
  - Proyectos: clave (`CX`) o UUID.
  - Espacio: `"general"` o un proyecto.
  - Notas, colecciones, dependencias y elementos de checklist: UUID.
- Fechas en los argumentos: `YYYY-MM-DD`. Fecha y hora: `YYYY-MM-DDTHH:MM` (hora local).
- Las descripciones de las herramientas y los mensajes de error van en inglés, para el agente. **[decisión de Claude]** Los datos (títulos, nombres de fase) se devuelven tal cual.

## Review Focus

1. **Algo que no es protocolo llega a stdout** (un `println!`, un panic con mensaje): el cliente se desconecta. Se espera que toda línea de stdout sea JSON válido y que los panics no tumben el servidor. *(Task 2: `stdout_only_carries_json_lines`; Task 2: `tool_panic_becomes_error_result`)*
2. **El agente rompe una regla de fase:** se espera un resultado `isError: true` que explica qué regla y cómo reintentar con `force: true`, no un error de protocolo. El reintento funciona y queda `rule_override` en el historial. *(Task 5: `move_rule_violation_is_explained_and_force_records_override`)*
3. **La app restaura un backup mientras Claude está conectado:** el servidor ocioso no debe bloquear la restauración. *(Task 7: `idle_server_does_not_block_restore`)*
4. **Argumentos inválidos:** falta un campo, el tipo es incorrecto, el ID no existe, el formato es malo (`CX14`), la fecha está fuera de rango o el proyecto está archivado. Se espera un error claro y que la siguiente petición siga funcionando. *(Task 3: `bad_identifiers_give_clear_errors`; Task 2: `server_keeps_serving_after_errors`)*
5. **Pedir algo prohibido:** una herramienta inexistente como `delete_task` da error `-32602`, y la lista de herramientas no contiene nada de borrar, fases, reglas ni temas. *(Task 7: `forbidden_capabilities_are_absent`)*

---

## Estructura de archivos

```
Cargo.toml                          # añade "crates/kanstra-mcp" a members
crates/kanstra-core/src/quick_add.rs, model/note.rs   # Task 1 (arrastre del plan 1)
crates/kanstra-mcp/
  Cargo.toml                        # [[bin]] kanstra-mcp; [lib] kanstra_mcp
  src/main.rs                       # stdin/stdout → Server::handle_line
  src/lib.rs                        # pub use; mod declarations
  src/rpc.rs                        # JSON-RPC: parseo, respuestas, códigos de error, versión
  src/server.rs                     # Server { data_dir }, despacho de métodos, catch_unwind
  src/tools/mod.rs                  # registro: Tool { name, description, schema, read_only, run }
  src/tools/args.rs                 # lectura de argumentos, resolución de IDs, fechas
  src/tools/view.rs                 # DTOs de salida (TaskView, ProjectView, …)
  src/tools/errors.rs               # kanstra_core::Error → texto para el agente
  src/tools/read.rs                 # herramientas de lectura
  src/tools/tasks.rs                # escritura de tareas
  src/tools/details.rs              # checklist, dependencias, recordatorios
  src/tools/notes.rs                # notas
  tests/common/mod.rs               # helpers: store temporal, call(server, tool, args)
  tests/t01_core_carryover.rs ... tests/t07_end_to_end.rs
```

---

### Task 1: Arrastre del núcleo: vista previa sin escrituras, fechas en `quick_add` y `note(id)`

**Files:**
- Modify: `crates/kanstra-core/src/quick_add.rs`, `crates/kanstra-core/src/model/note.rs`
- Test: `crates/kanstra-core/tests/t15_quick_add.rs` (añadir), `crates/kanstra-core/tests/t13_notes_theme.rs` (añadir)

**Interfaces:**
- Produces:
  - `Store::preview_quick_add(&self, scope: Scope, q: &QuickAdd) -> Result<QuickAddPreview>`, de solo lectura. Reemplaza a `resolve_quick_add`, que se elimina junto con `ResolvedQuickAdd`.
  - `QuickAddPreview { task: NewTask, labels_to_create: Vec<String>, unresolved: Vec<String> }`. En `task.label_ids` solo van las etiquetas existentes.
  - `quick_add` valida `q.due` con el mismo rango 1900-01-01..=2200-12-31 que `create_task`. Fuera de rango devuelve `Validation` y no escribe nada.
  - `Store::note(&self, id: Id) -> Result<Note>`. Si no existe, `NotFound { kind: "notes" }`.

- [ ] **Step 1: Tests**

```rust
#[test] fn preview_writes_nothing()            // history/undo intactos; labels_to_create == ["nueva"]; list_labels sin cambios
#[test] fn preview_matches_quick_add_result()  // mismos phase_id/assignee/prioridad/fecha que la tarea creada luego por quick_add
#[test] fn quick_add_rejects_out_of_range_due() // QuickAdd{due: 2300-01-01, ..} armado a mano → Validation, nada escrito
#[test] fn note_by_id_and_not_found()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-core`: primero falla, luego pasa. `cargo clippy -p kanstra-core --all-targets -- -D warnings` limpio.
- [ ] **Step 5:** Commit `feat(core): vista previa de sintaxis rápida sin escrituras y note(id)`.

---

### Task 2: Esqueleto del servidor y protocolo

**Files:**
- Create: `crates/kanstra-mcp/{Cargo.toml, src/main.rs, src/lib.rs, src/rpc.rs, src/server.rs, src/tools/mod.rs}`, `tests/common/mod.rs`
- Modify: `Cargo.toml` (members)
- Test: `crates/kanstra-mcp/tests/t02_protocol.rs`

**Interfaces:**
- Produces:
  - `pub struct Server { data_dir: PathBuf }`, con `Server::new(data_dir: PathBuf)` y `Server::handle_line(&self, line: &str) -> Option<String>`. Devuelve `None` para notificaciones.
  - `pub fn resolve_data_dir(args: &[String], env: Option<String>, home: Option<String>) -> Result<PathBuf, String>`, siguiendo el orden de Global Constraints.
  - Registro de herramientas en `tools/mod.rs`:
    - `pub struct Tool { name: &'static str, description: &'static str, input_schema: serde_json::Value, read_only: bool, run: fn(&Ctx, &Value) -> Result<Value, ToolError> }`.
    - `pub struct Ctx { data_dir: PathBuf, today: NaiveDate, now: NaiveDateTime }` y `Ctx::store(&self) -> Result<Store, ToolError>`, que abre con `Origin::Mcp`.
    - `pub enum ToolError { InvalidArgs(String), Failed(String) }`.
    - `pub fn all_tools() -> Vec<Tool>`. En esta task devuelve una lista vacía; las tasks 4–7 añaden sus herramientas.
    - `Server::with_tools(data_dir: PathBuf, tools: Vec<Tool>) -> Server`: los tests inyectan herramientas propias, por ejemplo una que hace panic, sin que existan en el binario. `Server::new(d)` equivale a `with_tools(d, all_tools())`.
    - `Ctx.today` y `Ctx.now` se calculan con `chrono::Local::now()` en cada `tools/call`. Los tests calculan lo esperado del mismo modo.
  - Métodos:
    - `initialize` responde `{protocolVersion, capabilities, serverInfo, instructions}`. `instructions` es una línea en inglés: qué es Kanstra, cómo se identifican tareas y proyectos y que todo cambio queda como "vía MCP".
    - `notifications/initialized` y cualquier otra notificación: sin respuesta.
    - `ping` responde `{}`.
    - `tools/list` responde `{tools: [{name, description, inputSchema, annotations: {readOnlyHint, destructiveHint: false}}]}`.
    - `tools/call`:
      - Si funciona: `{content: [{type: "text", text: <JSON compacto del resultado>}], structuredContent: <objeto>, isError: false}`. Un resultado que no es objeto se envuelve como `{"items": …}`.
      - Con `ToolError`: `{content: [{type: "text", text: msg}], isError: true}`.
      - Si la herramienta no existe: error JSON-RPC `-32602` con `"Unknown tool: <name>"`.
  - Errores JSON-RPC:
    - JSON inválido: `-32700`, con `id: null`.
    - Un array (batch) o un mensaje sin `method`: `-32600`.
    - Método desconocido: `-32601`.
    - Parámetros que no son objeto: `-32602`.
  - Cada `tools/call` corre dentro de `std::panic::catch_unwind`. Un panic se convierte en `isError: true` con `"internal error"`, y el mensaje del panic va a stderr. `main.rs` instala un `panic::set_hook` que escribe solo en stderr.

- [ ] **Step 1: Tests** (en proceso con `Server::handle_line`, salvo el último)

```rust
#[test] fn initialize_negotiates_version()      // pide "2025-06-18" → "2025-06-18"; pide "1999-01-01" → "2025-11-25"
#[test] fn notifications_get_no_response()
#[test] fn rpc_errors_have_right_codes()        // "{" → -32700 id null; "[]" → -32600; método "x" → -32601; tools/call nombre "nope" → -32602
#[test] fn tool_panic_becomes_error_result()    // herramienta de prueba que hace panic → isError true; la siguiente llamada funciona
#[test] fn server_keeps_serving_after_errors()  // secuencia mala/buena/mala/buena; las buenas responden bien
#[test] fn data_dir_resolution_order()          // --data-dir > env > $HOME/Library/Application Support/Kanstra; sin ninguno → Err
#[test] fn stdout_only_carries_json_lines()     // lanza el binario (env!("CARGO_BIN_EXE_kanstra-mcp")) con --data-dir temporal,
                                                // envía initialize + initialized + tools/list + ping; cada línea de stdout parsea como JSON
                                                // y hay exactamente 3 respuestas con los ids enviados
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-mcp`: primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(mcp): servidor stdio y protocolo`.

---

### Task 3: Argumentos, identificadores, vistas y errores

**Files:**
- Create: `crates/kanstra-mcp/src/tools/{args.rs, view.rs, errors.rs}`
- Test: `crates/kanstra-mcp/tests/t03_args_views.rs`

**Interfaces:**
- Consumes: `Store::task_by_display_id`, `Store::task`, `Store::list_projects(true)`, `Store::display_id`, `phases`, `list_labels`, `list_people`.
- Produces (`args.rs`): cada función devuelve `Result<_, ToolError>`, con `InvalidArgs` cuando el argumento falta o tiene mal formato.
  - `req_str(args, key) -> &str`, `opt_str`, `opt_bool`, `opt_u32`.
  - `date(args, key) -> Option<NaiveDate>`, que valida `YYYY-MM-DD`.
  - `datetime(args, key) -> Option<NaiveDateTime>`.
  - `resolve_task(store, s) -> Task`: un UUID va por `task()` y el resto por `task_by_display_id`. Un formato que no es ni UUID ni `ABC-n` da `InvalidArgs("expected a task id like CX-14 or a UUID")`.
  - `resolve_project(store, s) -> Project`: busca por clave sin distinguir mayúsculas, o por UUID. Incluye los archivados.
  - `resolve_scope(store, s) -> Scope`: `"general"` (sin distinguir mayúsculas) o un proyecto.
  - `resolve_phase(store, scope, name) -> Id`: nombre exacto por `normalize`. Si no está, prueba un prefijo único. Si no hay ninguna coincidencia, o hay varias, da `InvalidArgs` con las fases disponibles.
  - `resolve_labels(store, scope, names) -> Vec<Id>`: las desconocidas dan `InvalidArgs` con la lista de etiquetas disponibles.
  - `resolve_person(store, name) -> Id`: busca por `normalize`.
- Produces (`view.rs`): DTOs `Serialize`.
  - `TaskView { id, display_id, title, description, project: Option<String /*key*/>, phase, phase_done: bool, priority: &'static str /*"none"|"low"|"medium"|"high"|"urgent"*/, labels: Vec<String>, assignee: Option<String>, start_date, due_date, pinned, archived: bool, reminder: String /*"default"|"off"|"N days before"*/, snoozed_until }`.
  - `TaskDetailView { task: TaskView, checklist: Vec<{id, text, done}>, dependencies: Vec<{id, kind, label, resolved}>, pending_dependencies: u32 }`.
  - `ProjectView { id, key, name, collection, symbol, description, links, facts, archived, pinned, phases: Vec<{name, done}>, labels: Vec<String>, summary: ProjectSummary }`.
  - `NoteView { id, scope /*"general"|key*/, title, body, updated_at }` y `CollectionView { id, name, symbol, projects: Vec<String /*keys*/> }`.
  - `fn task_view(store, &Task) -> Result<TaskView>` y `fn task_detail(store, &Task) -> Result<TaskDetailView>`.
- Produces (`errors.rs`): `fn from_core(e: kanstra_core::Error) -> ToolError`. Todos dan `Failed` con un texto en inglés que entiende el agente:
  - `NotFound` → `"<kind singular> not found: <id>"`.
  - `Archived` → `"this project is archived (read-only); the user must restore it in the app"`.
  - `RuleViolation(v)` → lista una línea por violación:
    - `OnlyFrom` → `"phase only accepts tasks from: A, B"`.
    - `WipLimit` → `"phase is at its WIP limit (N)"`.
    - `MissingField` → `"required field missing: <field>"`.
    - `PendingDependencies(n)` → `"task has N pending dependencies"`.

    Termina con `"Retry with force: true to move anyway; the override is recorded in the history."`.
  - `DependencyCycle` → `"that dependency would create a cycle"`.
  - `HasDependents` → `"other open tasks depend on this one (…display ids); retry with force: true to archive anyway"`.
  - `Validation(m)` → `m`. `InUse` → `"data is being restored; try again in a moment"`. Errores de base de datos o IO → `"storage error: <msg>"`.

- [ ] **Step 1: Tests**

```rust
#[test] fn bad_identifiers_give_clear_errors()  // "CX14" → InvalidArgs formato; "ZZ-1" → not found; "general" en resolve_project → not found; UUID inexistente → not found
#[test] fn display_id_case_insensitive()         // "cx-2" resuelve CX-2; "gen-1" resuelve GEN-1
#[test] fn phase_by_name_or_unique_prefix()      // "revis" → "Revisión"; "en" con "En curso" y "Entrega" → InvalidArgs listando ambas
#[test] fn task_view_shape()                     // priority "high", labels por nombre, assignee nombre, phase nombre, reminder "default"
#[test] fn rule_violation_message_lists_rules_and_force_hint()
#[test] fn dates_parse_and_reject()              // "2026-13-01" → InvalidArgs
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-mcp --test t03_args_views`: primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(mcp): argumentos, vistas y errores`.

---

### Task 4: Herramientas de lectura

**Files:**
- Create: `crates/kanstra-mcp/src/tools/read.rs`
- Test: `crates/kanstra-mcp/tests/t04_read.rs`

**Interfaces:**
- Produces, todas con `read_only: true`. El nombre de cada herramienta va seguido de sus argumentos; `?` marca los opcionales.
  - `search {query, limit?=20}` → `{items: [{kind, id, title, snippet, archived, display_id?}]}`. Para las tareas incluye `display_id`.
  - `list_collections {}` → `{items: [CollectionView]}`.
  - `list_projects {include_archived?=false}` → `{items: [{key, name, collection, symbol, pinned, archived, summary}]}`.
  - `get_project {project}` → `ProjectView`, que es el contexto del proyecto.
  - `list_tasks {scope?, phase?, labels?: [string], assignee?, this_week?: bool, pinned_only?, include_archived?}` → `{items: [TaskView]}`.
    - Con `scope` ausente lista todos los proyectos no archivados más General.
    - `phase` y `labels` necesitan un `scope`.
    - `this_week` usa `Ctx.today`.
  - `get_task {task}` → `TaskDetailView`.
  - `calendar_week {date?, scope?}` → `{week_start, week_end, items: [{display_id, title, from, to, done}]}`. Si no se da `date`, usa hoy.
  - `list_notes {scope}` → `{items: [{id, title, updated_at}]}`.
  - `get_note {note}` → `NoteView`.
  - `list_people {}` → `{items: [{name}]}`.
  - `task_history {task}` → `{items: [{at, origin: "user"|"mcp", field, old, new}]}`, con lo más reciente primero y un máximo de 50.

- [ ] **Step 1: Tests** (los datos se siembran con un `Store` de origen `User` y se llama con `common::call`)

```rust
#[test] fn search_finds_task_with_display_id()
#[test] fn get_project_returns_context_phases_and_summary()
#[test] fn list_tasks_filters_by_scope_phase_labels_and_week()
#[test] fn list_tasks_phase_without_scope_is_invalid_args()
#[test] fn get_task_includes_checklist_and_dependencies()
#[test] fn calendar_defaults_to_this_week()
#[test] fn archived_project_readable_and_marked()
#[test] fn reads_write_nothing()                 // history/undo_groups sin cambios tras llamar a todas las de lectura
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-mcp --test t04_read`: primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(mcp): herramientas de lectura`.

---

### Task 5: Escritura de tareas

**Files:**
- Create: `crates/kanstra-mcp/src/tools/tasks.rs`
- Test: `crates/kanstra-mcp/tests/t05_tasks.rs`

**Interfaces:**
- Consumes: `create_task`, `quick_add`, `parse_quick_add`, `update_task`, `move_task`, `complete_task`, `move_task_to_scope`, `archive_task`, `restore_task`. Del Task 3: `resolve_*`, `task_view` y `from_core`.
- Produces, con `read_only: false`. Todas devuelven `TaskView` salvo que se indique otra cosa.
  - `create_task {scope?="general", title, description?, priority?: "none"|"low"|"medium"|"high"|"urgent", labels?, assignee?, start_date?, due_date?, phase?}`. Las etiquetas tienen que existir; para crear etiquetas nuevas se usa `quick_add`.
  - `quick_add {text, scope?="general"}` → `{task: TaskView, unresolved: [string]}`. Usa `parse_quick_add(text, Ctx.today)` y luego `Store::quick_add`.
  - `update_task {task, title?, description?, priority?, labels?, assignee? (null quita), start_date? (null quita), due_date? (null quita), pinned?}`. Distingue un campo ausente de uno con `null`.
  - `move_task {task, phase, before?: task, force?=false}`.
  - `complete_task {task, force?=false}`.
  - `move_task_to_project {task, scope, phase?}`.
  - `archive_task {task, force?=false}` y `restore_task {task}`.

- [ ] **Step 1: Tests**

```rust
#[test] fn create_and_quick_add_record_origin_mcp()       // history de la tarea: origin "mcp"
#[test] fn update_distinguishes_absent_and_null()          // due_date ausente → se conserva; null → se quita
#[test] fn move_rule_violation_is_explained_and_force_records_override()
                                                           // fase con only_from → isError true, texto con "only accepts tasks from" y "force: true";
                                                           // reintento con force → ok; history contiene field "rule_override"
#[test] fn complete_moves_to_done_phase()
#[test] fn archived_project_write_is_refused()             // texto contiene "archived"
#[test] fn user_undo_skips_mcp_changes()                   // user crea A; mcp edita B; Store(User).undo() deshace A, B intacta
#[test] fn out_of_range_due_date_is_refused()              // "2300-01-01" → isError, nada escrito
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-mcp --test t05_tasks`: primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(mcp): crear, editar y mover tareas`.

---

### Task 6: Checklist, dependencias y recordatorios

**Files:**
- Create: `crates/kanstra-mcp/src/tools/details.rs`
- Test: `crates/kanstra-mcp/tests/t06_details.rs`

**Interfaces:**
- Produces, con `read_only: false`. Todas devuelven el `TaskDetailView` actualizado de la tarea afectada.
  - `add_checklist_item {task, text}`.
  - `set_checklist_item {item, done?, text?}`. Hace falta al menos uno de los dos.
  - `add_dependency {task, person?, note?, external?, on_task?}`. Hay que dar exactamente uno de `person`, `external` u `on_task`.
    - `person` es un nombre que tiene que existir y se convierte en `NewDependency::Person { person_id, note: note.unwrap_or_default() }`.
    - `external` es un texto y se convierte en `NewDependency::External { text }`.
    - `on_task` es un ID de tarea del mismo espacio y se convierte en `NewDependency::Task { task_id }`.
    - `note` solo vale con `person`; en otro caso da `InvalidArgs`.
  - `set_dependency_resolved {dependency, resolved}`. En las dependencias de tipo tarea devuelve el error del núcleo, que explica que se resuelven solas.
  - `set_reminder {task, reminder: "default"|"off"|integer 0..=30 (días antes)}`. Usa `update_task` con `TaskPatch { reminder: Some(..), ..Default::default() }`.
  - `snooze_reminder {task, until: "YYYY-MM-DDTHH:MM"}`.
- No hay herramientas para quitar elementos de la checklist ni dependencias. Para "deshacer" un elemento se usa `done: false`; quitarlos es un borrado definitivo y queda fuera de §8.

- [ ] **Step 1: Tests**

```rust
#[test] fn checklist_add_and_toggle()
#[test] fn dependency_kinds_and_exactly_one_target()     // ninguno o dos → InvalidArgs
#[test] fn dependency_cycle_is_explained()
#[test] fn cross_project_task_dependency_refused()
#[test] fn reminder_settings_roundtrip()                 // 2 → "2 days before"; "off"; 31 → InvalidArgs
#[test] fn snooze_sets_until()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p kanstra-mcp --test t06_details`: primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(mcp): checklist, dependencias y recordatorios`.

---

### Task 7: Notas, límites y prueba de punta a punta

**Files:**
- Create: `crates/kanstra-mcp/src/tools/notes.rs`, `crates/kanstra-mcp/README.md`
- Test: `crates/kanstra-mcp/tests/t07_end_to_end.rs`

**Interfaces:**
- Produces:
  - `create_note {scope, title, body?}` → `NoteView`. Llama a `create_note` y, si hay `body`, después a `update_note` con `NotePatch { body_md: Some(body), title: None }`. Son dos escrituras vía MCP; el usuario no las deshace, así que no hace falta unirlas. **[decisión de Claude]**
  - `update_note {note, title?, body?}` → `NoteView`.
  - `README.md` explica:
    - qué hace el servidor;
    - el bloque de configuración para Claude Desktop (`{"mcpServers": {"kanstra": {"command": "<ruta al binario>", "args": []}}}`) y para Claude Code (`claude mcp add kanstra -- <ruta>`);
    - la lista de herramientas y lo que no permite.

- [ ] **Step 1: Tests**

```rust
#[test] fn notes_create_update_and_search()
#[test] fn forbidden_capabilities_are_absent()
        // nombres de tools/list (build normal, sin feature de prueba):
        //  - ninguno contiene "delete", "remove", "phase_rules", "theme", "restore_backup", "import", "create_project", "archive_project";
        //  - tools/call "delete_task" → -32602
#[test] fn idle_server_does_not_block_restore()
        // lanza el binario, hace una llamada que escribe, lo deja ocioso;
        // run_backup_if_due + Store::restore_backup desde el test → Ok
#[test] fn full_session_over_stdio()
        // binario: initialize → tools/list → create_task → move_task con regla rota (isError)
        // → move_task force → get_task; las respuestas casan por id; el history muestra origin "mcp"
#[test] fn every_tool_has_object_schema_and_description()
```

- [ ] **Step 2–4:** Ejecutar `cargo test --workspace` y `cargo clippy --workspace --all-targets -- -D warnings`: todo en verde. Además, `cargo build --release -p kanstra-mcp` termina y el binario arranca con `--data-dir` temporal y responde a `initialize`.
- [ ] **Step 5:** Commit `feat(mcp): notas, límites y prueba de punta a punta`.

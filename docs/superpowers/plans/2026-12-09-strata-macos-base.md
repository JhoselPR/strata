# Strata · Plan 3: app de macOS, base

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Una app nativa de macOS que se abre sobre los datos de Strata y permite:
- moverse entre espacios con la sidebar Arc (tres estados, selector, gestos y atajos);
- gestionar colecciones y proyectos desde el espacio General;
- personalizar cada espacio;
- volver donde se dejó.

Además ve al instante los cambios que hace el MCP. Tablero, calendario, command bar y editor llegan en los planes 4 y 5.

**Architecture:**
- **Puente con el núcleo:** un crate Rust nuevo, `crates/strata-ffi`, expone por UniFFI la parte de `strata-core` que necesita la interfaz. Se compila a una librería estática empaquetada como XCFramework, y genera los enlaces Swift.
- **App:** es un paquete SwiftPM en `apps/macos`, sin proyecto de Xcode. Tiene tres capas:
  - `StrataKit`: modelos `@Observable`, probados con Swift Testing contra el núcleo real.
  - `StrataUI`: vistas SwiftUI, con AppKit donde hace falta.
  - `Strata`: el ejecutable.
- **Empaquetado:** un script arma `Strata.app`, con `strata-mcp` dentro, y lo firma ad hoc.

**Tech Stack:**
- Rust: `uniffi` (crate nuevo, **requiere permiso de descarga**).
- Swift 6.2 / SwiftUI / AppKit, con macOS 15 como mínimo.
- Swift Testing.
- `xcodebuild -create-xcframework`.

**Spec:** `docs/specs/2026-12-09-strata-design.md` (§5 y §6: ventana y sidebar, selector, espacio General, espacio de proyecto, personalización, volver donde lo dejaste; §9 y §10).

**Bocetos de referencia** (estructura, no estilo): `.superpowers/brainstorm/40689-1796775963/content/bocetos-v3-scroll.html` y `bocetos-v3b.html`.

## Global Constraints

- **Interfaz:** en español. Textos fijos en el código; no hay catálogo de localización en v1. **[decisión de Claude]**
- **Lógica de negocio:** toda la lógica vive en el núcleo. La app solo presenta, valida formularios y llama al núcleo.
- **Carpeta de datos:** la misma que el MCP, `$HOME/Library/Application Support/Strata`. La variable `STRATA_DATA_DIR` la sustituye (para tests y desarrollo). Sin sandbox. **[decisión de Claude]**
- **Origen:** la app abre el `Store` con `Origin::User`. Una sola ventana.
- **Rendimiento (§10):**
  - Arranque en frío hasta poder interactuar: < 1 s.
  - Cambiar de espacio o de vista: < 100 ms.
  - Acción: < 50 ms percibidos.
  - Memoria en reposo: < 150 MB.
- **Cambios externos:** se detectan comparando `data_version` cada 1 s y al activarse la app.
- **Deshacer:** ⌘Z y ⇧⌘Z llaman a `undo`/`redo` del núcleo. Los menús muestran "Deshacer <etiqueta>" y se desactivan si no hay nada.
- **Atajos de este plan:**
  - ⌘\ alterna la sidebar entre fija y plegada.
  - ⌃⌘← / ⌃⌘→ cambian de espacio.
  - ⌘1–4 cambian de vista.
  - ⌘, abre los ajustes.
- **Medidas** **[decisión de Claude]**:
  - Sidebar fija: 260 pt.
  - Barra plegada: 52 pt.
  - Área de trabajo: tarjeta con radio 10 pt e inset 8 pt.
- **Símbolos:** son nombres de SF Symbols. Hay un catálogo curado de unos 200, con buscador. **[decisión de Claude: sustituye a Lucide/Phosphor del spec; no requiere descarga y son nativos]**
- **Dependencias nuevas:** solo `uniffi` (Rust). Ningún paquete Swift de terceros.

## Review Focus

1. **El MCP escribe con la app abierta:** la app lo muestra en ≤ 1 s, sin reiniciar. *(Task 4: `external_write_triggers_reload`)*
2. **Deshacer algo que Claude cambió después:** el usuario ve un mensaje claro, nada se pisa y el menú sigue mostrando esa acción. *(Task 4: `undo_conflict_surfaces_message`)*
3. **Eliminar una colección con proyectos:** la app pide a qué colección moverlos y nunca pierde proyectos. *(Task 7: `delete_nonempty_collection_requires_destination`)*
4. **Arrastrar un deslizador del tema:** queda un paso de deshacer por gesto, no decenas. *(Task 9: `slider_commits_once_per_gesture`)*
5. **El estado guardado apunta a algo que ya no existe** (un proyecto que el MCP archivó, o JSON corrupto): la app abre en General sin fallar. *(Task 10: `restore_falls_back_when_space_missing`, `restore_ignores_corrupt_session`)*

---

## Estructura de archivos

```
Cargo.toml                                   # + "crates/strata-ffi"
crates/strata-core/src/undo.rs              # Task 1: undo_label / redo_label
crates/strata-ffi/
  Cargo.toml                                 # crate-type ["staticlib","lib"]; [[bin]] uniffi-bindgen
  src/lib.rs                                 # uniffi::setup_scaffolding!(); StrataStore
  src/records.rs  src/error.rs  src/convert.rs
  src/bin/uniffi-bindgen.rs
scripts/build-core.sh                        # XCFramework + bindings Swift (generados, en .gitignore)
scripts/bundle-app.sh                        # build/Strata.app (incluye strata-mcp), codesign ad hoc
scripts/test-app.sh                          # build-core + swift test
apps/macos/
  Package.swift
  Frameworks/StrataFFI.xcframework          # generado
  Sources/StrataBindings/strata_ffi.swift  # generado
  Sources/StrataKit/                        # AppModel, SpacesModel, SidebarModel, ThemeEditor, Session, SwipeAccumulator, KeySuggester, Symbols
  Sources/StrataUI/                         # vistas
  Sources/Strata/StrataApp.swift           # @main
  Resources/Info.plist
  Tests/StrataKitTests/
```

---

### Task 1: Núcleo: consultar qué desharía y qué reharía

**Files:**
- Modify: `crates/strata-core/src/undo.rs`
- Test: `crates/strata-core/tests/t10_undo.rs` (añadir)

**Interfaces:**
- Produces:
  - `Store::undo_label(&self) -> Result<Option<String>>` y `Store::redo_label(&self) -> Result<Option<String>>`. Eligen el grupo con la misma consulta que `undo`/`redo`, pero no aplican nada.
  - Con un `Store` de origen MCP devuelven `None`, igual que `undo`.
  - Si la acción más reciente tiene conflicto, `undo_label` sigue devolviendo su etiqueta, porque es la que bloquea.

- [ ] **Step 1: Tests**

```rust
#[test] fn labels_follow_undo_and_redo()   // crear colección → undo_label == Some("Crear colección"); undo → redo_label igual y undo_label None
#[test] fn labels_skip_mcp_groups()         // user acción A, mcp acción B → undo_label = etiqueta de A
#[test] fn labels_write_nothing()           // data_version y undo_groups sin cambios tras llamar ambas
#[test] fn mcp_store_has_no_labels()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p strata-core`: primero falla, luego pasa. `cargo clippy --workspace --all-targets -- -D warnings` limpio.
- [ ] **Step 5:** Commit `feat(core): consultar la etiqueta de deshacer y rehacer`.

---

### Task 2: Crate `strata-ffi` (UniFFI)

> **Antes de empezar:** añadir `uniffi` descarga crates. El controlador confirma que el usuario lo aprobó. Hay que usar la última versión 0.x estable y fijarla en `Cargo.toml`, con las features `cli` para el binario `uniffi-bindgen` y `build` si hace falta.

**Files:**
- Create: `crates/strata-ffi/**`
- Modify: `Cargo.toml` (members)
- Test: `crates/strata-ffi/tests/t01_ffi.rs`

**Interfaces:**
- Produces (Rust, exportado con proc-macros de UniFFI):
  - **Objeto** `StrataStore`:
    - Guarda `Mutex<Store>`.
    - El constructor es `StrataStore::open(data_dir: String) -> Result<Arc<Self>, StrataError>` y abre con `Origin::User`.
  - **Convenciones:**
    - Los `Id` viajan como `String` (UUID).
    - Las fechas viajan como `String` `YYYY-MM-DD`.
    - El espacio es `scope: Option<String>`: `None` es General y `Some(project_id)` es un proyecto.
  - **Registros:**
    - `CollectionRecord { id, name, symbol, color, sort: f64 }`.
    - `ProjectRecord { id, collection_id, name, key, symbol, pinned: bool, archived: bool, description_md, links: Vec<LinkRecord{title,url}>, facts: Vec<FactRecord{key,value}> }`.
    - `SummaryRecord { open: u32, due_this_week: u32, next_task: Option<NextTaskRecord{display_id, title}>, done: u32, total: u32 }`.
    - `ThemeRecord { mode: ThemeModeRecord{Auto,Light,Dark}, colors: Vec<String>, grain: f32, intensity: f32, background: BackgroundRecord{None, Color{hex}, Image{path}} }`.
    - `ReminderRecord { Default, Off, DaysBefore{days: u8} }`.
  - **Errores:** `StrataError` (`uniffi::Error`, con campos):
    - `NotFound { kind, id }`
    - `Validation { message }`
    - `InvalidKey { message }`
    - `DuplicateKey { message }`
    - `Archived`
    - `CollectionNotEmpty`
    - `NotArchived`
    - `UndoConflict`
    - `InUse`
    - `RuleViolation { messages: Vec<String> }`
    - `Other { message }`: cualquier otro error del núcleo, incluidos los de base de datos e IO.
  - **Métodos** de `StrataStore`; todos devuelven `Result<_, StrataError>`.
    - Lecturas y ajustes:
      - `data_dir`, `data_version() -> i64`.
      - `get_ui_state(key) -> Option<String>`, `set_ui_state(key, json)`.
      - `reminder_hour() -> u8`, `set_reminder_hour(u8)`.
      - `default_reminder() -> ReminderRecord`, `set_default_reminder(ReminderRecord)`.
    - Colecciones:
      - `list_collections`.
      - `create_collection(name, symbol, color)`.
      - `update_collection(id, name: Option, symbol: Option, color: Option)`.
      - `reorder_collection(id, index: u32)`.
      - `delete_collection(id, move_projects_to: Option<String>)`.
    - Proyectos:
      - `list_projects(include_archived)`, `project(id)`.
      - `create_project(collection_id, name, key, symbol)`.
      - `update_project(id, name: Option, symbol: Option)`.
      - `set_project_pinned(id, pinned)`.
      - `move_project_to_collection(id, collection_id)`.
      - `archive_project(id)`, `restore_project(id)`.
      - `list_archived_projects()`.
    - Resumen, temas y adjuntos:
      - `project_summary(scope, today: String)`. `next_task` se rellena con el ID visible y el título.
      - `theme(scope)`, `set_theme(scope, ThemeRecord)`.
      - `import_attachment(bytes: Vec<u8>, ext) -> String`, `attachment_path(rel) -> String`.
    - Deshacer:
      - `undo() -> Option<String>`, `redo() -> Option<String>`.
      - `undo_label()`, `redo_label()`.
  - **`uniffi-bindgen`:** binario en `src/bin/uniffi-bindgen.rs` (`uniffi::uniffi_bindgen_main()`).

- [ ] **Step 1: Tests** (Rust, llaman a `StrataStore` directamente)

```rust
#[test] fn open_and_roundtrip_collection_and_project()
#[test] fn ids_and_dates_are_strings()           // id inválido → Validation; fecha "2026-13-01" → Validation
#[test] fn errors_map_to_variants()              // clave duplicada → DuplicateKey; borrar colección con proyectos → CollectionNotEmpty
#[test] fn theme_roundtrip_with_image_background() // import_attachment → Image{path}
#[test] fn summary_has_display_id()
#[test] fn undo_labels_exposed()
```

- [ ] **Step 2–4:** Ejecutar `cargo test -p strata-ffi`: primero falla, luego pasa. `cargo clippy --workspace --all-targets -- -D warnings` limpio.
- [ ] **Step 5:** Commit `feat(ffi): puente UniFFI para la app`.

---

### Task 3: Scripts y paquete Swift

**Files:**
- Create: `scripts/build-core.sh`, `scripts/test-app.sh`, `scripts/bundle-app.sh`, `apps/macos/Package.swift`, `apps/macos/Resources/Info.plist`, `apps/macos/Sources/Strata/StrataApp.swift`, `apps/macos/Tests/StrataKitTests/SmokeTests.swift`
- Modify: `.gitignore` (`apps/macos/Frameworks/`, `apps/macos/Sources/StrataBindings/`, `apps/macos/.build/`, `build/`)

**Interfaces:**
- `scripts/build-core.sh`:
  1. Ejecuta `cargo build --release -p strata-ffi -p strata-mcp`.
  2. Genera los enlaces con `cargo run -p strata-ffi --bin uniffi-bindgen -- generate --library target/release/libstrata_ffi.dylib --language swift --out-dir <tmp>`. Si la versión de uniffi solo admite `.a`, usa la ruta que indique su documentación.
  3. Copia el `.swift` a `apps/macos/Sources/StrataBindings/`.
  4. Arma `apps/macos/Frameworks/StrataFFI.xcframework` con `xcodebuild -create-xcframework -library target/release/libstrata_ffi.a -headers <dir con strata_ffiFFI.h y module.modulemap>`. El módulo C se llama `strata_ffiFFI`.
  5. Es idempotente: borra los artefactos anteriores.
- `Package.swift`:
  - `platforms: [.macOS(.v15)]`.
  - Targets:
    - `binaryTarget StrataFFI`.
    - `StrataBindings`: depende de StrataFFI y usa `swiftLanguageModes: [.v5]`, porque el código generado no cumple Swift 6 estricto.
    - `StrataKit`: depende de StrataBindings.
    - `StrataUI`: depende de StrataKit.
    - Ejecutable `Strata`: depende de StrataUI.
    - `testTarget StrataKitTests`.
  - Los targets propios usan el modo Swift 6.
- `scripts/test-app.sh`: ejecuta `build-core.sh` y después `swift test --package-path apps/macos`.
- `scripts/bundle-app.sh`:
  1. Ejecuta `build-core.sh` y `swift build -c release --package-path apps/macos`.
  2. Arma `build/Strata.app/Contents/{MacOS/Strata, MacOS/strata-mcp, Info.plist}`.
  3. Firma con `codesign --force --deep -s - build/Strata.app`.
- `Info.plist`:
  - `CFBundleIdentifier` `dev.strata.app`.
  - `CFBundleName` y `CFBundleExecutable` `Strata`.
  - `LSMinimumSystemVersion` `15.0`.
  - `NSHighResolutionCapable` `true`.
  - Versión `0.1.0`.
- `StrataApp.swift`: en esta task, una ventana con el texto "Strata" y el número de colecciones leído del núcleo.

- [ ] **Step 1: Test** `SmokeTests.swift`: `@Test func storeOpensInTempDir()` crea una colección y la lista desde Swift.
- [ ] **Step 2–4:** `scripts/test-app.sh` pasa. `scripts/bundle-app.sh` termina. Después, `STRATA_DATA_DIR=$(mktemp -d) build/Strata.app/Contents/MacOS/Strata & sleep 3; kill -0 $!` confirma que sigue vivo; luego se cierra con `kill`. `codesign -v build/Strata.app` pasa.
- [ ] **Step 5:** Commit `build(macos): paquete Swift, XCFramework y bundle de la app`.

---

### Task 4: `AppModel`: conexión, recarga por cambios externos y deshacer

**Files:**
- Create: `apps/macos/Sources/StrataKit/{AppModel.swift, DataDirectory.swift, ErrorText.swift}`, `apps/macos/Sources/StrataUI/UndoCommands.swift`
- Test: `apps/macos/Tests/StrataKitTests/AppModelTests.swift`

**Interfaces:**
- Produces:
  - `enum DataDirectory { static func resolve(env: [String: String], home: URL) -> URL }`. Usa `STRATA_DATA_DIR` y, si no está, `home/Library/Application Support/Strata`. Crea la carpeta.
  - `@MainActor @Observable final class AppModel`:
    - Estado: `store: StrataStore`, `collections: [CollectionRecord]`, `projects: [ProjectRecord]` (no archivados), `undoLabel: String?`, `redoLabel: String?`, `alert: AppAlert?`.
    - `init(dataDir: URL) throws`.
    - `func reload()`.
    - `func refreshIfChanged()`: compara con el último `data_version` visto y llama a `reload()` si cambió.
    - `func perform(_ action: (StrataStore) throws -> Void)`: ejecuta, recarga, actualiza las etiquetas y convierte errores en `alert`.
    - `func undo()` y `func redo()`.
  - `struct AppAlert: Identifiable { title: String; message: String }`.
  - `enum ErrorText { static func message(_ e: StrataError) -> String }`: texto en español para cada variante. `UndoConflict` → "No se puede deshacer: esto cambió después (por ejemplo, desde Claude vía MCP)."
  - `UndoCommands` (`Commands`): reemplaza `.undoRedo` con "Deshacer <etiqueta>" y "Rehacer <etiqueta>" (o "Deshacer" desactivado si no hay nada).
  - El temporizador de 1 s y `NSApplication.didBecomeActiveNotification` llaman a `refreshIfChanged()`.

- [ ] **Step 1: Tests** (Swift Testing, carpeta temporal y núcleo real)

```swift
@Test func external_write_triggers_reload()      // otro StrataStore (mismo dir) crea colección → refreshIfChanged() → collections.count == 1
@Test func no_reload_without_changes()            // contador de recargas no aumenta
@Test func undo_labels_track_actions()            // perform(crear colección) → undoLabel == "Crear colección"; undo() → redoLabel igual
@Test func undo_conflict_surfaces_message()       // user renombra; otro store edita la misma colección; undo() → alert con el texto de UndoConflict; undoLabel sigue igual
@Test func errors_become_alerts()                 // clave duplicada → alert, no throw
@Test func data_directory_resolution()
```

- [ ] **Step 2–4:** `scripts/test-app.sh`: primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(macos): modelo de la app, recarga por cambios externos y deshacer`.

---

### Task 5: Ventana y sidebar con tres estados

**Files:**
- Create: `apps/macos/Sources/StrataKit/SidebarModel.swift`, `apps/macos/Sources/StrataUI/{MainWindow.swift, Sidebar.swift, CollapsedBar.swift, WorkArea.swift}`
- Test: `apps/macos/Tests/StrataKitTests/SidebarModelTests.swift`

**Interfaces:**
- Produces:
  - `enum SidebarMode: String, Codable { case pinned, collapsed }`.
  - `@MainActor @Observable final class SidebarModel`:
    - `mode`, `isPeeking: Bool`.
    - `toggle()`: alterna el modo y quita el `peek`.
    - `hoverEntered()`: pone `isPeeking = true` solo si `mode == .collapsed`.
    - `hoverExited()`: quita el `peek`.
  - **`MainWindow`:**
    - `.windowStyle(.hiddenTitleBar)`; los semáforos quedan sobre la sidebar.
    - El fondo es el del espacio (Task 9; en esta task, un color fijo).
    - `WorkArea` es la tarjeta redondeada.
    - Con `collapsed` se ve `CollapsedBar` (52 pt): expandir, vistas y proyecto actual. La búsqueda y los pines llegan en el plan 4.
    - Con `isPeeking`, la sidebar completa se superpone flotando sobre el contenido, con sombra, sin desplazarlo.
  - **`Sidebar`**, de arriba abajo:
    - nombre del espacio y colección (en proyecto);
    - vistas;
    - zona del contenido propio del espacio (árbol en General);
    - `SpaceSelector` abajo (Task 6; en esta task, un hueco).
  - **Comando** "Mostrar/ocultar barra lateral" con ⌘\ en el menú Visualización.

- [ ] **Step 1: Tests**

```swift
@Test func toggle_switches_mode_and_clears_peek()
@Test func hover_peeks_only_when_collapsed()
```

- [ ] **Step 2–4:** Primero falla, luego pasa; `swift build` sin warnings.
- [ ] **Step 5:** Commit `feat(macos): ventana estilo Arc y sidebar con tres estados`.

---

### Task 6: Espacios: orden, selector, gestos y atajos

**Files:**
- Create: `apps/macos/Sources/StrataKit/{Space.swift, SpacesModel.swift, SwipeAccumulator.swift}`, `apps/macos/Sources/StrataUI/{SpaceSelector.swift, SwipeCatcher.swift}`
- Test: `apps/macos/Tests/StrataKitTests/{SpacesModelTests.swift, SwipeAccumulatorTests.swift}`

**Interfaces:**
- Produces:
  - **`Space`**: `enum Space: Hashable, Codable { case general; case project(id: String) }`. La propiedad `scope: String?` vale `nil` para General.
  - **`SpacesModel`** (`@MainActor @Observable`):
    - `ordered: [Space]`: General primero, luego los proyectos fijados en el orden de `list_projects`, y luego el resto. Se recalcula desde `AppModel.projects`.
    - `current: Space`.
    - `select(_:)`.
    - `selectNext()` y `selectPrevious()`: se detienen en los extremos, sin dar la vuelta. **[decisión de Claude]**
    - Si el espacio actual desaparece (proyecto archivado), `current` pasa a `.general`.
  - **`SwipeAccumulator`** (`struct`):
    - `mutating func feed(deltaX: CGFloat, deltaY: CGFloat, phase: SwipePhase) -> SwipeStep?`, con `SwipeStep { next, previous }` y `SwipePhase { began, changed, ended, momentum }`.
    - Suma solo cuando `|ΣdeltaX| > |ΣdeltaY|` y la fase no es `momentum`.
    - Emite una vez por gesto, al superar 80 pt.
    - Dedos hacia la izquierda (deltaX negativo, ya normalizado) emiten `next`.
  - **`SwipeCatcher`**:
    - `NSViewRepresentable` que intercepta `scrollWheel` sobre la sidebar y la barra plegada.
    - Normaliza con `isDirectionInvertedFromDevice` y alimenta el acumulador.
    - Deja pasar el evento cuando está sobre la fila del selector: ahí el gesto desplaza la fila. **[decisión de Claude]**
  - **`SpaceSelector`**:
    - General fijo a la izquierda.
    - Después, una fila con scroll horizontal de iconos (símbolo y clave), con el actual resaltado.
    - Clic para seleccionar.
  - **Comandos** ⌃⌘← y ⌃⌘→.

- [ ] **Step 1: Tests**

```swift
@Test func order_is_general_pinned_then_rest()
@Test func next_previous_stop_at_ends()
@Test func archived_current_falls_back_to_general()
@Test func swipe_emits_once_per_gesture()          // 3 deltas de -40 → un solo .next; nuevo began → puede emitir otro
@Test func swipe_ignores_vertical_and_momentum()
```

- [ ] **Step 2–4:** Primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(macos): selector de espacios, gestos y atajos`.

---

### Task 7: Espacio General: colecciones, proyectos, archivados y primer arranque

**Files:**
- Create: `apps/macos/Sources/StrataKit/{KeySuggester.swift, Symbols.swift, CollectionsModel.swift}`, `apps/macos/Sources/StrataUI/{CollectionTree.swift, CollectionSheet.swift, ProjectSheet.swift, SymbolPicker.swift, DeleteCollectionSheet.swift, ArchivedView.swift, FirstRunView.swift, GeneralSpace.swift}`
- Test: `apps/macos/Tests/StrataKitTests/{KeySuggesterTests.swift, CollectionsModelTests.swift, SymbolsTests.swift}`

**Interfaces:**
- Produces:
  - **`KeySuggester.suggest(name: String, taken: Set<String>) -> String`.**
    - Quita acentos y deja solo letras ASCII.
    - Prueba en orden:
      1. las iniciales de las palabras (2 a 4);
      2. las primeras 2, 3 y 4 letras de la primera palabra;
      3. las iniciales más una letra A–Z, si caben en 4.
    - Devuelve la primera que no está en `taken` y no es `GEN`. Si nada sirve, devuelve "".
  - **`Symbols`:**
    - `static let all: [String]`: unos 200 nombres de SF Symbols, todos válidos (`NSImage(systemSymbolName:)` no es nil).
    - `static func search(_ q: String) -> [String]`: subcadena sin distinguir mayúsculas.
  - **`CollectionsModel`** (`@MainActor @Observable`, sobre `AppModel`):
    - `tree: [(CollectionRecord, [ProjectRecord])]`.
    - `createCollection(name:symbol:color:)`, `rename`, `setSymbolAndColor`, `moveCollection(id:toIndex:)`.
    - `deleteCollection(id:moveProjectsTo:)`: si la colección tiene proyectos y `moveProjectsTo == nil`, no llama al núcleo y devuelve `.needsDestination`.
    - `createProject(collectionId:name:key:symbol:)`, `renameProject`, `setPinned`, `moveProject(id:toCollection:)`, `archiveProject`, `restoreProject`.
    - `archived: [ProjectRecord]`.
  - **Vistas:**
    - **`CollectionTree`** (sidebar de General): colecciones con disclosure y sus proyectos.
      - Menú contextual de colección: Renombrar, Símbolo y color…, Nueva colección, Eliminar….
      - Menú contextual de proyecto: Abrir, Renombrar, Fijar/Desfijar, Mover a colección ▸, Archivar.
      - Arrastrar un proyecto sobre una colección lo mueve; arrastrar colecciones las reordena.
    - **`ProjectSheet`:**
      - Campos: nombre, clave (se sugiere al escribir el nombre y es editable), símbolo y colección.
      - El selector de colección incluye "Nueva…", que muestra un campo de nombre y crea la colección antes que el proyecto.
      - Muestra los errores de clave del núcleo junto al campo.
    - **`DeleteCollectionSheet`:** elige la colección destino.
    - **`ArchivedView`** (vista "Archivados" de General): proyectos archivados con "Restaurar". Las tareas archivadas llegan en el plan 4.
    - **`FirstRunView`:** si no hay colecciones ni proyectos, General muestra "Empieza creando una colección o un proyecto" con dos botones.
    - **`GeneralSpace`**, vistas de la sidebar: Backlog, Tablero, Calendario, Fijadas, Notas y Archivados.
      - Solo Archivados es funcional en este plan.
      - Las demás muestran "Llega pronto" (planes 4 y 5).

- [ ] **Step 1: Tests**

```swift
@Test func suggest_key_from_name()                       // "Cliente X"→"CX"; "Strata"→"KA"; "Proyecto de mi casa"→"PDMC"; "Ñandú Éxito"→"NE"
@Test func suggest_key_avoids_taken_and_gen()            // taken ["CX"] para "Cliente X" → "CL"; "Gestión Eventos Nuevos" no devuelve "GEN"
@Test func symbols_are_valid_and_searchable()
@Test func delete_nonempty_collection_requires_destination() // .needsDestination, proyectos intactos; con destino → proyectos movidos, colección borrada
@Test func tree_groups_projects_by_collection_in_order()
@Test func archive_and_restore_project()
```

- [ ] **Step 2–4:** Primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(macos): espacio General con colecciones, proyectos y archivados`.

---

### Task 8: Espacio de proyecto: cabecera, pestañas y vistas por espacio

**Files:**
- Create: `apps/macos/Sources/StrataKit/{SpaceView.swift, ProjectHeaderModel.swift}`, `apps/macos/Sources/StrataUI/{ProjectSpace.swift, ProjectHeader.swift, ComingSoon.swift}`
- Test: `apps/macos/Tests/StrataKitTests/ProjectHeaderModelTests.swift`

**Interfaces:**
- Produces:
  - `enum SpaceView: String, Codable`, con los casos `board, calendar, context, notes` (proyecto) y `backlog, generalBoard, generalCalendar, pinned, generalNotes, archived` (General).
    - `static func defaults(for: Space) -> SpaceView`: `.board` en proyecto y `.backlog` en General.
    - `static func shortcutViews(for: Space) -> [SpaceView]`, que asigna ⌘1–4:
      - En proyecto: board, calendar, context, notes.
      - En General: backlog, generalBoard, generalCalendar, pinned.
  - **`ProjectHeaderModel.load(store:project:today:)`.** Expone:
    - `breadcrumb` ("Colección › Proyecto") y `symbol`;
    - `shortDescription`: la primera línea no vacía de `description_md`, sin marcas `#`, recortada a 140 caracteres;
    - `links`;
    - `summaryLine`: "N abiertas · M vencen esta semana";
    - `nextTask` ("CX-4 Título" o nil);
    - `progress`: done/total como `Double`, 0 si total es 0.
  - **`ProjectHeader`:**
    - Siempre visible arriba del área de trabajo.
    - Los enlaces son chips que abren el navegador con `NSWorkspace.open`.
  - **`ProjectSpace`:** pestañas Tablero, Calendario, Contexto y Notas (⌘1–4), con `ComingSoon` como contenido.
  - **Memoria de vista por espacio:** el `AppModel` guarda `lastView[Space]`, y cambiar de espacio restaura la última vista de ese espacio.

- [ ] **Step 1: Tests**

```swift
@Test func header_lines()                  // descripción "# Título\nSegunda" → "Título"; summaryLine con 3 abiertas y 1 esta semana
@Test func progress_handles_zero_total()
@Test func each_space_remembers_its_view()
@Test func shortcut_views_per_space()
```

- [ ] **Step 2–4:** Primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(macos): espacio de proyecto con cabecera y pestañas`.

---

### Task 9: Personalización visual por espacio

**Files:**
- Create: `apps/macos/Sources/StrataKit/ThemeEditor.swift`, `apps/macos/Sources/StrataUI/{ThemeBackground.swift, ThemePicker.swift, GrainTexture.swift}`
- Test: `apps/macos/Tests/StrataKitTests/ThemeEditorTests.swift`

**Interfaces:**
- Produces:
  - **`ThemeEditor`** (`@MainActor @Observable`), para un `Space`:
    - Estado: `draft: ThemeRecord`.
    - `setMode`.
    - `addColor(hex)`: como mucho 3; ignora un color repetido.
    - `removeColor(at:)`: mantiene al menos 1.
    - `setGrain(_:, committing: Bool)` y `setIntensity(_:, committing: Bool)`: recortan a 0…1. Solo con `committing == true` llaman a `set_theme`.
    - `setBackgroundNone()` y `setBackgroundColor(hex)`.
    - `setBackgroundImage(url:)`: lee los bytes y usa `import_attachment` con la extensión del archivo. Rechaza otras extensiones con un aviso.
    - Cualquier cambio que no sea de deslizador guarda de inmediato.
  - **`ThemeBackground`:**
    - Degradado lineal de los 1–3 colores (de arriba-izquierda a abajo-derecha), con opacidad `0.35 + 0.65 * intensity` sobre el fondo del sistema.
    - Grano: textura de ruido generada una vez (`GrainTexture`, 128×128 en mosaico) con opacidad `grain * 0.25`.
  - **Modo** Auto, Claro u Oscuro: `.preferredColorScheme` de la ventana, según el espacio actual.
  - **Fondo del área de trabajo:**
    - ninguno: `windowBackgroundColor`;
    - color;
    - imagen: relleno con aspecto y un velo `.regularMaterial`. El plan 4 hace translúcidas las columnas.
  - **`ThemePicker`:**
    - Popover desde el nombre del espacio en la sidebar.
    - Contenido: segmentado de modo, cuadrícula de 24 colores predefinidos, chips de los colores elegidos (clic para quitar), deslizadores de grano e intensidad, y fondo (Ninguno / Color / Imagen…). Imagen usa un `NSOpenPanel` con png, jpg, jpeg, heic y webp.

- [ ] **Step 1: Tests**

```swift
@Test func colors_between_one_and_three()
@Test func slider_commits_once_per_gesture()    // 20 setGrain(committing:false) + 1 committing:true → un único cambio en undo (undoLabel tras undo() vuelve al anterior)
@Test func image_background_copies_into_data_dir()
@Test func theme_is_per_space()                  // tema de General y de un proyecto independientes
```

- [ ] **Step 2–4:** Primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(macos): personalización visual por espacio`.

---

### Task 10: Volver donde lo dejaste

**Files:**
- Create: `apps/macos/Sources/StrataKit/Session.swift`
- Modify: `AppModel`, `MainWindow`
- Test: `apps/macos/Tests/StrataKitTests/SessionTests.swift`

**Interfaces:**
- Produces:
  - **`Session`:** `struct Session: Codable { var space: Space; var sidebar: SidebarMode; var views: [Space: SpaceView] }`, guardada como JSON en `ui_state` con la clave `"session"`. El plan 4 añade filtros, scroll y tarea abierta.
  - **Guardado:** `SessionStore.save(_:store:)` con un debounce de 0,5 s, y siempre al cerrar la app (`NSApplication.willTerminateNotification`).
  - **`SessionStore.restore(store:spaces:) -> Session`:**
    - Si el JSON falta o es inválido, devuelve los valores por defecto (General, `pinned`, vistas por defecto).
    - Si el espacio guardado ya no está en `spaces.ordered`, vuelve a General.
    - Una vista que no corresponde al espacio se sustituye por la de por defecto.
  - **Ventana:** el tamaño y la posición se guardan con `NSWindow.setFrameAutosaveName("StrataMain")`. Tamaño por defecto 1200×780.

- [ ] **Step 1: Tests**

```swift
@Test func session_roundtrip()
@Test func restore_falls_back_when_space_missing()   // proyecto archivado desde otro store → General
@Test func restore_ignores_corrupt_session()          // ui_state "session" = "{no json" → defaults, sin throw
@Test func invalid_view_for_space_uses_default()
```

- [ ] **Step 2–4:** Primero falla, luego pasa.
- [ ] **Step 5:** Commit `feat(macos): volver donde lo dejaste`.

---

### Task 11: Ajustes y prueba final de la app

**Files:**
- Create: `apps/macos/Sources/StrataKit/McpConfig.swift`, `apps/macos/Sources/StrataUI/{SettingsView.swift, RemindersSettings.swift, McpSettings.swift}`
- Test: `apps/macos/Tests/StrataKitTests/{McpConfigTests.swift, SettingsTests.swift}`

**Interfaces:**
- Produces:
  - **`McpConfig`**: `static func desktopJSON(binary: URL, dataDir: URL) -> String` y `static func claudeCodeCommand(binary: URL, dataDir: URL) -> String`.
    - El JSON es `{"mcpServers":{"strata":{"command":"<binary>","args":["--data-dir","<dataDir>"]}}}`, con formato legible y las rutas escapadas.
    - El comando es `claude mcp add strata -- '<binary>' --data-dir '<dataDir>'`, con las rutas entre comillas simples y las comillas internas escapadas.
    - El binario es `Bundle.main.bundleURL/Contents/MacOS/strata-mcp`. Si no existe (desarrollo con `swift run`), la pestaña muestra "Empaqueta la app con scripts/bundle-app.sh para obtener la ruta del servidor".
  - **`SettingsView`** (escena `Settings`, ⌘,), con dos pestañas:
    - **"Recordatorios":** hora global (0–23, por defecto 9) y recordatorio por defecto (Sin recordatorio / El día de fin / N días antes, 1–30). Llama a los setters del núcleo.
    - **"Claude (MCP)":** una explicación de una línea, los dos bloques en texto monoespaciado seleccionable y un botón "Copiar" por bloque (`NSPasteboard`).
  - El plan 5 añade la pestaña "Copias".

- [ ] **Step 1: Tests**

```swift
@Test func mcp_json_and_command_escape_paths()       // ruta con espacios y comillas
@Test func reminder_settings_roundtrip_through_model()
```

- [ ] **Step 2–4:**
  - `scripts/test-app.sh` en verde, `cargo test --workspace` en verde y `cargo clippy --workspace --all-targets -- -D warnings` limpio.
  - `scripts/bundle-app.sh` termina.
  - Lanzar `build/Strata.app` con `STRATA_DATA_DIR` temporal y comprobar que sigue vivo a los 3 s.
  - Medir el tiempo de arranque. Con `STRATA_LAUNCH_TIMING=1`, `StrataApp` escribe en stderr `launch-ready <ms>` (milisegundos desde el inicio del proceso) cuando la primera ventana aparece tras el primer `reload()`. Con 100 proyectos sembrados, el valor debe ser < 1000.
  - La revisión visual con capturas la hace el controlador al final del plan.
- [ ] **Step 5:** Commit `feat(macos): ajustes de recordatorios y bloque MCP`.

# Strata · Plan 3b: pulido visual de la base de macOS

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Que la base de macOS se sienta pulida y viva:
- Liquid Glass en los controles flotantes;
- animaciones en todas las transiciones;
- un selector de espacios con puntitos que se arrastra;
- colecciones con un icono común de color;
- un tablero alto;
- un selector de color continuo con contraste garantizado;
- la app en inglés y español.

**Architecture:**
- **Núcleo (Rust):** acepta un segundo formato de color (color del campo), devuelve códigos traducibles en lugar de frases (errores de validación, etiquetas de deshacer) y crea las fases por defecto en el idioma guardado.
- **`strata-ffi`:** expone todo eso.
- **`StrataKit`:** reúne la lógica que se prueba (`ThemeColor`, `Legibility`, `SpacePager`, `DotLayout`, `AppLanguage`, `ErrorText` por códigos).
- **`StrataUI`:** solo presenta. Usa `glassEffect` de macOS 26.

**Tech Stack:**
- Rust: `strata-core` y `strata-ffi` (UniFFI), sin crates nuevos.
- Swift 6.2 / SwiftUI / AppKit con macOS 26 como mínimo.
- Catálogos `.xcstrings` de SwiftPM.
- Swift Testing.

**Spec:** `docs/specs/2026-12-10-strata-pulido-visual-design.md`. Complementa a `docs/specs/2026-12-09-strata-design.md`, y donde se contradicen manda el primero.

**Bocetos aprobados:** `.superpowers/brainstorm/783-1796925840/content/ventana.html` y `color-v2.html`. El borde gris de la tarjeta en `ventana.html` viene de la plantilla de bocetos, no del diseño.

## Global Constraints

- **macOS 26 como mínimo** (`platforms: [.macOS(.v26)]`). Liquid Glass del sistema (`glassEffect`, `GlassEffectContainer`). Nada de imitarlo con materiales.
- **Sin vidrio:** el elemento seleccionado de la sidebar y la tarjeta del área de trabajo. La selección es un relleno blanco: ~55 % de opacidad sobre fondo claro y ~20 % sobre fondo oscuro, sin borde. La tarjeta no lleva borde, solo una sombra muy suave.
- **Animaciones:** ≤ 0,45 s, sin bloquear nunca la entrada del usuario. Si está activo "Reducir movimiento", los desplazamientos pasan a ser fundidos cortos.
- **Contraste del texto de la sidebar** ≥ 4.5:1 y del texto secundario ≥ 3:1, sea cual sea el tema.
- **Cambio de modo:** ver un tema en Claro u Oscuro (también cuando el sistema cambia en Auto) **nunca escribe en la base de datos ni crea pasos de deshacer**.
- **Idioma base:** inglés (`defaultLocalization: "en"`), con traducción completa al español. Todo texto de la interfaz va en un catálogo, sin textos fijos en el código. Los datos del usuario no se traducen.
- **Servidor MCP:** sigue respondiendo en inglés.
- **No hacer push** a GitHub hasta que el usuario lo diga. Se trabaja en la rama `feat/macos-pulido`.
- **Comandos:**
  - núcleo: `cargo test --workspace`;
  - tras tocar `strata-ffi`: `./scripts/build-core.sh`, que regenera el XCFramework y los enlaces;
  - app: `./scripts/test-app.sh`.

  Si los tests de `strata-mcp` fallan con `NotFound` al lanzar el binario, es caché vieja de cuando la carpeta se llamaba `kanstra`: `cargo clean -p strata-mcp`.

## Review Focus

1. **Un hex guardado antes de este plan (p. ej. `#4A4E69`) o un hex escrito a mano muy oscuro en modo Claro:** debe leerse siempre con contraste ≥ 4.5:1. Se prueba en Task 7 (`legibility_holds_for_every_stored_form`).
2. **Pasar de Claro a Oscuro, o que el sistema cambie en Auto:** el tema se ve en su versión profunda y la etiqueta de deshacer no cambia. Se prueba en Task 8 (`rendering_in_another_scheme_writes_nothing`).
3. **Un gesto que va y vuelve sin soltar, o que llega al primer o último espacio:** no cambia de espacio y no salta. Se prueba en Task 13 (`back_and_forth_cancels`, `edges_resist_and_never_step`).
4. **Un código de error o una etiqueta de deshacer que la app no conoce** (filas antiguas en español, códigos nuevos del núcleo): se muestran tal cual, nunca vacíos ni con la clave cruda del catálogo. Se prueba en Task 6 (`unknown_codes_fall_back_to_text`).
5. **50 proyectos en el selector:** caben o se desplazan, y el actual siempre queda visible. Se prueba en Task 12 (`many_dots_scroll_and_keep_current_visible`).

---

### Task 1: Núcleo: colores del campo

**Files:**
- Modify: `crates/strata-core/src/model/mod.rs` (`validate_color`), `crates/strata-core/src/model/theme.rs`
- Test: `crates/strata-core/tests/t13_notes_theme.rs`

**Interfaces:**
- Produces: `Theme.colors` y `Background::Color` aceptan `#RRGGBB` o `field:<H>,<V>`:
  - `H` es un entero de 0 a 359;
  - `V` es un decimal de 0 a 1, con 1 o 2 decimales o sin ellos (`field:220,0.3`, `field:0,1`).

  `pub fn validate_theme_color(s: &str) -> Result<()>` en `model/theme.rs`. `validate_color` (para colecciones, fases y etiquetas) sigue aceptando **solo** hex.
- Produces: `Theme::default().colors == vec!["field:232,0.55"]`.

- [ ] **Step 1: Tests que fallan**
  - `theme_accepts_field_colors`: `set_theme` con `colors: ["field:220,0.3", "#3FA7D6", "field:0,1"]` y `background: Color("field:10,0")` se guarda y se lee igual.
  - `theme_rejects_bad_field_colors`: `field:360,0.5`, `field:-1,0.5`, `field:20,1.5`, `field:20`, `field:a,b` y `field:20,0.333` dan `Error::Validation`.
  - `default_theme_is_a_field_color`: `store.theme(Scope::General)` sin tema guardado devuelve `colors == ["field:232,0.55"]`.
  - `collection_color_still_hex_only`: `create_collection` con `color: "field:20,0.5"` da `Error::Validation`.
- [ ] **Step 2:** `cargo test -p strata-core --test t13_notes_theme`. Deben fallar los 4 tests nuevos.
- [ ] **Step 3:** Implementar `validate_theme_color`, usarlo en `check_theme_values` para `colors` y `Background::Color`, y cambiar `Theme::default`. Corregir los comentarios `/// #RRGGBB` de `Theme` y `Background`.
- [ ] **Step 4:** `cargo test --workspace`, todo en verde. Los tests de `strata-mcp` que comprueban el tema por defecto se actualizan al nuevo valor.
- [ ] **Step 5: Commit** `feat(core): colores del campo en los temas`

### Task 2: Núcleo: errores de validación con código

**Files:**
- Create: `crates/strata-core/src/invalid.rs`
- Modify: `crates/strata-core/src/error.rs`, `crates/strata-core/src/lib.rs` y cada sitio que hoy hace `Error::Validation(...)` (58 en `src/`)
- Test: `crates/strata-core/tests/t19_codes.rs` (nuevo)

**Interfaces:**
- Produces:
  ```rust
  pub struct Invalid { pub code: &'static str, pub args: Vec<String> }
  impl Invalid { pub fn english(&self) -> String }   // texto en inglés para MCP y logs
  pub const INVALID_CODES: &[&str];                 // todos los códigos, para tests y catálogos
  ```
  `Error::Validation(Invalid)` muestra (Display) `validation error: {english}`. Hay un helper `pub(crate) fn invalid(code: &'static str, args: impl IntoIterator<Item = impl ToString>) -> Error`.
- **Códigos:** un código por mensaje distinto que hoy existe, en `snake_case` con prefijo de entidad. Por ejemplo, `theme.colors_count` (sin args), `theme.range` (`[field]`), `attachment.not_found` (`[path]`) y `color.invalid` (`[value]`). El texto en inglés es el mensaje actual, con los args en su sitio.

- [ ] **Step 1: Tests que fallan**
  - `every_code_has_english_text`: para cada `c` de `INVALID_CODES`, `Invalid { code: c, args: vec!["x".into(); 3] }.english()` no está vacío, no contiene `{` y no es igual a `c`.
  - `codes_are_unique`: `INVALID_CODES` no tiene repetidos.
  - `theme_error_carries_code`: `set_theme` con 0 colores da `Error::Validation(i)` con `i.code == "theme.colors_count"` y `i.english() == "theme needs 1 to 3 colors"`.
  - `display_keeps_english_message`: `err.to_string() == "validation error: theme needs 1 to 3 colors"`.
- [ ] **Step 2:** `cargo test -p strata-core --test t19_codes`. Debe fallar porque no compila.
- [ ] **Step 3:** Implementar `invalid.rs` (una tabla `match` de código → plantilla en inglés) y convertir los 58 sitios. Los tests que comparan el texto del error se ajustan a `.code`.
- [ ] **Step 4:** `cargo test --workspace`, en verde. Los tests de `strata-mcp` que comprueban los mensajes en inglés deben seguir pasando sin cambiar el texto esperado.
- [ ] **Step 5: Commit** `refactor(core): errores de validación con código`

### Task 3: Núcleo: etiquetas de deshacer con código

**Files:**
- Modify: `crates/strata-core/src/write.rs`, `crates/strata-core/src/undo.rs` y cada `self.write("…")` (44 sitios)
- Test: `crates/strata-core/tests/t10_undo.rs`

**Interfaces:**
- Produces:
  - `pub const UNDO_CODES: &[&str]`, un código por etiqueta actual (`collection.create`, `task.move`, `theme.set`…).
  - `write(label: &'static str, …)` recibe un código.
  - Un grupo de deshacer guarda `undo:<code>` y uno de rehacer, `redo:<code>`, sustituyendo a `Deshacer: …` y `Rehacer: …`.
  - `undo_label()` y `redo_label()` devuelven lo guardado tal cual: un código nuevo o el texto en español de una fila antigua.
  - `pub fn undo_english(code: &str) -> Option<String>`.
- La columna `undo_groups.label` no cambia y no hay migración.

- [ ] **Step 1: Tests que fallan**
  - `labels_are_codes`: después de `create_collection`, `undo_label() == Some("collection.create")`.
  - `undo_of_label_is_prefixed`: después de `create_collection` y `undo()`, `redo_label() == Some("collection.create")`. Además, la fila del grupo de deshacer guarda `undo:collection.create`; se lee con SQL directo, como ya hacen otros tests de `t10_undo.rs`.
  - `old_text_labels_pass_through`: un `INSERT` manual de un grupo con la etiqueta `Crear tarea` hace que `undo_label() == Some("Crear tarea")`.
  - `every_undo_code_has_english`: `undo_english(c)` es `Some` para cada `c` de `UNDO_CODES`.
- [ ] **Step 2:** `cargo test -p strata-core --test t10_undo`. Deben fallar.
- [ ] **Step 3:** Implementar. Las etiquetas de prueba `"x"` y `"roto"` de los tests pasan a un código de prueba que `UNDO_CODES` no necesita incluir.
- [ ] **Step 4:** `cargo test --workspace`, en verde.
- [ ] **Step 5: Commit** `refactor(core): etiquetas de deshacer con código`

### Task 4: Núcleo: idioma guardado y fases por defecto

**Files:**
- Modify: `crates/strata-core/src/model/phase.rs` (`DEFAULT_PHASES`, `default_phases`, `seed_general`), `crates/strata-core/src/db.rs` (`Store::open`)
- Test: `crates/strata-core/tests/t05_phases.rs`, `t01_open.rs`

**Interfaces:**
- Produces:
  - `pub enum Locale { En, Es }`, que se serializa como `"en"` y `"es"`.
  - El ajuste `app.locale`.
  - `pub fn open_with_locale(dir: &Path, origin: Origin, locale: Option<Locale>) -> Result<Store>`. Si recibe `Some`, guarda `app.locale` **antes** de sembrar General.
  - `Store::open(dir, origin)` equivale a `open_with_locale(dir, origin, None)`.
  - `pub fn locale(&self) -> Result<Locale>`, con `En` por defecto.
- Nombres por defecto:
  - En: `To do`, `In progress`, `Done`.
  - Es: `Por hacer`, `En curso`, `Hecho`.

  Los colores y `done` no cambian.

- [ ] **Step 1: Tests que fallan**
  - `fresh_store_seeds_english_phases`: `open` en una carpeta vacía crea en General `["To do", "In progress", "Done"]`.
  - `spanish_locale_seeds_spanish_phases`: `open_with_locale(…, Some(Locale::Es))` en una carpeta vacía crea `["Por hacer", "En curso", "Hecho"]`. Un `create_project` posterior también.
  - `locale_does_not_rename_existing_phases`: se abre con `Es`, se cierra y se reabre con `En`. Las fases de General siguen en español y `locale() == En`.
  - `mcp_store_uses_stored_locale`: con `app.locale = es` guardado, `open(…, Origin::Mcp)` y `create_project` crean fases en español.
- [ ] **Step 2:** `cargo test -p strata-core --test t05_phases --test t01_open`. Deben fallar.
- [ ] **Step 3:** Implementar. Los tests que esperan `Por hacer` en un almacén recién abierto pasan a esperar `To do`.
- [ ] **Step 4:** `cargo test --workspace`, en verde.
- [ ] **Step 5: Commit** `feat(core): idioma guardado para las fases por defecto`

### Task 5: Puente FFI con códigos, violaciones e idioma

**Files:**
- Modify: `crates/strata-ffi/src/lib.rs`
- Test: `crates/strata-ffi/tests/t01_ffi.rs`

**Interfaces:**
- Consumes: Tasks 1–4.
- Produces (Swift lo ve con los nombres de UniFFI):
  - `StrataError::Validation { code: String, args: Vec<String>, message: String }`, donde `message` es el texto en inglés.
  - `StrataError::RuleViolation { violations: Vec<ViolationRecord> }`, con:
    ```rust
    enum ViolationRecord { OnlyFrom { allowed: Vec<String> }, WipLimit { limit: u32 },
                           MissingField { field: String /* "assignee"|"start_date"|"due_date" */ },
                           PendingDependencies { count: u32 } }
    ```
  - `StrataStore::open(data_dir: String, locale: Option<String>)`, donde `"en"`, `"es"` o `nil` conserva lo guardado y otro valor da `Validation` con el código `locale.invalid`.
  - `StrataStore::locale() -> String`.
  - Las etiquetas de deshacer pasan tal cual, con el código o el texto antiguo.

- [ ] **Step 1: Tests que fallan**
  - `validation_has_code_and_english`: un tema sin colores da `Validation { code == "theme.colors_count", message == "theme needs 1 to 3 colors" }`.
  - `rule_violation_is_structured`: una fase con `wip_limit = 0` y una tarea movida a ella dan `RuleViolation { violations: [WipLimit { limit: 0 }] }`.
  - `open_with_locale_es`: abrir en una carpeta vacía con `Some("es")` hace que `locale() == "es"` y que las fases de General estén en español.
- [ ] **Step 2:** `cargo test -p strata-ffi`. Deben fallar.
- [ ] **Step 3:** Implementar. Añadir `INVALID_CODES` y `UNDO_CODES` como funciones exportadas (`invalid_codes() -> Vec<String>` y `undo_codes() -> Vec<String>`), para que el test de catálogo de la Task 6 los compare.
- [ ] **Step 4:** `cargo test --workspace` y luego `./scripts/build-core.sh`. Tienen que terminar sin errores y la app compilar después de ajustar las llamadas a `open` (`AppModel.init`) y a `ErrorText`.
- [ ] **Step 5: Commit** `feat(ffi): códigos de error, violaciones e idioma`

### Task 6: macOS 26, catálogos e idioma de la app

**Files:**
- Modify: `apps/macos/Package.swift` (`.macOS(.v26)`, `defaultLocalization: "en"` y `resources: [.process("Localizable.xcstrings")]` en StrataKit y StrataUI)
- Create: `apps/macos/Sources/StrataKit/Localizable.xcstrings`, `apps/macos/Sources/StrataUI/Localizable.xcstrings`, `apps/macos/Sources/StrataKit/AppLanguage.swift`, `apps/macos/Sources/StrataUI/GeneralSettings.swift`
- Modify: `ErrorText.swift`, `SpaceView.swift`, `UndoCommands.swift`, `SettingsView.swift`, `AppModel.swift` (`init` pasa el idioma a `open`) y **todos** los textos visibles de `Sources/` (menús, alertas, ayudas, hojas, vistas, Ajustes)
- Test: `apps/macos/Tests/StrataKitTests/LocalizationTests.swift`, `SessionTests.swift`

**Interfaces:**
- Produces:
  ```swift
  public enum AppLanguage: String, CaseIterable { case system, english = "en", spanish = "es" }
  extension AppLanguage {
      static func current(defaults: UserDefaults = .standard) -> AppLanguage          // lee AppleLanguages propio
      static func effective(preferred: [String] = Locale.preferredLanguages) -> String // "en" | "es"
      func apply(defaults: UserDefaults = .standard)  // escribe o borra AppleLanguages de la app
  }
  public enum ErrorText { static func message(_ e: StrataError) -> String }   // por código, del catálogo
  public enum UndoText { static func label(_ raw: String) -> String }         // código → catálogo; desconocido → raw
  ```
- Claves del catálogo:
  - errores: `error.<code>`, con los args como `%@` en orden;
  - deshacer: `undo.<code>`;
  - reglas: `rule.only_from`, `rule.wip_limit`, `rule.missing.<field>` y `rule.pending_dependencies`.
- **Ajustes:** una pestaña nueva, "General" / "General", con **Idioma: Sistema · English · Español**. Al cambiarlo se llama a `apply()` y aparece una alerta con **Reiniciar ahora** / **Más tarde**. Reiniciar relanza la app.

- [ ] **Step 1: Tests que fallan**
  - `effective_language`: `effective(preferred: ["es-MX"]) == "es"`, `["fr", "es"] == "es"`, `["fr"] == "en"` y `["en-GB", "es"] == "en"`.
  - `apply_and_read_back`: con un `UserDefaults(suiteName:)` de prueba, `AppLanguage.spanish.apply(defaults: d)` hace que `current(defaults: d) == .spanish`, y `.system.apply` borra la clave.
  - `catalog_covers_core_codes`: cada código de `invalidCodes()` y `undoCodes()` tiene clave `error.*` o `undo.*` en el catálogo de StrataKit. Se comprueba leyendo el JSON del `.xcstrings` desde `Bundle.module`.
  - `catalog_is_fully_translated`: en los dos catálogos, cada clave tiene `en` y `es` con estado `translated`.
  - `unknown_codes_fall_back_to_text`: `UndoText.label("Crear tarea") == "Crear tarea"`, `UndoText.label("collection.create")` no empieza por `undo.` y `ErrorText.message(.validation(code: "nope", args: [], message: "boom")) == "boom"`.
  - Cambiar `saver_applies_and_saves_changes` para que espere con sondeo hasta que se cumpla la condición, como mucho 2 s, en lugar de dormir 300 ms fijos.
- [ ] **Step 2:** `./scripts/test-app.sh`. Deben fallar.
- [ ] **Step 3:** Implementar. Pasar cada texto a `String(localized:bundle: .module)` en StrataKit y a `Text("…", bundle: .module)` / `LocalizedStringKey` en StrataUI, con su traducción al español. Los nombres de las vistas (`SpaceView.title`) salen del catálogo. Las fechas y los números se formatean con `Locale(identifier: AppLanguage.effective(...))`.
- [ ] **Step 4:** `./scripts/test-app.sh`, en verde. Abrir la app con `-AppleLanguages '(en)'` y con `'(es)'` y comprobar que la interfaz cambia entera, sin textos mezclados. Revisar los menús y Ajustes.
- [ ] **Step 5: Commit** `feat(macos): inglés y español`

### Task 7: `ThemeColor` y `Legibility`

**Files:**
- Create: `apps/macos/Sources/StrataKit/ThemeColor.swift`, `apps/macos/Sources/StrataKit/Legibility.swift`
- Test: `apps/macos/Tests/StrataKitTests/ThemeColorTests.swift`, `LegibilityTests.swift`

**Interfaces:**
- Produces:
  ```swift
  public struct RGB: Equatable, Sendable { public var r, g, b: Double }   // 0...255
  public enum ThemeColor: Equatable, Sendable {
      case field(hue: Double, vividness: Double)   // hue 0..<360, vividness 0...1 (0 = vivo, 1 = suave)
      case exact(hex: String)                      // "#RRGGBB"
      public init?(stored: String)                 // "#…" (3 o 6) | "field:H,V"
      public var stored: String                    // "field:220,0.30" (H entero, V con 2 decimales) | "#3FA7D6"
      public func rgb(dark: Bool) -> RGB
      public var fieldPosition: (hue: Double, vividness: Double)  // de un exact: tono HSL y 1 − saturación, con V limitado a 0.03…0.97
      public static func legacy(hex: String) -> ThemeColor        // hex guardado antes del plan → .field en su posición
  }
  public enum Legibility {
      public static func ratio(_ a: RGB, _ b: RGB) -> Double       // WCAG 2.x
      public struct Result: Equatable { public var darkText: Bool; public var shown: [RGB]; public var adjusted: Bool }
      public static func resolve(_ colors: [ThemeColor], intensity: Double, dark: Bool) -> Result
      public static func isOutOfRange(_ c: ThemeColor, dark: Bool) -> Bool  // exacto con luminancia < 0.25 en claro o > 0.35 en oscuro
  }
  ```
- Fórmulas (los valores del boceto aprobado; el diseño permite afinarlos si se siguen cumpliendo los tests):
  - **Color del campo:** HSL con `S = 90 − V·55` %.
    - Claro: `L = 62 + V·22` %.
    - Oscuro: `L = 46 − V·16` %.
  - **Intensidad `k`:** `mostrado = color·k + base·(1−k)`.
    - Base clara: `(246, 245, 249)`.
    - Base oscura: `(28, 28, 32)`.
  - **Contraste:** el texto es `(29, 29, 31)` o blanco, el que dé más contraste con la media de `shown`. Mientras el contraste sea < 4.5, los colores mostrados se mezclan un 5 % hacia el extremo opuesto al texto, con un máximo de 40 pasos.
  - Un color exacto ignora `dark` en `rgb(dark:)`.

- [ ] **Step 1: Tests que fallan**
  - `stored_round_trip`: `ThemeColor(stored: "field:220,0.3")?.stored == "field:220,0.30"`, `ThemeColor(stored: "#3fa7d6")?.stored == "#3FA7D6"`, `ThemeColor(stored: "#abc")?.stored == "#AABBCC"` y `ThemeColor(stored: "field:400,0.2") == nil`.
  - `ratio_extremes`: `ratio(black, white) == 21` (±0.01) y `ratio(x, x) == 1`.
  - `field_ranges_follow_mode`: para un barrido de tono (0…350, paso 10) y viveza (0…1, paso 0.1), la claridad HSL de `rgb(dark: false)` está entre 62 y 84 % y la de `rgb(dark: true)` entre 30 y 46 % (±0.5).
  - `exact_ignores_mode`: `.exact("#3FA7D6").rgb(dark: true) == .rgb(dark: false)`.
  - `legibility_holds_for_every_stored_form`: para cada combinación de colores (barrido del campo, `#000000`, `#FFFFFF`, `#4A4E69`, `#F2E6D0`, `legacy("#1E3A5F")`), de intensidad (0, 0.5, 1) y de modo, `ratio(media(shown), texto) ≥ 4.5`.
  - `pastel_in_light_gets_dark_text`: `resolve([.field(hue: 220, vividness: 0.3)], intensity: 0.6, dark: false).darkText == true` y `adjusted == false`.
  - `out_of_range_flags`: `isOutOfRange(.exact("#1E3A5F"), dark: false) == true`, `isOutOfRange(.exact("#1E3A5F"), dark: true) == false` y `isOutOfRange(.field(hue: 10, vividness: 0.5), dark: false) == false`.
- [ ] **Step 2:** `swift test --package-path apps/macos --filter "ThemeColorTests|LegibilityTests"`. Deben fallar.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** Repetir el comando del Step 2. Tiene que pasar.
- [ ] **Step 5: Commit** `feat(macos): colores del campo y contraste garantizado`

### Task 8: `ThemeEditor` para el campo continuo

**Files:**
- Modify: `apps/macos/Sources/StrataKit/ThemeEditor.swift`
- Test: `apps/macos/Tests/StrataKitTests/ThemeEditorTests.swift`

**Interfaces:**
- Consumes: Task 7.
- Produces (se quitan `palette`, `addColor` y `removeColor(at:)`):
  ```swift
  public var colors: [ThemeColor]                       // del draft; los hex sin prefijo se leen con ThemeColor.legacy
  public func rendered(dark: Bool) -> Legibility.Result // solo lectura, no escribe
  public func moveSet(dHue: Double, dVividness: Double, committing: Bool)  // mueve todos los .field (los .exact no)
  public func movePoint(_ index: Int, to: (hue: Double, vividness: Double), committing: Bool) // pasa a .field
  public func addHarmonized()          // máx. 3: tono del principal ±32° (+ el 2.º, − el 3.º), viveza +0.35 limitada a 0.95
  public func removeLast()             // mín. 1
  public func setExact(_ index: Int, hex: String) -> Bool  // false y sin escribir si no es hex válido
  public func setBackgroundField(hue: Double, vividness: Double, committing: Bool)
  public static let quickHues: [Double] = [0, 22, 43, 108, 162, 198, 223, 270, 317]
  public func rotate(toHue: Double)    // el principal toma ese tono y los demás conservan su distancia
  public static let defaultTheme       // colors: ["field:232,0.55"]
  public func preview(of space: Space) -> ThemeRecord   // tema de otro espacio, solo lectura (Task 13)
  ```
  Al escribir, `draft.colors` se guarda con `ThemeColor.stored`. Un gesto entero (`committing: false` … `commitGesture()`) es un único paso de deshacer, como hoy.

- [ ] **Step 1: Tests que fallan** (contra el núcleo real, como los tests actuales)
  - `legacy_hex_reads_as_field`: con un tema guardado `["#4A4E69"]`, `editor.colors.first` es `.field` y su `rgb(dark: false)` tiene una claridad de 62 a 84 %.
  - `rendering_in_another_scheme_writes_nothing`: se guarda `app.undoLabel`, se llaman `rendered(dark: true)` y `rendered(dark: false)`, se recarga, y `app.undoLabel` no cambia y el tema guardado es idéntico.
  - `move_set_is_one_undo_step`: tres `moveSet(…, committing: false)` y después `commitGesture()` dejan el `undoLabel` como la etiqueta traducida de `theme.set`. Un solo `undo()` devuelve el tema anterior.
  - `move_set_keeps_exact`: con `["field:200,0.3", "#3FA7D6"]`, `moveSet(dHue: 20, …)` cambia el primero a tono 220 y deja `#3FA7D6`.
  - `set_exact_validates`: `setExact(0, hex: "zz")` devuelve `false` y no cambia el `undoLabel`. `setExact(0, hex: "3fa7d6")` devuelve `true` y guarda `#3FA7D6`.
  - `harmonized_add_and_limits`: `addHarmonized()` dos veces sobre `field:200,0.3` da `field:232,0.65` y `field:168,0.65`. Una tercera vez no hace nada, y `removeLast()` con un solo color tampoco.
- [ ] **Step 2:** `swift test --package-path apps/macos --filter ThemeEditorTests`. Deben fallar.
- [ ] **Step 3:** Implementar y adaptar los tests anteriores que usaban la paleta.
- [ ] **Step 4:** `./scripts/test-app.sh`, en verde.
- [ ] **Step 5: Commit** `feat(macos): editor de tema con campo continuo`

### Task 9: Selector de color (vista)

**Files:**
- Create: `apps/macos/Sources/StrataUI/ColorField.swift`, `apps/macos/Sources/StrataUI/HexField.swift`
- Modify: `apps/macos/Sources/StrataUI/ThemePicker.swift`, `ThemeBackground.swift`, `GrainTexture.swift` (solo si hace falta)

**Interfaces:**
- Consumes: Task 8 (`moveSet`, `movePoint`, `addHarmonized`, `removeLast`, `setExact`, `rotate`, `rendered`, `quickHues`).
- **`ColorField`:**
  - Dibuja una rejilla de 22 × 11 puntitos de guía con `Canvas`, en los colores del modo que se ve. Encima, un punto de 38 pt para el principal y de 22 pt para los secundarios, con un borde blanco de 3 pt.
  - Al arrastrar el principal se llama a `moveSet`, al arrastrar un secundario a `movePoint` y al soltar a `commitGesture`.
  - Un clic en un espacio vacío del campo mueve el principal allí.
- **`HexField`:**
  - Un `TextField` monoespaciado por color, que muestra `stored` en hex y se confirma con Intro.
  - Si `setExact` devuelve `false`, el borde se pone rojo hasta la siguiente edición.
  - Lleva un botón que abre `NSColorPanel` para ese color. Cada cambio del panel llama a `setExact` y se confirma al cerrar el panel o cuando lleva 0,3 s sin cambios: un único paso de deshacer.
- **`ThemeBackground`:** dibuja el degradado con `rendered(dark:)`.shown, según el esquema efectivo del entorno.
- **Orden del popover:**
  1. el modo, en un control segmentado;
  2. `ColorField`;
  3. − / ＋;
  4. los círculos de `quickHues`, que llaman a `rotate`;
  5. intensidad y grano;
  6. «Color exacto» con los `HexField`;
  7. el aviso de `isOutOfRange`, con el texto del diseño §5.6.7 en el catálogo;
  8. el fondo del área de trabajo, con ninguno, color (un `ColorField` de un punto que llama a `setBackgroundField`) o imagen.

- [ ] **Step 1:** Implementar las vistas.
- [ ] **Step 2:** `./scripts/test-app.sh`, en verde. Abrir la app con `./scripts/bundle-app.sh` y comprobar:
  - arrastrar los puntos;
  - ＋ y −;
  - pasar de Claro a Oscuro: el tono se mantiene y cambia de claro a profundo;
  - escribir `#1E3A5F` en Claro: aparece el aviso y el texto sigue legible;
  - un código inválido pone el borde en rojo;
  - el panel de macOS;
  - ⌘Z después de cada gesto deshace ese gesto completo.
- [ ] **Step 3: Commit** `feat(macos): selector de color continuo`

### Task 10: Vidrio, sidebar y superficies

**Files:**
- Modify: `apps/macos/Sources/StrataUI/MainWindow.swift`, `Sidebar.swift`, `CollapsedBar.swift`, `WorkArea.swift`, `SpaceViewsList.swift`
- Create: `apps/macos/Sources/StrataUI/SearchField.swift`, `apps/macos/Sources/StrataUI/Toast.swift`

**Interfaces:**
- Consumes: Task 8 (`rendered(dark:)`.darkText).
- Requisitos:
  - **Fila de los semáforos:** a la derecha va un botón de vidrio `sidebar.left` que llama a `sidebar.toggle()`. La barra plegada muestra el mismo botón arriba.
  - **`SearchField`:** un campo de vidrio con «Search» / «Buscar» y ⌘K. Un clic muestra durante 1,5 s el `Toast` «Coming soon» / «Próximamente». Sin hojas ni ventanas.
  - **Vidrio:** la búsqueda, el botón, la barra del selector, la barra plegada y la sidebar flotante usan `glassEffect`. Los controles vecinos van en un `GlassEffectContainer`.
  - **Esquema del bloque de la sidebar:** el `colorScheme` de la sidebar, la barra plegada y la sidebar flotante es `.light` si `darkText`, y `.dark` si no.
  - **Selección:** la fila seleccionada de `SpaceViewsList` tiene un relleno blanco al 55 % (esquema claro) o al 20 % (oscuro), sin borde.
  - **`WorkArea`:** se quita el `strokeBorder` y se añade una sombra de `opacity 0.08` y `radius 10`.
  - En un proyecto no se dibujan secciones vacías de Fijadas ni Etiquetas.
  - **Sidebar flotante:** conserva su propia copia del degradado (`ThemeBackground`) bajo el vidrio, para que el texto siga sobre el degradado.
  - **Tarjeta con fondo de color:** su texto sigue `Legibility.resolve([fondo], intensity: 1, dark:)`: oscuro o claro, con el fondo ajustado al mostrarlo. Con imagen, las columnas son translúcidas, como en el diseño v1.

- [ ] **Step 1:** Implementar.
- [ ] **Step 2:** `./scripts/test-app.sh`, en verde. Abrir la app y comprobar:
  - el vidrio en esos 5 sitios y en ningún otro;
  - que la tarjeta no tiene borde;
  - que el botón y ⌘\ hacen lo mismo;
  - el toast de la búsqueda;
  - un tema pastel (texto oscuro) y uno profundo (texto claro);
  - que los dos modos se leen bien también en la sidebar flotante.
- [ ] **Step 3: Commit** `feat(macos): vidrio y sidebar con botón y búsqueda`

### Task 11: Colecciones con icono común y cabecera de una línea

**Files:**
- Modify: `apps/macos/Sources/StrataUI/CollectionTree.swift`, `CollectionSheet.swift`, `apps/macos/Sources/StrataKit/CollectionsModel.swift`, `apps/macos/Sources/StrataUI/ProjectHeader.swift`, `apps/macos/Sources/StrataKit/ProjectHeaderModel.swift`
- Test: `apps/macos/Tests/StrataKitTests/CollectionsModelTests.swift`, `ProjectHeaderModelTests.swift`

**Interfaces:**
- Produces:
  - `createCollection(name: String, color: String) -> StrataError?`, que guarda `symbol: CollectionsModel.defaultSymbol`.
  - `setColor(id: String, color: String) -> StrataError?`, que sustituye a `setSymbolAndColor`.
  - `ProjectHeaderModel.compactSummary: String`: «N open · M due this week» / «N abiertas · M vencen esta semana», sin la siguiente tarea.

- [ ] **Step 1: Tests que fallan**
  - `create_collection_uses_default_symbol`: `createCollection(name: "Trabajo", color: "#7A5BD6")` crea una colección con `symbol == CollectionsModel.defaultSymbol`.
  - `set_color_keeps_symbol`: `setColor` cambia solo el color.
  - `compact_summary`: con 3 tareas abiertas y 1 que vence esta semana, el valor en inglés es `"3 open · 1 due this week"`. Se fuerza el idioma con el bundle `en` del catálogo.
- [ ] **Step 2:** `swift test --package-path apps/macos --filter "CollectionsModelTests|ProjectHeaderModelTests"`. Deben fallar.
- [ ] **Step 3:** Implementar:
  - Colecciones en el árbol: la cabecera de sección «Collections» / «Colecciones», y cada colección con `folder.fill` en su color.
  - La hoja de colección pide solo el nombre y el color.
  - `ProjectHeader` va en una línea (icono, colección › proyecto, `compactSummary` y la barra de progreso de 90 pt). Un clic en el nombre abre un popover con la descripción, los enlaces y «Next: …» / «Siguiente: …».
  - En General, la cabecera es «General › vista».
- [ ] **Step 4:** `./scripts/test-app.sh`, en verde. Comprobar en la app que el tablero empieza justo bajo la cabecera.
- [ ] **Step 5: Commit** `feat(macos): colecciones con icono común y cabecera compacta`

### Task 12: Selector de espacios con puntitos

**Files:**
- Create: `apps/macos/Sources/StrataKit/DotLayout.swift`, `apps/macos/Sources/StrataUI/SpaceDots.swift`
- Modify: `apps/macos/Sources/StrataUI/SpaceSelector.swift`, `Sidebar.swift`
- Test: `apps/macos/Tests/StrataKitTests/DotLayoutTests.swift`

**Interfaces:**
- Produces:
  ```swift
  public struct DotLayout: Equatable {
      public var spacing: CGFloat      // 10 pt ideal, nunca menos de 4
      public var scrolls: Bool         // true si ni con 4 pt caben
      public var offset: CGFloat       // desplazamiento que centra el actual (0 si no hay scroll)
      public static func make(count: Int, current: Int?, width: CGFloat,
                              dot: CGFloat = 6, icon: CGFloat = 18) -> DotLayout
  }
  ```
  `current` es el índice del proyecto actual entre los puntos, o `nil` en General.
- **La barra (de vidrio):**
  - la casa a la izquierda;
  - los puntos centrados, con el actual dibujado como su icono;
  - ＋ a la derecha, que abre la hoja de proyecto nuevo que ya existe.
- **Interacción:**
  - **Pasar el cursor:** tooltip con el nombre.
  - **Clic:** `spaces.select`.
  - **Clic derecho sobre el icono del actual:** Cambiar icono…, Personalizar…, Archivar. Cada acción reutiliza las hojas o acciones que ya existen; Ajustes del proyecto se añadirá cuando exista.

- [ ] **Step 1: Tests que fallan**
  - `few_dots_use_ideal_spacing`: `make(count: 5, current: 2, width: 160).spacing == 10`, `scrolls == false` y `offset == 0`.
  - `crowded_dots_shrink_spacing`: `make(count: 14, current: 0, width: 160).spacing` está entre 4 y 10 y `scrolls == false`.
  - `many_dots_scroll_and_keep_current_visible`: con `make(count: 50, current: 49, width: 160)`, `scrolls == true` y la posición del actual menos `offset` queda dentro de `0…160`. Lo mismo para `current: 0` y `current: 25`.
- [ ] **Step 2:** `swift test --package-path apps/macos --filter DotLayoutTests`. Deben fallar.
- [ ] **Step 3:** Implementar `DotLayout` y las vistas.
- [ ] **Step 4:** `./scripts/test-app.sh`, en verde. Comprobar en la app con 3 y con 30 proyectos.
- [ ] **Step 5: Commit** `feat(macos): selector de espacios con puntitos`

### Task 13: Cambio de espacio interactivo (gesto y arrastre)

**Files:**
- Create: `apps/macos/Sources/StrataKit/SpacePager.swift`, `apps/macos/Sources/StrataUI/SidebarRail.swift`
- Modify: `apps/macos/Sources/StrataUI/SwipeCatcher.swift`, `Sidebar.swift`, `MainWindow.swift`, `ThemeBackground.swift`, `apps/macos/Sources/StrataKit/SpacesModel.swift`
- Delete: `apps/macos/Sources/StrataKit/SwipeAccumulator.swift`, `apps/macos/Tests/StrataKitTests/SwipeAccumulatorTests.swift` (los sustituye `SpacePager`)
- Test: `apps/macos/Tests/StrataKitTests/SpacePagerTests.swift`, `apps/macos/Tests/StrataUITests/SwipeCatcherTests.swift`

**Interfaces:**
- Consumes: Task 8 (`preview(of:)`).
- Produces:
  ```swift
  public struct SpacePager: Sendable {
      public init(width: CGFloat, canPrevious: Bool, canNext: Bool)
      public private(set) var progress: CGFloat      // −1…1; negativo = hacia el siguiente
      public mutating func begin()
      public mutating func drag(deltaX: CGFloat, deltaY: CGFloat) // ignora el gesto si el primer movimiento es vertical
      public mutating func end(velocityX: CGFloat) -> SwipeStep?  // nil = vuelve; resetea progress a 0
      public static let commitFraction: CGFloat = 0.3
      public static let flickVelocity: CGFloat = 600  // pt/s
      public static let mouseSlop: CGFloat = 8
  }
  ```
  - **Resistencia en los extremos:** si no se puede avanzar en esa dirección, `progress` se divide por 3 y `end` devuelve `nil`.
  - **`SwipeCatcher`:** pasa los eventos de scroll a un `SpacePager` (`began` → `begin`, `changed` → `drag`, `ended` → `end`) y descarta `momentum`. Mantiene la regla de un solo receptor por evento (`lastTaken`).
  - **Arrastre con ratón:** un `DragGesture(minimumDistance: SpacePager.mouseSlop)` sobre el contenido de la sidebar, que solo actúa si `|dx| > |dy|`. No va sobre la barra del selector ni sobre campos de texto.
- **`SidebarRail`:**
  - Dibuja la sidebar del espacio actual y, mientras `progress ≠ 0`, la del vecino real al lado, desplazadas `progress · width`.
  - El degradado de la ventana se mezcla entre `rendered` del actual y `preview(of: vecino)` según `|progress|`.
  - Al soltar, termina con un muelle (`.spring(duration: 0.45, bounce: 0)`) o vuelve con él.

- [ ] **Step 1: Tests que fallan**
  - `past_threshold_commits`: con `width 260`, `drag(-90, 0)` (más de 0.3) y `end(0)`, el resultado es `.next`.
  - `short_drag_cancels`: `drag(-40, 0)` y `end(0)` dan `nil` y `progress == 0`.
  - `flick_commits`: `drag(-30, 0)` y `end(velocityX: -800)` dan `.next`.
  - `back_and_forth_cancels`: `drag(-120, 0)`, `drag(+110, 0)` y `end(0)` dan `nil`.
  - `edges_resist_and_never_step`: con `canPrevious: false`, `drag(+200, 0)` deja `progress ≤ 200/260/3 + 0.001` y `end(velocityX: 2000) == nil`.
  - `vertical_start_is_ignored`: `drag(2, 30)` y luego `drag(-200, 0)` dejan `progress == 0` y `end(0) == nil`.
  - En `SwipeCatcherTests`, los tests que hoy comprueban un único paso por gesto y que el scroll vertical pasa de largo se adaptan para alimentar el pager por la misma interfaz `take(_:)`. Siguen comprobando las mismas dos cosas.
- [ ] **Step 2:** `swift test --package-path apps/macos --filter "SpacePagerTests|SwipeCatcherTests"`. Deben fallar.
- [ ] **Step 3:** Implementar `SpacePager`, `SidebarRail` y la conexión con `SwipeCatcher` y el arrastre.
- [ ] **Step 4:** `./scripts/test-app.sh`, en verde. Comprobar en la app:
  - con dos dedos y con el ratón, el contenido sigue al gesto y se ve el vecino real;
  - el color se mezcla;
  - soltar a medias vuelve;
  - en General hacia la izquierda resiste;
  - el scroll vertical del árbol de colecciones sigue funcionando;
  - los clics en filas no inician un arrastre.
- [ ] **Step 5: Commit** `feat(macos): cambio de espacio interactivo`

### Task 14: Animaciones

**Files:**
- Create: `apps/macos/Sources/StrataUI/Motion.swift`
- Modify: `MainWindow.swift`, `CollectionTree.swift`, `SpaceViewsList.swift`, `SpaceSelector.swift`/`SpaceDots.swift`, `GeneralSpace.swift`, `ProjectSpace.swift`, `ThemeBackground.swift`

**Interfaces:**
- Produces:
  ```swift
  enum Motion {   // duraciones del diseño §5.7; con Reducir movimiento, los desplazamientos se vuelven fundidos de 0,15 s
      static func spaceSlide(reduce: Bool) -> Animation   // .spring(duration: 0.45, bounce: 0)
      static let themeFade: Animation                     // .easeInOut(duration: 0.45), dentro del máximo de 0,45 s
      static let contentCrossfade: Animation              // .easeInOut(duration: 0.25)
      static let disclosure: Animation                    // .easeInOut(duration: 0.3)
      static let sidebarToggle: Animation                 // .easeInOut(duration: 0.3)
      static let peek: Animation                          // .easeOut(duration: 0.2)
      static let viewSwitch: Animation                    // .easeInOut(duration: 0.2)
  }
  ```
  **Nota:** el diseño propone unos 0,5 s para el fundido del degradado, pero también fija un máximo de 0,45 s. Se aplica el máximo.
- **Qué anima cada una** (diseño §5.7):
  - el cambio de espacio: la sidebar se desliza, el degradado se funde y el contenido hace un fundido cruzado; el punto se transforma en icono con `matchedGeometryEffect`;
  - plegar una colección: altura, opacidad y giro del chevron;
  - ⌘\ y el botón: la sidebar se encoge hasta la barra plegada y la tarjeta ocupa el hueco;
  - la sidebar flotante: desliza y funde;
  - el cambio de vista: fundido cruzado, con la selección de la lista moviéndose por `matchedGeometryEffect`;
  - editar el tema: sin animación extra.

  `@Environment(\.accessibilityReduceMotion)` decide la variante.

- [ ] **Step 1:** Implementar.
- [ ] **Step 2:** `./scripts/test-app.sh`, en verde. Comprobar en la app cada fila de §5.7. Activar Ajustes del Sistema › Accesibilidad › Pantalla › Reducir movimiento y comprobar que los desplazamientos pasan a fundidos. Durante una animación, escribir y hacer clic tiene que seguir respondiendo.
- [ ] **Step 3: Commit** `feat(macos): animaciones de la base`

### Task 15: Repaso final

- [ ] **Step 1:** `cargo test --workspace` y `./scripts/test-app.sh`, con todo en verde. Ejecutar `./scripts/test-app.sh` tres veces seguidas para confirmar que ya no hay tests intermitentes.
- [ ] **Step 2:** Recorrer la app en inglés y en español, en Claro y en Oscuro, con la sidebar fija, plegada y flotante. Comparar con `ventana.html` y `color-v2.html`.
- [ ] **Step 3:** Actualizar la memoria de pendientes del proyecto. Quitar los dos puntos que este plan resuelve: el texto de errores y las etiquetas de deshacer localizables.
- [ ] **Step 4:** No hacer push. Avisar al usuario de que la rama `feat/macos-pulido` está lista.

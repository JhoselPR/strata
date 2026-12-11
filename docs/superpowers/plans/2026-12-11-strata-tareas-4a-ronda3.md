# Tareas 4a, tercera ronda: plan de implementación

> **Para agentes:** SUB-SKILL REQUERIDA: superpowers:subagent-driven-development (recomendada) o superpowers:executing-plans. Los pasos usan casillas (`- [ ]`).

**Objetivo:** las siete correcciones del recorrido a mano de la 4a:
- tarea nueva como borrador en el panel;
- fechas con calendario y sin error de orden;
- clic fuera cierra el panel;
- aviso al completar con dependencias pendientes;
- fila de título de Inicio con "Abrir espacio" y "+";
- panel rediseñado según el boceto B.

**Arquitectura:**
- La lógica pura se añade a StrataKit con tests: orden de fechas, guarda de dependencias, borrador del panel y guardado al cerrar.
- El puente gana un campo en `PhaseRecord`, `block_pending_deps`, para que la app sepa cuándo el núcleo ya avisará por regla.
- Las vistas de StrataUI pintan esos modelos.
- El núcleo no cambia.

**Tecnología:** Rust (UniFFI), SwiftUI en macOS 26, Swift Testing.

**Spec:** `docs/specs/2026-12-11-strata-tareas-4a-ronda3-design.md`. Lo que no diga sigue `docs/specs/2026-12-10-strata-tareas-4a-design.md`.

**Rama:** `feat/macos-tareas` (HEAD `2d1cf92`).

## Restricciones globales
- Cada texto visible pasa por `L()`. Después de añadir textos, `python3 scripts/l10n/catalog.py` (con el español en su diccionario `ES`) debe terminar con `missing []`.
- Las animaciones van por `Motion`. Las fechas usan `AppLanguage` y la semana empieza en lunes.
- Fechas `"yyyy-MM-dd"`. El núcleo rechaza que el inicio sea posterior al fin, y la app nunca envía ese par.
- Crear una tarea o completar un movimiento cuenta como **un** paso de deshacer. Un borrador cerrado sin título no escribe nada.
- El agente (MCP) no cambia de comportamiento.
- Tests: `cargo test --workspace` y `./scripts/test-app.sh`, que regenera el puente con `scripts/build-core.sh`. La app se construye con `./scripts/bundle-app.sh`.
- Nunca ejecutar `cargo fmt`. No se sube nada a GitHub.

## Revisión: en qué fijarse
1. **Cerrar un borrador con título escrito sin pulsar ↩** (Esc, ✕, clic fuera o cambio de espacio) crea la tarea. Un título vacío o con solo espacios no crea nada. Tests `close_creates_draft_with_title` y `close_discards_blank_draft` (Task 5).
2. **Clic fuera, cerrar o cambiar de tarea mientras se edita un campo:** lo escrito se guarda. Test `close_commits_field_being_edited` (Task 3).
3. **"Completar igualmente" en una fase con límite WIP lleno:** sigue saliendo la alerta de regla y no se fuerza en silencio. Test `confirming_dependency_warning_still_checks_rules` (Task 2).
4. **Fin antes de un inicio ya puesto, o quitar una fecha:** la otra fecha se ajusta o se queda como estaba. Nunca falla. Tests en `DateOrderTests` (Task 1).
5. **Mover entre dos fases terminadas, o a una fase con la regla de dependencias:** no sale el aviso nuevo; en el segundo caso sale solo el de regla. Tests `no_warning_between_done_phases` y `rule_phase_shows_only_rule_alert` (Task 2).

---

### Task 1: Fechas con calendario y orden seguro

**Archivos:**
- Crear: `apps/macos/Sources/StrataKit/DateOrder.swift`, `apps/macos/Tests/StrataKitTests/DateOrderTests.swift`
- Modificar: `apps/macos/Sources/StrataKit/TaskDetailModel.swift` (junto a `setDates`), `apps/macos/Sources/StrataUI/TaskPickers.swift` (sustituye `OptionalDateRow`), `apps/macos/Sources/StrataUI/TaskPanel.swift` (filas Inicio y Fin)

**Interfaces:**
- Produce:
  - `public enum DateOrder { public static func withStart(_ start: String?, due: String?) -> (start: String?, due: String?); public static func withDue(_ due: String?, start: String?) -> (start: String?, due: String?) }`
  - `TaskDetailModel.setStart(_ date: String?)` y `TaskDetailModel.setDue(_ date: String?)`. Cada una escribe las dos fechas con una sola llamada a `setDates(start:due:)`.
  - La vista `DateField(value: String?, onChange: (String?) -> Void)`, que sustituye a `OptionalDateRow`.

- [ ] **Paso 1: tests que fallan** en `DateOrderTests.swift`:
  - `withStart("2026-12-15", due: "2026-12-10")` da `("2026-12-15", "2026-12-15")`.
  - `withStart("2026-12-05", due: "2026-12-10")` deja `due` en `"2026-12-10"`.
  - `withDue("2026-12-01", start: "2026-12-08")` da `("2026-12-01", "2026-12-01")`.
  - `withStart(nil, due: "2026-12-10")` da `(nil, "2026-12-10")`, y `withDue(nil, start: "2026-12-08")` da `("2026-12-08", nil)`.
  - Test de modelo en `TaskDetailModelTests`, `setting_start_after_due_moves_due`: la tarea tiene fin `2026-12-10`; `setStart("2026-12-15")` deja las dos fechas en `2026-12-15` y una sola acción en la pila de deshacer, igual que un `setDates`.
- [ ] **Paso 2:** ejecutar `./scripts/test-app.sh` y comprobar que fallan porque `DateOrder` no existe.
- [ ] **Paso 3:** implementar `DateOrder` y `setStart`/`setDue`. Las fechas ISO se comparan como texto.
- [ ] **Paso 4:** implementar `DateField`:
  - **Sin fecha:** una píldora "Añadir fecha" (`L("Add date")`).
  - **Con fecha:** una píldora "📅 8 dic", con el formato corto del idioma de la app, y la ✕ de quitar de siempre.
  - **Al pulsar:** cualquiera de las dos píldoras abre un `.popover` con `DatePicker(.graphical)`, `AppLanguage.locale` y un calendario que empieza en lunes. La selección se inicia con la fecha existente o con hoy.
  - **Cuándo escribe:** solo en `onChange` de la selección, es decir, cuando el usuario pulsa un día. Cambiar de mes no escribe. Al escribir, el popover se cierra.
  - Las filas Inicio y Fin del panel usan `DateField` con `setStart` y `setDue`.
- [ ] **Paso 5:** ejecutar `./scripts/test-app.sh` (todo en verde) y `./scripts/bundle-app.sh` (compila).
- [ ] **Paso 6:** commit `fix(macos): fechas con calendario y sin error de orden`.

### Task 2: Aviso de dependencias pendientes

**Archivos:**
- Modificar: `crates/strata-ffi/src/lib.rs` (`PhaseRecord` y su `From<Phase>`), `crates/strata-ffi/tests/t01_ffi.rs`, `apps/macos/Sources/StrataKit/BoardModel.swift` (`PendingMove`, `move`, `confirmMove`), `BacklogModel.swift` (`setPhase`, `confirmMove`), `TaskDetailModel.swift` (`setPhase`, `confirmMove`), las tres alertas (`StrataUI/BoardView.swift:82`, `TaskListViews.swift:81`, `TaskPanel.swift:123`) y `scripts/l10n/catalog.py`
- Crear: `apps/macos/Sources/StrataKit/DoneGuard.swift`
- Tests: `BoardModelTests.swift`, `BacklogModelTests.swift`, `TaskDetailModelTests.swift`

**Interfaces:**
- Produce:
  - `PhaseRecord.blockPendingDeps: Bool`, que en Rust es `block_pending_deps` y sale de `p.rules.block_pending_deps`.
  - `public enum PendingMoveKind: Equatable { case rule; case dependencies([String]) }`. `PendingMove` gana `kind`. `message` sigue sirviendo para `.rule`.
  - `public enum DoneGuard { public static func blockers(store: StrataStore, taskId: String, from: PhaseRecord?, to: PhaseRecord) throws -> [String] }`:
    - devuelve las `label` de `store.dependencies(taskId:)` con `!resolved`;
    - devuelve `[]` si `from?.done == true`, si `!to.done` o si `to.blockPendingDeps`.

- [ ] **Paso 1: test Rust que falla** en `t01_ffi.rs`: una fase con la regla puesta (como lo hacen los tests actuales de reglas) se lee con `block_pending_deps == true`, y una fase nueva con `false`.
- [ ] **Paso 2: tests Swift que fallan.** Los datos se siembran como en los tests de reglas existentes, con SQLite directo para poner la regla.
  - `moving_to_done_with_pending_dependency_asks` (Board): AA-2 depende de AA-3, que está abierta. `move(AA-2, to: Done)` no escribe nada, y `pendingMove?.kind == .dependencies(["AA-3 …"])`, con la etiqueta que da el núcleo.
  - `no_warning_between_done_phases`: con dos fases terminadas, mover de una a otra no avisa.
  - `no_warning_without_pending`: si la dependencia ya está resuelta, no avisa.
  - `rule_phase_shows_only_rule_alert`: si Done tiene `block_pending_deps`, el resultado es `kind == .rule`.
  - `confirming_dependency_warning_still_checks_rules`: Done tiene límite WIP lleno. `confirmMove()` sobre el aviso de dependencias deja `pendingMove?.kind == .rule` y no mueve la tarea.
  - `confirming_dependency_warning_moves_once`: sin otras reglas, confirmar mueve la tarea con un solo paso de deshacer.
  - Un test `moving_to_done_with_pending_dependency_asks` equivalente en `BacklogModelTests` (`setPhase`) y otro en `TaskDetailModelTests` (`setPhase`).
- [ ] **Paso 3:** ejecutar `cargo test --workspace` y `./scripts/test-app.sh`, y comprobar que fallan por lo que falta.
- [ ] **Paso 4: implementar.**
  - Añadir el campo en el puente y regenerarlo: `test-app.sh` lo hace.
  - `DoneGuard`.
  - En cada modelo, antes de la llamada al núcleo, consultar `DoneGuard`. Si devuelve algo, crear un `PendingMove` de tipo `.dependencies` en lugar de escribir.
  - `confirmMove()`:
    - en `.dependencies`, vuelve a intentar con `force: false`, saltándose la guarda. Si eso da `RuleViolation`, crea un `PendingMove` de tipo `.rule`;
    - en `.rule`, usa `force: true` como hoy.
- [ ] **Paso 5: las tres alertas.**
  - **En `.dependencies`:**
    - título `L("This task depends on \(n) unfinished task(s)")`, que en español es "Esta tarea depende de \(n) tarea(s) sin terminar";
    - mensaje con hasta 5 etiquetas, una por línea, y después `L("and \(n) more")`, que en español es "y \(n) más";
    - botones `L("Cancel")` y `L("Complete anyway")`, que en español es "Completar igualmente".
  - **En `.rule`:** como hoy.
  - **En las dos:** "Cancelar" es el botón por defecto (↩), con `.keyboardShortcut(.defaultAction)` en Cancelar. Comprobar a mano que ↩ cancela.
- [ ] **Paso 6:** ejecutar `cargo test --workspace`, `./scripts/test-app.sh` y `catalog.py` (debe dar `missing []`).
- [ ] **Paso 7:** commit `feat(macos): aviso al completar con dependencias pendientes`.

### Task 3: Clic fuera cierra el panel (y cerrar guarda lo escrito)

**Archivos:**
- Modificar: `apps/macos/Sources/StrataKit/TaskPanelModel.swift` (`close`, `show`), `apps/macos/Sources/StrataUI/TaskPanel.swift` (`TaskPanelOverlay`)
- Test: `TaskPanelModelTests.swift`

**Interfaces:**
- Produce:
  - `TaskPanelModel.close()` y `show(_:)` guardan antes `detail.editingField` con `detail.commit(field, text: detail.draft)`.
  - `TaskPanelModel.openCount: Int`, que es `@ObservationIgnored` y se incrementa en cada `open`.

- [ ] **Paso 1: tests que fallan.**
  - `close_commits_field_being_edited`: `beginEditing(.title)`, `draft = "Nuevo"`, `close()`; el título en el store es "Nuevo".
  - `opening_another_task_commits_field_being_edited`: lo mismo, pero con `open(otra)`.
- [ ] **Paso 2:** ejecutar y comprobar que fallan.
- [ ] **Paso 3:** implementarlo en `TaskPanelModel`.
- [ ] **Paso 4: detectar el clic fuera** en `TaskPanelOverlay`. Este enfoque es una decisión del plan; si no funciona a mano, el implementador decide otro con la misma conducta.
  - Instalar un `NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseUp])` mientras el panel está abierto y no en pantalla completa. Retirarlo al cerrar.
  - Recordar el punto del `mouseDown`. En el `mouseUp`, cerrar solo si se cumplen las cuatro condiciones:
    1. el evento es de la ventana principal y esta no tiene hoja (`attachedSheet == nil`);
    2. el clic empezó y acabó fuera del marco del panel, que se lee con `GeometryReader` en coordenadas de ventana;
    3. el ratón se movió menos de 4 pt (no es un arrastre);
    4. en la siguiente vuelta del bucle principal, `openCount` no ha cambiado. Así, un clic en otra tarjeta abre esa tarjeta en vez de cerrar.
  - El evento siempre se devuelve sin consumirlo.
  - Los popovers y las alertas son otras ventanas, así que no cuentan como clic fuera.
- [ ] **Paso 5:** ejecutar `./scripts/test-app.sh` y `./scripts/bundle-app.sh`.
- [ ] **Paso 6:** commit `feat(macos): clic fuera cierra el panel`.

### Task 4: Panel rediseñado (boceto B)

**Archivos:**
- Modificar: `apps/macos/Sources/StrataUI/TaskPanel.swift` (`TaskPanelOverlay`, `TaskPanelView`, `TaskDetailsContent`, `TaskHistoryList`) y `ThemeBackground.swift`, si hace falta exponer el fondo del tema activo.

**Interfaces:**
- Produce: `PanelCard<Content: View>`, una tarjeta redondeada (radio 12) con relleno `Color.primary.opacity(0.06)` y padding de 12. Task 5 la reutiliza.

El boceto aprobado está en `.superpowers/brainstorm/42106-1796965390/content/detalles-v1.html`, opción B, y se puede leer.

- [ ] **Paso 1: fondo.** El panel usa el mismo fondo que el borde de la ventana: el `ThemeBackground` del tema activo, el que pinta `MainWindow` detrás de la tarjeta. Sustituye a `windowBackgroundColor`. Se mantienen la sombra hacia la izquierda y un borde de 1 pt `Color.primary.opacity(0.08)`. La pantalla completa usa el mismo fondo.
- [ ] **Paso 2: cabecera.**
  - el identificador va en monoespaciado `.callout` y gris;
  - debajo va el título con `.title2.weight(.semibold)`, en varias líneas;
  - a la derecha del título, alineado arriba, va `Toggle(L("Pinned"))` con `.toggleStyle(.switch)` y `.controlSize(.small)`, con la etiqueta antes del interruptor.
  - Se quita la fila "Fijada" de las propiedades.
- [ ] **Paso 3: tarjetas.**
  - **Propiedades:** Fase, Prioridad, Etiquetas, Responsable, Inicio y Fin. Las etiquetas van en una columna de 110 pt.
  - **Descripción.**
  - **Checklist:** con el encabezado `L("Checklist") + " · 1/3"` cuando hay elementos.
  - **Dependencias.**
  - **Tamaños de letra:** valores, descripción y checklist en `.body`; encabezados en `.callout` y gris.
- [ ] **Paso 4: el resto.**
  - **Historial:** la lista va dentro de una `PanelCard`.
  - **Solo lectura:** "Esta tarea está archivada" va como primera tarjeta.
  - **Pantalla completa:** el historial va en su propia tarjeta.
- [ ] **Paso 5:** ejecutar `./scripts/test-app.sh` (en verde, sin tests nuevos porque es solo vista) y `./scripts/bundle-app.sh`. En el informe, decir qué mirar a mano en tema oscuro y claro.
- [ ] **Paso 6:** commit `feat(macos): panel de detalles con el diseño de bloques`.

### Task 5: Tarea nueva como borrador, e Inicio

**Archivos:**
- Modificar: `apps/macos/Sources/StrataKit/TaskPanelModel.swift`, `StrataUI/TaskPanel.swift` (`TaskPanelOverlay` muestra el borrador), `StrataUI/BoardView.swift` (pie de columna; se elimina `NewTaskField` y `addingIn`), `StrataUI/ProjectSummaryCard.swift` (fila de título)
- Test: `TaskPanelModelTests.swift`

**Interfaces:**
- Consume: `PanelCard` (Task 4) y el guardado al cerrar (Task 3).
- Produce, en `TaskPanelModel`:
  - `public struct TaskDraft: Equatable { public let scope: String?; public let phaseId: String }`
  - `public private(set) var newTask: TaskDraft?`
  - `public var newTaskTitle = ""`
  - `public func openDraft(scope: String?, phaseId: String)`: cierra lo que haya, pone `newTask` y vacía el título.
  - `@discardableResult public func commitDraft() -> String?`: si el título recortado no está vacío, llama a `createTask(scope:title:phaseId:description: "")`, abre la tarea con `open(id, siblings: [id])` y devuelve el id. Si no, devuelve nil y no escribe.
  - `close()` llama antes a `commitDraft()` y después cierra.
  - `openTaskId` sigue siendo nil durante el borrador. Se añade `isOpen: Bool { openTaskId != nil || newTask != nil }`, y las vistas que hoy miran `openTaskId == nil` para el atajo ↩ o para las animaciones pasan a mirar `isOpen`.

- [ ] **Paso 1: tests que fallan.**
  - `draft_writes_nothing_until_titled`: tras `openDraft`, el número de tareas no cambia.
  - `commit_draft_creates_task_in_phase`: con `newTaskTitle = "Comprar pan"`, `commitDraft()` crea la tarea en esa fase y ámbito, deja `openTaskId` con su id, `newTask == nil` y una sola acción en deshacer.
  - `close_creates_draft_with_title`: con título "X", `close()` deja la tarea creada y el panel cerrado.
  - `close_discards_blank_draft`: con título `"   "`, `close()` no crea nada y no deja acción de deshacer.
  - `opening_task_over_draft_keeps_titled_draft`: un borrador con título y después `open(otra)` crea el borrador y abre la otra.
- [ ] **Paso 2:** ejecutar y comprobar que fallan.
- [ ] **Paso 3:** implementar el modelo.
- [ ] **Paso 4: vista del borrador** en `TaskPanelOverlay`, con el mismo marco y fondo que el panel.
  - **Barra superior:** solo ✕, sin pestañas, ⤢ ni ⋯.
  - **Título:** el campo, ligado a `newTaskTitle`, con el marcador `L("Task title")` y el foco al aparecer. Usar el mismo truco que en `NewTaskField`: `.task { await Task.yield(); focused = true }`.
  - **Debajo:** una `PanelCard` de propiedades con la fase (nombre y color) y las demás filas atenuadas y `.disabled(true)`.
  - **Cuándo se crea:** ↩, al perder el foco o tras una pausa de 0,8 s sin escribir y con título no vacío, se llama a `commitDraft()`. El panel pasa a la tarea con el foco en el título.
  - **Esc** llama a `close()`.
- [ ] **Paso 5: tablero.** "+ Nueva tarea" del pie de cada columna llama a `panel.openDraft(scope: model.scope, phaseId: phase.id)`. Al crearse la tarea, la selección del tablero ya sigue a `openTaskId` y hace scroll. Comprobar que la tarjeta nueva queda visible y seleccionada.
- [ ] **Paso 6: Inicio.** La fila del título queda así: `[símbolo] [breadcrumb] Spacer() [Abrir espacio] [+]`.
  - "Abrir espacio" se mueve aquí con el mismo atajo condicionado, ahora con `!(panel?.isOpen ?? false)`. Se quita el botón del final.
  - "+" lleva `.help(L("New task"))` y abre `openDraft(scope: project.id, phaseId:)` en la primera fase del proyecto: la de menor `sort` y no oculta, según `store.phases(scope:)`. Se desactiva si no hay ninguna.
  - Al crearse, la tarea aparece en la lista de Inicio, porque la lista ya recarga.
- [ ] **Paso 7:** ejecutar `./scripts/test-app.sh`, `catalog.py` y `./scripts/bundle-app.sh`.
- [ ] **Paso 8:** commit `feat(macos): tarea nueva como borrador en el panel y botones en Inicio`.

### Task 6: Recorrido a mano (controlador)

- [ ] Reconstruir la app y abrirla con los datos de prueba, en español y en inglés, con tema oscuro y claro.
- [ ] Comprobar cada punto del spec:
  - el "+" del tablero y de Inicio, cerrar con y sin título, y el foco;
  - el calendario: el fin antes del inicio, cambiar de mes y quitar una fecha;
  - el clic fuera en el fondo, en otra tarjeta, en la barra lateral y con un popover abierto;
  - el aviso al arrastrar, con ⌥→, con el selector del panel y con el de Backlog, y que ↩ cancela;
  - la fila de Inicio;
  - el panel B.
- [ ] Arreglar lo que salga, con un test cuando se pueda, y apuntarlo en el registro.

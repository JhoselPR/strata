# Segunda ronda de pulido (macOS): plan de implementación

> **Para agentes:** SUB-SKILL REQUERIDA: superpowers:executing-plans (elegida: Native). Los pasos usan casillas (`- [ ]`).

**Objetivo:** que la ventana se sienta como una app nativa de Mac:
- el botón de la sidebar fijo;
- hover en todo lo que se puede pulsar;
- una barra oculta discreta;
- un cambio de espacio a la vez;
- la mano al arrastrar;
- un resumen de proyecto desde Home.

**Arquitectura:** se cambian las vistas de StrataUI y se añade un poco de estado en `SpacesModel`: el proyecto que General muestra. No se toca el núcleo ni el puente. El resumen reutiliza `ProjectHeaderModel`, que ya carga `project_summary`.

**Tecnología:** SwiftUI en macOS 26 (Liquid Glass), Swift Testing.

**Spec:** `docs/specs/2026-12-10-strata-pulido-ronda2-design.md`

## Restricciones globales
- **Textos:** cada texto visible pasa por `L()`. Después de añadir textos se ejecuta `python3 scripts/l10n/catalog.py` (con las traducciones al español en su diccionario `ES`), que debe terminar con `missing []`.
- **Animaciones:** respetan Reducir movimiento a través de `Motion`.
- **Contraste:** no se toca `Legibility`.
- **No se sube nada a GitHub.**
- **Tests:** `./scripts/test-app.sh`.

## Revisión: en qué fijarse
1. **Doble clic en un proyecto de Home:** abre el espacio una sola vez y no deja el resumen pegado al volver a General. Lo prueba la Tarea 5, con `opening_from_home_clears_the_summary`.
2. **Archivar o borrar el proyecto que se está resumiendo:** General vuelve a su vista, sin un resumen vacío. Lo prueba la Tarea 5, con `summary_clears_when_project_goes_away`.
3. **Elegir una vista de General (Backlog…) con un resumen abierto:** se ve esa vista. Lo prueba la Tarea 5, con `choosing_a_general_view_closes_the_summary`.
4. **Ocultar o mostrar la sidebar a mitad de un hover o de la ventana flotante:** el botón no se mueve de sitio. Comprobación a mano en la Tarea 1.
5. **Cambiar de espacio deprisa (varios clics seguidos en los puntos):** nada queda a medio fundir. Comprobación a mano en la Tarea 3.

---

### Tarea 1: Botón fijo y hover

**Archivos:**
- Crear: `apps/macos/Sources/StrataUI/Hover.swift`
- Modificar: `SearchField.swift` (el `SidebarToggleButton`), `Sidebar.swift`, `CollapsedBar.swift`, `MainWindow.swift`, `SpaceViewsList.swift`, `CollectionTree.swift` (filas), `ProjectSpace.swift` (pestañas), `SpaceSelector.swift`, `SpaceDots.swift`

**Interfaces:**
- Produce: `extension View { func hoverHighlight(cornerRadius: CGFloat = 7, isActive: Bool = false) -> some View }`.
  - Pinta un fondo de `Color.primary` al 0,08 en claro y al 0,10 en oscuro cuando el cursor está encima y la fila no está activa.
  - La fila activa conserva su propio relleno.
- Produce: `SidebarToggleButton` solo con el icono (`sidebar.left`, 28×28), sin `glassEffect`, con `hoverHighlight(cornerRadius: 6)`.
- Produce: `SidebarMetrics.togglePosition: CGPoint = (78, 16)`, el centro del botón en coordenadas de la ventana. Queda justo a la derecha de los semáforos y en su misma fila.

- [ ] **Paso 1: colocar el botón.** `MainWindow` dibuja un único `SidebarToggleButton` como capa superior del `ZStack`, con `.position(SidebarMetrics.togglePosition)` e `.ignoresSafeArea(.container, edges: .top)`. Queda por encima de la sidebar flotante.
- [ ] **Paso 2: quitar los botones anteriores.**
  - `Sidebar`: la fila de 32 pt queda vacía (el hueco de la barra de título).
  - `CollapsedBar`: los iconos empiezan bajo la barra de título.
- [ ] **Paso 3: aplicar el hover.** `hoverHighlight` en:
  - las filas de `SpaceViewsList` y `CollapsedBar`;
  - `ProjectRow` y `CollectionRow`;
  - las pestañas de `ProjectSpace`;
  - la casa, el ＋ y los puntos (`cornerRadius: 6`);
  - `SearchField`: al pasar el cursor, un fondo sobre la cápsula de vidrio.
- [ ] **Paso 4:** `./scripts/test-app.sh`, en verde.
- [ ] **Paso 5: comprobar en la app.**
  - El botón queda en el mismo píxel con la sidebar fija, oculta y flotante.
  - El hover se ve en cada elemento.
  - Ninguna fila cambia de tamaño al pasar el cursor.
- [ ] **Paso 6: commit** `feat(macos): botón de sidebar fijo y hover`

### Tarea 2: Barra oculta discreta

**Archivos:** modificar `CollapsedBar.swift`

- [ ] **Paso 1: quitar el vidrio.**
  - Fuera la tarjeta de vidrio, el `padding` exterior y la sombra.
  - La barra tiene `CollapsedBar.width` de ancho, va pegada al borde izquierdo y los iconos quedan directamente sobre el degradado.
  - La vista actual se marca con el mismo relleno que la fila seleccionada de la sidebar (blanco al 0,55 en claro y al 0,20 en oscuro, 28×28, esquinas de 7 pt).
  - Hay hover en cada icono.
- [ ] **Paso 2:** `./scripts/test-app.sh`, en verde. Comprobar en la app, en Claro y en Oscuro, que:
  - la barra se integra con la ventana;
  - la flotante sigue llevando vidrio y sombra.
- [ ] **Paso 3: commit** `feat(macos): barra oculta discreta`

### Tarea 3: Un cambio de espacio a la vez

**Archivos:** modificar `Motion.swift`, `MainWindow.swift`, `SidebarRail.swift`

**Interfaces:**
- Produce: `Motion.spaceSwitch: Animation = .easeInOut(duration: 0.3)`. Sustituye a `themeFade` y a `contentCrossfade` en el cambio de espacio.

- [ ] **Paso 1: un solo fundido.** El degradado (con la clave `theme.space`), la tarjeta (con `id(spaces.current)`) y la página actual de `SidebarRail` (con `.id(spaces.current).transition(.opacity)`) usan `Motion.spaceSwitch`, ligado a `spaces.current`.
  - El aterrizaje de un gesto sigue sin animación (`disablesAnimations`), así que el gesto no se ve afectado.
  - El esquema de color de la sidebar cambia dentro de la misma transacción.
- [ ] **Paso 2:** `./scripts/test-app.sh`, en verde. Comprobar en la app:
  - con un clic en un punto, el degradado, la sidebar y la tarjeta cambian a la vez, entre dos espacios con colores distintos;
  - con varios clics seguidos, nada queda a medias;
  - el arrastre sigue igual.
- [ ] **Paso 3: commit** `fix(macos): el cambio de espacio va a la vez`

### Tarea 4: Mano al arrastrar

**Archivos:** modificar `SidebarRail.swift`

- [ ] **Paso 1: el cursor de mano.**
  - Cuando el arrastre con ratón se decide horizontal (es decir, cuando `mousePager?.progress != 0` por primera vez), se hace `NSCursor.closedHand.push()`.
  - Se hace `NSCursor.pop()` exactamente una vez al terminar o cancelarse. Un indicador `@State cursorPushed` evita desequilibrar la pila.
- [ ] **Paso 2:** `./scripts/test-app.sh`, en verde. Comprobar en la app:
  - se ve la mano cerrada mientras arrastras;
  - al soltar vuelve la flecha;
  - un clic no la cambia.
- [ ] **Paso 3: commit** `feat(macos): mano al arrastrar entre espacios`

### Tarea 5: Resumen del proyecto en Home

**Archivos:**
- Crear: `apps/macos/Sources/StrataUI/ProjectSummaryCard.swift`
- Modificar: `apps/macos/Sources/StrataKit/SpacesModel.swift`, `CollectionTree.swift`, `GeneralSpace.swift` (`GeneralWorkArea`), `SpaceViewsList.swift`, `MainWindow.swift`
- Test: `apps/macos/Tests/StrataKitTests/SpacesModelTests.swift`

**Interfaces:**
- Produce, en `SpacesModel`:
  ```swift
  public private(set) var homeProject: String?   // el proyecto que muestra la tarjeta de General
  public func showInHome(_ projectId: String)    // ignora ids que no existen
  public func closeHomeSummary()
  ```
- Reglas:
  - `select(.project(...))` también cierra el resumen.
  - `normalize()` lo cierra si el proyecto ya no está activo.
- Produce: `ProjectSummaryCard(model: AppModel, project: ProjectRecord, onOpen: () -> Void)`. Usa `ProjectHeaderModel.load` y muestra:
  - colección › nombre;
  - descripción y enlaces;
  - barra de progreso con «done of total»;
  - abiertas y que vencen esta semana;
  - la siguiente tarea;
  - el botón **«Open space»** (en español, «Abrir espacio»).

- [ ] **Paso 1: tests que fallan**, en `SpacesModelTests`, con los proyectos de `seed`:
  - `single_click_shows_summary_in_home`: `showInHome(ids[0])` → `homeProject == ids[0]` y `current == .general`.
  - `opening_from_home_clears_the_summary`: `showInHome(ids[0])` y luego `select(.project(id: ids[0]))` → `current == .project(id: ids[0])` y `homeProject == nil`. Después, `select(.general)` → `homeProject == nil`.
  - `summary_clears_when_project_goes_away`: `showInHome(ids[1])`, archivar `ids[1]` y `app.reload()` → `homeProject == nil`.
  - `choosing_a_general_view_closes_the_summary`: `showInHome(ids[0])` y luego `closeHomeSummary()` → `nil`. La vista llama a esta función al elegir una vista de General.
  - `unknown_project_is_ignored`: `showInHome("nope")` → `nil`.
- [ ] **Paso 2:** `swift test --package-path apps/macos --filter SpacesModelTests`. Deben fallar porque `showInHome` no existe.
- [ ] **Paso 3: implementar el modelo y las vistas.**
  - **`ProjectRow`:** recibe `onSelect` y `onOpen`. Se usa `.gesture(TapGesture(count: 2).onEnded(onOpen).exclusively(before: TapGesture().onEnded(onSelect)))`, combinado con `simultaneousGesture` para que el clic simple responda al instante.
  - **Fila resaltada:** la que coincide con `homeProject`. Si no hay ninguna, la del espacio actual.
  - **`GeneralWorkArea`:** cuando `homeProject` no es `nil`, muestra `ProjectSummaryCard` en vez de la vista.
  - **`SpaceViewsList`:** en General, elegir una vista llama a `closeHomeSummary()`.
  - **Textos nuevos:** «Open space» → «Abrir espacio» y «Next: %@» → «Siguiente: %@» (si `ProjectHeaderModel` no lo trae ya), todos en el catálogo.
- [ ] **Paso 4:** `./scripts/test-app.sh`, en verde. Comprobar en la app:
  - un clic muestra el resumen y el doble clic abre el espacio;
  - el botón abre el espacio;
  - al volver a General se ve la vista;
  - en Claro, en Oscuro y en los dos idiomas.
- [ ] **Paso 5: commit** `feat(macos): resumen del proyecto desde Home`

### Tarea 6: Repaso

- [ ] **Paso 1:** `./scripts/test-app.sh` tres veces seguidas, en verde.
- [ ] **Paso 2:** recorrer la app con la sidebar fija, oculta y flotante, en Claro y en Oscuro, y en inglés y en español.
- [ ] **Paso 3:** no hacer push.

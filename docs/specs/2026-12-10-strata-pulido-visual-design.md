# Strata: pulido visual de la base de macOS

Fecha: 2026-12-10. Parte de `main` en `e0214d7` (plan 3 terminado). Complementa el diseño de la v1 (`docs/specs/2026-12-09-strata-design.md`). Donde este documento contradice a aquel, manda este.

Bocetos aprobados (interactivos, se abren en el navegador): `.superpowers/brainstorm/783-1796925840/content/ventana.html` y `color-v2.html`. **Ojo:** el borde gris que muestra `ventana.html` alrededor de la tarjeta viene de la plantilla de bocetos, no forma parte del diseño.

## 1. Intención y porqué

La base del plan 3 funciona, pero se siente brusca y poco terminada: nada se anima, el cambio de espacio salta, las colecciones se confunden con los proyectos, faltan controles visibles y el selector de color es poco intuitivo y puede dejar texto ilegible. El usuario quiere que la app se sienta pulida y viva, más cerca de sus referencias (una app de tareas estilo Arc con vidrio, degradado por espacio, selector de espacios con puntitos y transiciones suaves), sin copiarlas. Este trabajo va **antes** del plan 4 (interfaz de tareas), para que las tareas se construyan ya sobre el aspecto definitivo.

**Qué es el éxito:** al usar la base (cambiar de espacio, plegar colecciones, ocultar la sidebar, personalizar el color) nada salta, todo tiene una transición corta, el vidrio se nota y ningún tema deja texto ilegible.

## 2. Objetivos, no-objetivos y anti-objetivos

**Objetivos**
- Liquid Glass real de macOS 26 en los controles flotantes.
- Animaciones en todas las transiciones de la base.
- Un selector de espacios con puntitos, arrastrable y deslizable, donde caben todos los espacios.
- Las colecciones usan un icono genérico con el color de cada una.
- Un botón visible para ocultar la sidebar y el sitio de la búsqueda.
- Un tablero más alto.
- Un selector de color continuo, con código editable y contraste garantizado.
- La app en inglés y español.

**No-objetivos**
- La búsqueda (⌘K), las etiquetas y las tareas funcionando: llegan con el plan 4. Aquí solo se reserva su sitio en la sidebar (ver §5.2).
- Otras plataformas.
- Más idiomas que inglés y español.
- Animar cosas que todavía no existen (tarjetas de tareas, panel de tarea).

**Anti-objetivos**
- Que el vidrio o las animaciones hagan la app más lenta o "web". Las animaciones son cortas (≤ 0,45 s) y nunca bloquean la entrada del usuario.
- Imitar vidrio donde no aporta. El elemento seleccionado de la sidebar y la tarjeta del área de trabajo **no** son de vidrio (decisión del usuario).
- Que un tema deje texto con contraste por debajo de 4.5:1.
- Que el selector de color vuelva a parecer una paleta cerrada.
- Que cambiar entre Claro y Oscuro escriba en la base de datos o cree pasos de deshacer.

## 3. Restricciones

- **Mínimo macOS 26** (`platforms: [.macOS(.v26)]` en `apps/macos/Package.swift`). La app deja de abrir en macOS 15. Lo decidió el usuario. No afecta a las otras plataformas, porque cada una tendrá su propia interfaz nativa (§4 del diseño v1).
- Lo demás sigue como en el diseño v1: SwiftUI/AppKit, el núcleo en Rust vía UniFFI y nada de interfaces web.
- **No subir nada a GitHub** hasta que el usuario lo diga.

## 4. Enfoques considerados

| Enfoque | A favor | En contra |
|---|---|---|
| **A. Subir a macOS 26 y usar Liquid Glass del sistema** (`glassEffect`, `GlassEffectContainer`) | Vidrio de verdad (refleja, reacciona y se funde entre controles), con un aspecto nativo y actual. Poco código propio | La app deja de funcionar en macOS 15 |
| B. Quedarse en macOS 15 e imitar el vidrio con `.ultraThinMaterial` y desenfoque | Funciona en más versiones de macOS | No refleja ni se mueve como Liquid Glass y se nota imitado. Habría que rehacerlo cuando se suba de versión |

**Elegido: A** (lo eligió el usuario).

Para el selector de color se valoraron dos opciones: mantener la paleta de 24 colores con mejoras, o un **campo continuo** al estilo de la referencia. Se eligió el campo continuo (§5.6), porque la paleta era precisamente lo que se sentía limitado.

## 5. El diseño

### 5.1 Vidrio y superficies
- **Llevan Liquid Glass:**
  - el campo de búsqueda de la sidebar;
  - la barra del selector de espacios;
  - el botón para ocultar la sidebar;
  - la barra plegada;
  - la sidebar flotante cuando se asoma (estado "desplegada temporal").

  Los popovers y menús ya usan el vidrio del sistema en macOS 26. Los controles vecinos se agrupan con `GlassEffectContainer` para que se fundan entre ellos.
- **No llevan vidrio:**
  - **El elemento seleccionado de la sidebar:** un relleno suave y algo claro, sin borde. Sobre fondo claro es blanco al ~55 % de opacidad; sobre fondo oscuro, blanco al ~20 %.
  - **La tarjeta del área de trabajo:** sólida, **sin borde** y con una sombra muy suave. Se quita el `strokeBorder` de `WorkArea`.
- El degradado de la ventana y el grano siguen como hoy (`ThemeBackground`, `GrainTexture`).

### 5.2 Sidebar
De arriba abajo:
1. **Fila de los semáforos:** a su derecha va el **botón para ocultar la sidebar** (icono `sidebar.left`, de vidrio). Hace lo mismo que ⌘\ (fija ↔ plegada). Desde la barra plegada, el mismo botón la vuelve a fijar.
2. **Búsqueda:** un campo de vidrio con "Buscar" / "Search" y el atajo ⌘K. Hasta que exista la command bar (plan 4), al pulsarlo se muestra un aviso breve de "Próximamente" / "Coming soon", sin abrir ventanas ni hojas. **[decisión de Claude]**
3. **Nombre del espacio** con el acceso a personalizar (como hoy).
4. **Vistas del espacio.** En General: Backlog, Tablero, Calendario, Fijadas, Notas y Archivados. En un proyecto: Tablero, Calendario, Contexto y Notas.
5. **Contenido del espacio:**
   - En General va el árbol de colecciones (§5.4).
   - En un proyecto, las secciones "Fijadas" y "Etiquetas" quedan reservadas para el plan 4. Hoy no hay datos que mostrar, así que no se dibujan secciones vacías. **[decisión de Claude]**
6. **Selector de espacios** abajo del todo (§5.3).

### 5.3 Selector de espacios
- Es una barra de vidrio abajo de la sidebar:
  - **Izquierda:** la casa (General), siempre fija.
  - **Centro:** un **punto por cada proyecto**, en el orden actual (fijados primero). El espacio actual se dibuja con su icono en lugar del punto.
  - **Derecha:** "＋" para crear un proyecto.
- **Al pasar el cursor** por un punto aparece el nombre del proyecto en un tooltip.
- **Clic derecho sobre el icono del actual:** menú con Cambiar icono…, Personalizar…, Ajustes del proyecto… y Archivar, según lo que ya exista. **[decisión de Claude: qué entradas]**
- **Si no caben los puntos:**
  - primero se reduce el espacio entre ellos;
  - si aún no caben, la fila se desplaza sola para mantener centrado el actual (sin barra de scroll visible).

  **[decisión de Claude]**
- **Cambiar de espacio** de cualquiera de estas formas:
  - con clic en un punto o en la casa;
  - con ⌃⌘← / ⌃⌘→ (como hoy);
  - **deslizando dos dedos** en horizontal sobre la sidebar (como hoy);
  - **arrastrando con el ratón** el contenido de la sidebar hacia un lado.
- **El gesto y el arrastre son interactivos:** el contenido de la sidebar sigue al dedo o al ratón y deja ver el espacio vecino al lado.
  - Al soltar, si se recorrió más del ~30 % del ancho o el gesto fue rápido, se completa el cambio; si no, vuelve a su sitio.
  - En los extremos (General a la izquierda, el último proyecto a la derecha) hay resistencia elástica y no cambia.
  - Un desplazamiento vertical nunca cambia de espacio. Se mantiene la regla actual de `SwipeAccumulator`/`SwipeCatcher`: un gesto cuenta una sola vez.
  - El arrastre con ratón empieza solo cuando el movimiento es claramente horizontal (más de ~8 pt), para no robar clics ni la selección de filas. Sobre la barra del selector y sobre los campos de texto no hay arrastre.

### 5.4 Colecciones en General
- Bajo una cabecera de sección "Colecciones" / "Collections".
- **Todas usan el mismo icono** (una carpeta, `folder.fill`), pintado con el **color de cada colección**. El campo `color` ya existe en el núcleo.
- Los proyectos dentro de cada colección conservan su icono propio, así que ya no se confunden con las colecciones.
- **Al crear o editar una colección** se pide el nombre y el color; ya no se elige símbolo.
  - El campo `symbol` sigue en el núcleo (no se migra) y la interfaz lo ignora. Al crear se guarda el valor por defecto.
  - **[decisión de Claude: no tocar el esquema]**
- Plegar y desplegar una colección se anima (§5.7).

### 5.5 Área de trabajo y tablero
- La tarjeta empieza a 8 pt del borde superior de la ventana, como hoy. Dentro, la **cabecera del proyecto pasa a una sola línea**: icono, colección › proyecto, el resumen corto (abiertas · vencen esta semana) y una barra de progreso. Así el tablero empieza justo debajo y ocupa casi todo el alto.
- **La descripción corta, los enlaces y "Siguiente: …"** pasan a un popover que se abre al hacer clic en el nombre del proyecto en la cabecera. **[decisión de Claude: cambia el §6 "Espacio de proyecto" del diseño v1, que pedía todo siempre visible. Se cambia porque el usuario pidió más alto para el tablero; la línea única sigue orientando con la sidebar plegada]**
- En General la cabecera es "General › vista", también en una línea.

### 5.6 Selector de color (personalización por espacio)
El popover sustituye a `ThemePicker`. De arriba abajo:
1. **Modo:** Auto · Claro · Oscuro, en un control segmentado.
2. **Campo de color continuo.** Es una superficie con una rejilla de puntitos de guía, que solo es visual: se puede elegir cualquier punto, no solo los puntitos.
   - **Eje horizontal:** el tono (0–360°).
   - **Eje vertical:** de más vivo (arriba) a más suave (abajo).
   - **El rango de claridad depende del modo.** En Claro ofrece tonos claros (claridad aprox. 62–84 %) y en Oscuro tonos profundos (aprox. 30–46 %). En Auto sigue el modo actual del sistema.
   - Los rangos exactos se afinan al construir, siempre que cumplan el contraste del punto 7.
3. **De 1 a 3 colores:**
   - el punto grande es el principal y los pequeños, los secundarios;
   - **arrastrar el principal mueve todo el conjunto** y conserva la armonía;
   - arrastrar un secundario lo mueve solo a él;
   - **＋** añade un color que combina con los que hay (tono vecino, más suave) y **−** quita el último. Mínimo 1 y máximo 3, como hoy en el núcleo.
4. **Colores rápidos:** una fila de círculos como atajo. Al pulsar uno, el conjunto gira a ese tono. No sustituyen al campo.
5. **Intensidad** (una barra; en la referencia es una onda) y **grano** (una barra o un dial). Los dos de 0 a 1, como hoy.
6. **Color exacto:** un campo de texto editable por cada color con su código (`#3FA7D6`).
   - Al escribir un código válido (3 o 6 dígitos hex, con o sin `#`) y pulsar Intro, ese color se usa tal cual y su punto salta a su sitio en el campo.
   - Un código inválido marca el campo en rojo y no cambia nada.
   - Un botón abre el selector de color de macOS (`NSColorPanel`) para ese color.
   - Arrastrar el punto de un color exacto lo vuelve a poner bajo las reglas del campo.
7. **Contraste garantizado:**
   - Se calcula el color medio del degradado tal como se ve, con la intensidad aplicada.
   - **El texto de la sidebar** elige solo entre oscuro y claro, el que dé más contraste.
   - Si aun así el contraste es menor de **4.5:1** (WCAG AA), el degradado se aclara u oscurece **solo al mostrarlo** hasta llegar a 4.5:1. Lo guardado no cambia.
   - El texto secundario (cabeceras de sección, atajos) debe llegar al menos a 3:1.
   - Si un color exacto se sale del rango del modo, se respeta igual y solo se ajusta lo mostrado, con un aviso discreto bajo el campo ("Este color es más oscuro de lo habitual en este modo; el texto se ajusta para seguir legible"). **[decisión de Claude]**
- **Fondo del área de trabajo** (ninguno, color o imagen): igual que hoy, debajo de lo anterior. Su selector de color usa el mismo campo.
- **Cambio de modo: el color se adapta** (decisión del usuario). Un color elegido en el campo guarda su **posición** (tono y viveza), no un hex fijo. Se dibuja con el rango de claridad del modo que se ve en ese momento. Al pulsar Claro ↔ Oscuro, o cuando el sistema cambia en Auto, conserva el tono y pasa a la versión clara o profunda, **sin escribir en la base de datos** ni crear un paso de deshacer. Un **color exacto** (escrito a mano o elegido en el selector de macOS) se guarda como hex y no cambia con el modo. Solo se le aplica el ajuste de contraste de §5.6.7.
- **Datos (cambio pequeño en el núcleo):** cada entrada de `Theme.colors` es o un color del campo (tono y viveza) o un color exacto (hex). La forma concreta la decide quien lo construya: por ejemplo, un texto con prefijo (`field:220,0.30` frente a `#3FA7D6`) o un enum en el registro de UniFFI. La validación del núcleo acepta las dos formas, y el mínimo de 1 y el máximo de 3 no cambian. Los hex que ya están guardados se leen como colores del campo (§5.10).
- **Deshacer:** un gesto de arrastre es un solo paso de deshacer (como hoy con `commitGesture`). Escribir un código y pulsar Intro también es un solo paso.

### 5.7 Animaciones
Respetan "Reducir movimiento" del sistema: si está activo, los desplazamientos se vuelven fundidos cortos. Duraciones orientativas: **[decisión de Claude]**

| Qué | Cómo |
|---|---|
| Cambio de espacio | El contenido de la sidebar se desliza en horizontal (≈ 0,45 s, curva tipo muelle sin rebote). El degradado de la ventana se funde al nuevo tema (≈ 0,5 s). El contenido del área de trabajo hace un fundido cruzado (≈ 0,25 s). El punto actual se convierte en icono y el anterior vuelve a punto |
| Gesto o arrastre en curso | Sigue al dedo o al ratón sin retraso. Al soltar, termina o vuelve con muelle |
| Plegar o desplegar colección | La altura y la opacidad de sus proyectos (≈ 0,3 s), y el chevron gira |
| Ocultar o mostrar la sidebar (⌘\ o botón) | La sidebar se encoge hasta la barra plegada, o al revés, y la tarjeta ocupa el hueco (≈ 0,3 s) |
| Sidebar flotante (asomarse) | Entra y sale deslizando desde la izquierda con un fundido (≈ 0,2 s) |
| Cambio de vista (⌘1–4, lista de vistas) | Fundido cruzado del área de trabajo (≈ 0,2 s). La selección de la lista se mueve con `matchedGeometryEffect` |
| Cambios del tema mientras se edita | El degradado, el grano y la intensidad siguen el control al momento, sin animación extra |
| Hojas y popovers | Los del sistema |

### 5.8 Idioma: inglés y español
- **Inglés es el idioma base.** Todo texto de la interfaz pasa a catálogos de cadenas (`.xcstrings`) en StrataKit y StrataUI, con `defaultLocalization: "en"` en `Package.swift`. Incluye los menús, los atajos mostrados, los tooltips, las alertas, los nombres de las vistas (`SpaceView.title`) y Ajustes.
- **Elección del idioma:**
  - Por defecto la app sigue el idioma del sistema: español si el sistema prefiere español y, si no, inglés.
  - En Ajustes, una opción **Idioma: Sistema · English · Español**. Cambiarla guarda la preferencia de la app (`AppleLanguages` en sus propios defaults) y ofrece **Reiniciar ahora** para aplicarla.
  - **[decisión de Claude: reiniciar es lo fiable en macOS para un cambio de idioma por app]**
- **Fechas y números** con el locale del idioma elegido.
- **Errores y etiquetas de deshacer del núcleo.** Hoy `ErrorText` pasa tal cual mensajes del núcleo en inglés (Validation/Other), `RuleViolation` llega como texto de depuración y las etiquetas de deshacer son frases en español. Con dos idiomas eso ya no vale:
  - El núcleo pasa a devolver **códigos con parámetros** para los errores de validación, las violaciones de reglas y las etiquetas de deshacer.
  - La app los traduce con el catálogo.
  - El servidor MCP sigue respondiendo en inglés a partir de los mismos códigos.

  Esto resuelve dos pendientes que estaban apuntados para el plan 4.
- **Datos del usuario** (nombres de colecciones, proyectos y fases por defecto ya creadas) no se traducen. Los nombres de fase por defecto se crean en el idioma activo en el momento de crearlas. **[decisión de Claude]**

### 5.9 Arreglos que entran en este trabajo
- **Test intermitente** `saver_applies_and_saves_changes` (`SessionTests.swift`). Espera 300 ms fijos a un guardado diferido de 20 ms. Pasa a esperar con sondeo hasta que se cumpla la condición o se agote un límite generoso (p. ej. 2 s).

### 5.10 Detalles resueltos tras la revisión **[decisiones de Claude]**
- **Temas ya guardados.** Solo existen datos de desarrollo, así que no se migran. Cada hex guardado se lee como un color del campo, en el punto más cercano por tono y viveza, y desde ahí se adapta al modo. El tema por defecto (`ThemeEditor.defaultTheme`, hoy `#4A4E69`) pasa a un color dentro del rango. La paleta fija de 24 colores desaparece.
- **Esquema de la sidebar.** El color de texto que se elige (oscuro o claro) fija el `colorScheme` de todo el bloque de la sidebar, así que el vidrio, la selección, los símbolos y los textos secundarios cambian a la vez. La misma regla vale para la barra plegada y para la sidebar flotante. La flotante conserva su propia copia del degradado debajo del vidrio, como hoy, para que el texto siga sobre el degradado y no sobre la tarjeta.
- **Tarjeta del área de trabajo.**
  - Sin fondo, es la superficie del sistema y ya es legible.
  - Con fondo de color, el color sale del mismo campo (con el rango del modo). El texto de la tarjeta sigue la regla de §5.6.7, aplicada a ese color.
  - Con imagen, las columnas son translúcidas (diseño v1) y el texto va sobre la columna, no sobre la imagen.
- **El vecino durante el gesto.** Se ve la sidebar real del espacio vecino, como en el boceto, y el degradado se mezcla con el avance del gesto. `ThemeEditor` ofrece una vista previa de solo lectura del tema del vecino. Si se cancela, todo vuelve atrás sin escribir nada.
- **Nombres de fase por defecto.**
  - El idioma elegido se guarda también en la base de datos (una clave de ajustes legible por el núcleo y por el servidor MCP), con valor por defecto `en`.
  - El núcleo crea las fases por defecto en ese idioma ("To do / In progress / Done" o "Por hacer / En curso / Hecho").
  - Las fases ya creadas no se renombran.
- **Etiquetas de deshacer antiguas.** La columna `undo_groups.label` sigue siendo texto: las filas nuevas guardan un código y las antiguas, la frase en español. La app traduce lo que reconoce como código y muestra lo demás tal cual. No hay migración.
- **Alcance de los códigos.**
  - Solo pasan a códigos con parámetros los mensajes que hoy son texto libre: `Validation`, `Other`, `RuleViolation` y las etiquetas de deshacer.
  - Las demás variantes de error ya se distinguen por tipo y `ErrorText` las traduce una a una desde el catálogo.
  - El servidor MCP conserva su mapeo propio en inglés (`crates/strata-mcp/src/tools/errors.rs`) y traduce los códigos nuevos a inglés.

## 6. Lo que queda a criterio de quien lo construya
- **Los iconos exactos de SF Symbols**, salvo los ya fijados (`folder.fill` para las colecciones y `sidebar.left` para el botón de la sidebar).
- **Los rangos finos del campo de color** y la regla de armonía al añadir colores, siempre que se cumpla §5.6.7.
- **Las curvas y duraciones exactas** de §5.7, dentro de ≤ 0,45 s.
- **Cómo se implementa el arrastre interactivo:** un gesto de SwiftUI, eventos de AppKit o una extensión de `SwipeCatcher`. Debe cumplir las reglas de §5.3 y no romper los tests de `SwipeCatcherTests`.
- **La forma exacta de los códigos de error y deshacer** en el núcleo y en UniFFI.

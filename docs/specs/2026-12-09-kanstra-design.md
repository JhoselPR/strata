# Kanstra: diseño de la v1

*Fecha: 2026-12-09 · Estado: listo para aprobación*

Notación: lo marcado **[decisión de Claude]** son propuestas que no salieron del usuario y que conviene revisar. Todo lo demás lo definió o aprobó el usuario en la conversación.

---

## 1. Intención y porqué

Kanstra es un gestor de tareas y proyectos personal, a la medida de su autor. Nace porque Jira, Linear, Notion y herramientas similares se sienten **pesadas, lentas, a veces confusas, poco personalizables y con una curva de aprendizaje alta**. Jira con scrum, además, impone conceptos (épicas, historias, sprints) que resultan innecesarios, y restricciones que estorban: tareas que "desaparecen" al cambiar de sprint, o que no se pueden mover libremente de fase.

Kanstra tiene que ser lo contrario en cada uno de esos puntos.

**Qué significa éxito:**
- **Rápida.** Abre en menos de un segundo y cualquier acción se siente instantánea. Todo es local: no hay spinners.
- **Ligera.** Binario pequeño, poca memoria, sin cuentas ni configuración inicial obligatoria.
- **Clara.** Pocos conceptos. Una función que obligue a explicar un concepto nuevo se cuestiona antes de añadirla.
- **Fácil de aprender.** Se puede usar solo con el ratón desde el primer día. El teclado y la command bar aceleran, pero no son obligatorios.
- **Personalizable.** Cada proyecto se ve y se organiza como el usuario quiera.

## 2. Objetivos, no-objetivos y anti-objetivos

**Objetivos de la v1**
- App nativa de macOS, 100% local y sin red, para un solo usuario.
- Colecciones → proyectos → tareas, con espacios al estilo Arc.
- Tablero kanban con fases personalizables y reglas opcionales.
- Calendario semanal por días.
- Command bar y atajos que sustituyen a arrastrar.
- Historial, deshacer, backups diarios y export/import JSON.
- Servidor MCP local.
- Recordatorios con notificaciones locales de macOS.
- Volver al mismo punto al abrir la app.

**No-objetivos de la v1** (pueden llegar después)
- Sincronización, equipo y cuentas de usuario.
- Apps de Windows, iOS y Android.
- Bloques por hora en el calendario.
- Tareas recurrentes.
- Sprints, épicas, historias y subtareas jerárquicas.
- Comentarios en tareas, control de tiempo y vistas guardadas. **[decisión de Claude]**

**Anti-objetivos** (la harían un fracaso aunque funcione)
- Que acumule opciones hasta parecerse a Jira, o que personalizar exija pantallas de configuración enormes.
- Que algo oculte, bloquee o mueva tareas sin que el usuario lo haga. Las tareas nunca desaparecen por un cambio de periodo.
- Que se sienta lenta o "web".

## 3. Restricciones

- **Nativa.** Nada de Electron ni interfaces web (Tauri incluido).
- **Plataformas.** v1 solo macOS. Más adelante Windows, iOS y Android, todos nativos.
- **Núcleo en Rust** compartido entre plataformas.
- **Almacenamiento** en SQLite local. Funciona sin red.
- **Preparada desde ya para el futuro:** sincronización, equipo y móvil. No se construyen en la v1, pero el modelo de datos no debe impedirlos (ver §7).

## 4. Enfoques considerados

| Enfoque | A favor | En contra |
|---|---|---|
| **1. Interfaz nativa por plataforma** sobre un núcleo Rust (UniFFI): SwiftUI/AppKit en Mac, más adelante WinUI y Kotlin/Compose | La más rápida y ligera. Gestos, texto y menús de macOS reales. iOS reutiliza el código Swift | Windows y Android necesitan su propia interfaz |
| 2. Flutter sobre núcleo Rust | Una sola interfaz para las 4 plataformas | En Mac se siente "casi nativa", y pesa y consume más |
| 3. Interfaz en Rust (GPUI o Slint) | Todo en un lenguaje, muy rápida | Frameworks inmaduros: habría que construir el editor de markdown, los gestos y la accesibilidad. Móvil igualmente aparte |

Descartados: Tauri (interfaz web) y Compose Multiplatform (Java en escritorio, pesado).

**Elegido: enfoque 1.** La prioridad es que se sienta ligera, rápida y nativa, y la v1 es solo para Mac. El costo de rehacer la interfaz para Windows y Android se acepta, porque lo difícil (datos, reglas, historial, sincronización) queda en el núcleo compartido.

## 5. Modelo conceptual

### Espacios
- **General**: un único espacio, siempre presente.
- **Espacio de proyecto**: uno por proyecto. Cada uno tiene su personalización visual, sus pines, etiquetas, notas y su tablero.

### Colecciones
- Agrupan proyectos por ámbito: Trabajo, Personal, Freelance… Solo se ven en el espacio General, como un árbol.
- Tienen nombre, **símbolo** y orden. **[decisión de Claude: también tienen un color]**

### Proyectos
- Pertenecen a una colección.
- Tienen: nombre, **clave corta** de 2 a 4 letras que se usa en los IDs de tarea (CX-14) y en los iconos del selector **[decisión de Claude]**, símbolo, personalización visual, fases propias, etiquetas propias, notas, contexto, y estado activo o archivado.
- Se pueden **fijar**: los fijados aparecen primero en el selector de espacios.

### Tareas
- Campos: título, descripción (markdown), fase, prioridad, etiquetas, responsable, fecha de inicio, fecha de fin, checklist, dependencias, fijada sí/no, archivada sí/no, orden dentro de su fase.
- **Prioridades:** Urgente, Alta, Media, Baja y Sin prioridad. **[decisión de Claude]**
- **Responsable:** uno por tarea. **[decisión de Claude]**
- **Sin subtareas.** La checklist cubre ese caso.
- **Tareas sin proyecto:** forman el backlog personal y viven en el espacio General. General tiene **sus propias fases**, editables y con las mismas opciones y reglas que las de un proyecto (por defecto Por hacer, En curso y Hecho), y su propio **tablero**.
- **Recordatorio** (opcional): ver §6, Recordatorios.
- **Mover una tarea a otro proyecto** pide elegir la fase de destino (por defecto, la primera). Sus dependencias con tareas del proyecto anterior se convierten en dependencias de texto. Sus etiquetas se conservan si existe una con el mismo nombre en el destino; si no, se descartan y queda registro en el historial. **[decisión de Claude: lo de las etiquetas]**

### Fases (columnas)
- Cada proyecto define las suyas: nombre, color, orden, oculta sí/no, y la marca **"cuenta como terminada"**.
- Por defecto, un proyecto nuevo trae: Por hacer, En curso y Hecho (esta última terminada). **[decisión de Claude]**
- Por defecto el movimiento entre fases es **libre**: cualquier tarea puede ir a cualquier fase en cualquier momento.
- Al eliminar una fase, la app pregunta a qué fase pasan sus tareas.

### Reglas por fase (opcionales y desactivadas por defecto)
Es un catálogo cerrado, no un motor de reglas genérico:
1. **Solo se entra desde ciertas fases.** Ejemplo: a Hecho solo desde Revisión.
2. **Límite de tareas** en la fase.
3. **Campos obligatorios para entrar**, por ejemplo responsable o fecha de fin.
4. **No se entra con dependencias pendientes.**

Si un movimiento rompe una regla, la app explica cuál y ofrece **"mover de todas formas"**. La excepción queda en el historial. **[decisión de Claude: avisar y dejar pasar en vez de bloquear; el usuario no lo confirmó de forma explícita]**

### Etiquetas
- Pertenecen a un proyecto: nombre y color.
- El espacio General tiene sus propias etiquetas para las tareas sin proyecto.
- En General, filtrar por etiqueta agrupa las que tienen el mismo nombre en distintos proyectos. **[decisión de Claude]**

### Responsables
- Una lista global de personas que da de alta el usuario (él mismo, compañeros, clientes): nombre y un avatar de iniciales con color.
- Sirven para filtrar ("Mías") y para las dependencias de tipo persona.
- Cuando llegue el trabajo en equipo, se vinculan a cuentas reales.

### Dependencias (por tarea)
Es una lista tipo checklist, separada de la checklist normal. Cada elemento es de uno de tres tipos:
- **Persona**: un responsable, con una nota de qué se espera de él.
- **Acción externa**: texto libre.
- **Otra tarea del mismo proyecto**: se resuelve sola cuando esa tarea entra en una fase "terminada", y se reabre si la tarea vuelve atrás.

Además:
- La app no permite crear ciclos y avisa al intentarlo.
- Archivar una tarea de la que otras dependen pide confirmación.
- La tarjeta muestra "⏳ N" mientras haya dependencias pendientes.
- Las resoluciones quedan en el historial.

### Pines y símbolos
- **Tareas fijadas:** aparecen en la cuadrícula de pines de la sidebar de su proyecto y en la sección "Fijadas" del espacio General.
- **Proyectos fijados:** aparecen al principio del selector de espacios.
- **Símbolos:** un set de iconos predefinidos, con buscador, que se asignan a proyectos y colecciones. **[decisión de Claude: unos 200 iconos de una librería de licencia abierta, como Lucide o Phosphor; en v1 no se suben iconos propios]**

### Notas
- Notas en markdown por proyecto, y notas generales en el espacio General.
- El editor muestra el formato mientras se escribe (estilo Bear u Obsidian, sin vista previa aparte). Es el mismo editor que usa la descripción de las tareas.
- `[[CX-14]]` enlaza una tarea. Las imágenes pegadas se guardan en local.

### Contexto del proyecto
- Descripción (markdown), enlaces con título, datos clave libres en formato clave: valor, y la lista de notas relacionadas.
- Los enlaces del contexto también se muestran en la cabecera del proyecto.

### Archivo
- **Proyecto archivado:** sale de la sidebar y del selector, y queda de solo lectura en "Archivados" del espacio General. Se puede restaurar.
- **Tareas:** se archivan en vez de borrarse. El borrado definitivo solo existe desde Archivados.

## 6. Interfaz

Bocetos de referencia (estructura, no estilo final): `.superpowers/brainstorm/*/content/*.html` en esta carpeta.

### Ventana y sidebar
- Sidebar vertical a la izquierda. El área de trabajo es una tarjeta con esquinas redondeadas, al estilo Arc.
- Contenido de la sidebar de un proyecto, de arriba abajo: nombre y colección, botón de command bar, cuadrícula de pines, vistas (Tablero, Calendario, Contexto), notas, etiquetas y, abajo del todo, el selector de espacios.
- **Tres estados:**
  - **Fija abierta.**
  - **Plegada:** queda una barra delgada de iconos (expandir, búsqueda, vistas, pines, proyecto actual).
  - **Desplegada temporal:** al pasar el cursor por la barra plegada, la sidebar completa aparece flotando sobre el contenido y se esconde al salir.
- ⌘\ alterna entre fija y plegada.

### Selector de espacios (abajo de la sidebar)
- General siempre fijo a la izquierda. Después vienen los proyectos fijados y luego el resto, en una fila con **scroll horizontal**.
- **Deslizar dos dedos en horizontal** sobre la sidebar (o sobre la barra plegada) pasa al proyecto anterior o siguiente.
- Con teclado: ⌃⌘← y ⌃⌘→.
- Al cambiar de espacio cambian el color, los pines y el contenido.

### Espacio General
- **Vistas:** Backlog, Tablero (solo las tareas sin proyecto, con las fases de General), Calendario, Fijadas, Notas y Archivados.
- **Árbol de colecciones** con sus proyectos.
- **Backlog:** las tareas de todos los proyectos, agrupables por colección (por defecto), por fecha o por prioridad, más el grupo "Sin proyecto".
- **Calendario:** las tareas de todos los proyectos, cada una con el color de su proyecto.
- General también se puede personalizar visualmente.

### Espacio de proyecto
- **Cabecera, siempre visible:** colección › proyecto, símbolo, descripción corta, enlaces, y un resumen (tareas abiertas, cuántas vencen esta semana, la siguiente tarea y el progreso). Sirve para no perderse con la sidebar plegada.
- **Pestañas:** Tablero, Calendario, Contexto y Notas (⌘1–4).
- **Filtros rápidos:** Todas, Mías, Esta semana, más filtros por etiqueta, prioridad y responsable. No hay vistas guardadas en v1. **[decisión de Claude]**

### Tablero
- Columnas por fase, con orden manual dentro de cada columna.
- **Tarjeta:** título, etiquetas, prioridad, fecha de fin, responsable, progreso de la checklist y "⏳ N". **[decisión de Claude: qué se muestra en la tarjeta]**
- **Edición de fases en el propio tablero:** doble clic para renombrar; menú ⋯ con color, mover, límite, "cuenta como terminada", Reglas…, ocultar y eliminar; "+ Fase" al final; se reordenan arrastrando la cabecera o con ⌥← / ⌥→.

### Calendario semanal
- Solo días, sin horas. La semana empieza en lunes. **[decisión de Claude]**
- **Cómo aparecen las tareas:** una tarea con inicio y fin es una barra que cruza esos días. Si solo tiene fin, aparece ese día. Si solo tiene inicio, aparece el día de inicio. **[decisión de Claude: el caso de solo inicio]**
- **Interacciones:**
  - Arrastrar una barra cambia sus fechas, y estirar el borde cambia el fin.
  - Con teclado: ⌥← / ⌥→ mueve la tarea un día.
- **Bandeja "Sin fecha"** abajo, para arrastrar tareas al calendario.
- Las tareas en fases "terminadas" se ven atenuadas.
- En General muestra todos los proyectos; en un proyecto, solo los suyos.

### Tarea abierta
- **Panel lateral desde la derecha:** el tablero sigue visible detrás.
- **Arriba del panel:** selector Detalles | Historial, botón de pantalla completa (⌘↩), menú ⋯ y cerrar (Esc).
- Con ↑ ↓ se pasa a la tarea anterior o siguiente sin cerrar el panel.
- **Detalles:** propiedades, descripción, checklist y dependencias.
- **Pantalla completa:** los detalles al centro y el historial en una columna lateral siempre visible.

### Personalización visual (por espacio)
Inspirada en el selector de color de Arc:
- Modo automático, claro u oscuro.
- Cuadrícula de color para elegir de 1 a 3 colores (degradado de la sidebar).
- Colores rápidos, grano o textura, e intensidad.
- **Fondo del área de trabajo:** ninguno, color o imagen. Con imagen, las columnas se vuelven translúcidas para mantener la legibilidad.
- Las imágenes de fondo se copian a la carpeta de datos de la app. **[decisión de Claude]**

### Command bar (⌘K)
- Busca en todo (tareas, proyectos, colecciones, notas y contexto) con búsqueda aproximada.
- Navega a cualquier sitio y ejecuta acciones sobre lo seleccionado.
- **Crea tareas con sintaxis rápida:** `#etiqueta !prioridad @responsable ^fecha >fase`.
- Vacía, muestra lo reciente.
- Cada acción muestra su atajo.

### Atajos
- **Tablero:**
  - Las flechas mueven la selección.
  - ⌥← / ⌥→ cambia la tarea de fase y ⌥↑ / ⌥↓ la reordena.
  - ↩ abre la tarea.
- **Con una tarea seleccionada:** `N` nueva, `P` prioridad, `L` etiquetas, `D` fechas, `A` responsable, `F` fijar, ⌘⌫ archivar.
- **Globales:** ⌘K, ⌘1–4, ⌃⌘← / ⌃⌘→, ⌘\, ⌘Z / ⇧⌘Z.
- `?` muestra todos los atajos.
- **Las combinaciones con ⌥ dependen del contexto:** en el tablero mueven tareas, en una columna seleccionada mueven columnas y en el calendario mueven días.
- Los atajos no se pueden reasignar en v1. **[decisión de Claude]**

### Volver donde lo dejaste
- Al abrir la app se restauran: el espacio, la vista, los filtros, el scroll, la tarea abierta (en panel o pantalla completa), el estado de la sidebar y el tamaño y la posición de la ventana.
- Además, cada espacio recuerda su propia última vista.

### Detalles de comportamiento **[decisión de Claude]**
- **Ventanas:** una sola ventana en v1.
- **"Siguiente tarea" de la cabecera:** la tarea abierta con la fecha de fin más próxima. Si ninguna tiene fecha, la de mayor prioridad en una fase no terminada.
- **"Progreso":** tareas en fases terminadas sobre el total de tareas no archivadas del proyecto.
- **Filtro "Esta semana":** tareas cuyo rango de fechas toca la semana actual, más las vencidas que siguen abiertas.
- **Pines del espacio General:** la cuadrícula de pines de su sidebar muestra las primeras tareas fijadas de todos los proyectos. La vista "Fijadas" muestra la lista completa.
- **Fase desde el Backlog:** en el Backlog de General, cada tarea muestra su fase como un chip, y la fase se puede cambiar desde ahí sin entrar al proyecto.
- **Colecciones:**
  - Un proyecto se puede cambiar de colección arrastrándolo en el árbol o con la command bar.
  - Una colección solo se puede eliminar vacía; si no, la app pide a qué colección mover sus proyectos.
- **Archivados de General:** lista los proyectos archivados y las tareas archivadas, filtrables por proyecto.

### Recordatorios
- **Notificaciones locales de macOS**, sin red. El sistema las entrega aunque la app esté cerrada.
- **Opciones por tarea:** sin recordatorio, el día de fin, 1 día antes, o un número de días antes a elegir. Como el calendario no maneja horas, el aviso sale a una **hora global** configurable (por defecto 9:00). **[decisión de Claude]**
- **Por defecto**, las tareas con fecha de fin avisan el día de fin. Se puede cambiar en los ajustes, incluido "sin recordatorio". **[decisión de Claude]**
- **Acciones desde la notificación:** Abrir, Posponer 1 día (mueve el aviso, no la fecha) y Marcar terminada (mueve la tarea a la primera fase "terminada"; si la fase tiene reglas, se aplica la misma advertencia). **[decisión de Claude]**
- **No avisan:** las tareas archivadas ni las que están en fases terminadas.
- **Cambios con la app cerrada:** si el MCP cambia fechas mientras la app está cerrada, los avisos se reprograman al abrirla. **[decisión de Claude]**

### Primer arranque **[decisión de Claude]**
- La app abre en General, vacía, con una indicación para crear la primera colección o proyecto, o para pulsar ⌘K.
- No hay asistente ni datos de ejemplo.

## 7. Datos y persistencia

- **SQLite** en la carpeta de soporte de la app, en modo WAL para que la app y el servidor MCP escriban a la vez.
- **IDs globalmente únicos y ordenables en el tiempo** (UUIDv7 o ULID) en todas las entidades. Nada de autoincrementales como identidad, para que sea posible sincronizar más adelante. Los IDs visibles (CX-14) son solo para mostrar: clave del proyecto más un contador por proyecto.
- **Registro de cambios (historial).**
  - Cada modificación se guarda como evento: entidad, campo, valor anterior, valor nuevo, fecha y origen (usuario o MCP; más adelante, miembro del equipo).
  - Alimenta la vista Historial y el deshacer, y es la base de la sincronización futura.
  - Se conserva para siempre. **[decisión de Claude]**
- **Deshacer:** ⌘Z y ⇧⌘Z sobre las acciones propias del usuario, y sobrevive a cerrar la app. **[decisión de Claude: no deshace cambios hechos vía MCP]**
- **Backups:**
  - Copia diaria automática de la base de datos y de la carpeta de adjuntos (imágenes) en una carpeta que elige el usuario.
  - Se conservan 30 diarias y 12 semanales.
  - Si la app no se abrió un día, la copia se hace al siguiente arranque.
  - Se restauran desde la app. **[decisión de Claude: la retención y el momento de la copia]**
- **Export e import JSON:**
  - De todo o de un proyecto.
  - Con adjuntos se exporta un `.zip` (JSON más archivos); sin adjuntos, un JSON plano. **[decisión de Claude]**
  - El formato es versionado.
- **Búsqueda** con índice de texto completo (SQLite FTS5).

## 8. Servidor MCP

- Un binario pequeño, `kanstra-mcp`, incluido en la app, que usa el mismo núcleo Rust y la misma base de datos.
- **Transporte stdio**, para que lo lance el cliente MCP (Claude Desktop, Claude Code, etc.). En los ajustes de la app hay un bloque de configuración listo para copiar. **[decisión de Claude]**
- **Permite:**
  - Buscar y leer tareas, proyectos, colecciones, notas y contexto.
  - Crear, editar y mover tareas.
  - Marcar dependencias y elementos de la checklist.
  - Poner o quitar recordatorios.
  - Crear y editar notas.
- **No permite:** borrar de forma definitiva, ni cambiar fases, reglas o personalización.
- Respeta las reglas de fase. Un intento que rompe una regla devuelve un error explicativo; el agente puede reintentar indicando la excepción, y queda en el historial. **[decisión de Claude]**
- Funciona con la app cerrada. Con la app abierta, sus cambios se ven al instante.
- Todo cambio queda en el historial como "vía MCP".

## 9. Arquitectura

```
┌─────────────────────┐   ┌──────────────────┐
│  App macOS          │   │  kanstra-mcp     │
│  SwiftUI + AppKit   │   │  (stdio)         │
└─────────┬───────────┘   └────────┬─────────┘
          │ UniFFI                 │
┌─────────┴────────────────────────┴─────────┐
│  kanstra-core (Rust)                        │
│  dominio · reglas · historial/deshacer ·    │
│  búsqueda · backups · export/import ·       │
│  (futuro: sincronización)                   │
└─────────────────────┬───────────────────────┘
                      │
                 SQLite (WAL) + carpeta de adjuntos
```

- **Toda la lógica de negocio vive en el núcleo.** La app de Mac solo presenta e interactúa, para que Windows, iOS y Android reutilicen todo.
- **Detección de cambios externos:** la app nota cuando `kanstra-mcp` escribe y refresca lo afectado.
- **SwiftUI y AppKit:** SwiftUI donde sea cómodo; AppKit donde haga falta control fino (gestos del trackpad en la sidebar, editor de markdown con TextKit 2, la ventana con la sidebar que se despliega encima).

## 10. Objetivos de rendimiento **[decisión de Claude]**

- Arranque en frío hasta poder interactuar: < 1 s.
- Cambiar de espacio o de vista: < 100 ms.
- Respuesta a una acción (mover, crear, editar): < 50 ms percibidos.
- Fluidez con 10.000 tareas y 100 proyectos.
- Memoria en reposo: < 150 MB.

## 11. Qué deja preparado la v1 para el futuro

- **Sincronización y equipo:** IDs únicos globales y registro de eventos con origen. Los responsables son entidades que se podrán vincular a cuentas.
- **Móvil (iOS y Android) y Windows:** toda la lógica está en el núcleo Rust, con enlaces generados por UniFFI.
- **Textos de la interfaz:** localizables desde el principio. **[decisión de Claude: primero en español; ver §12]**

## 12. Preguntas resueltas

1. **Tareas sin proyecto:** el espacio General tiene sus propias fases y su propio tablero (§5 y §6).
2. **Recordatorios sí, recurrencia no** en la v1 (§2 y §6).

## 13. Lo que queda a criterio de quien lo construya

- La versión mínima de macOS (se recomiendan las dos últimas versiones mayores).
- Las librerías concretas: acceso a SQLite, UniFFI, editor de markdown y set de iconos.
- El mecanismo para detectar los cambios del servidor MCP.
- La estructura interna del núcleo y del esquema SQL, respetando §7.
- La firma y la distribución: en v1 es para uso propio.
- El estilo visual final: los bocetos son solo de estructura.

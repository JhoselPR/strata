# Strata: plan 4a, usar tareas en la app (macOS)

**Fecha:** 2026-12-10
**Sigue a:** el diseño de la v1 (`2026-12-09-strata-design.md`, §5 y §6), que es la referencia. Este documento solo fija el alcance del 4a y las decisiones nuevas.
**Rama sugerida:** `feat/macos-tareas`

## Intención

Hasta ahora la app solo muestra proyectos, colecciones y personalización. Las tareas solo se pueden tocar por MCP. El 4a hace que la app sirva para el trabajo diario: ver las tareas de un proyecto o de General, moverlas, crearlas, abrirlas y editarlas. Lo que falta para que sea rápida con el teclado (⌘K, atajos de una letra) y la edición de fases llegan en el 4b.

El porqué general sigue siendo el de la v1: herramientas como Jira o Linear se sienten pesadas. El tablero tiene que sentirse inmediato (< 50 ms por acción, §10) y no esconder tareas.

## Objetivos

1. **Puente de tareas.** La app (vía `strata-ffi`) llega a las tareas, fases, etiquetas, personas, checklist, dependencias e historial que el núcleo ya tiene.
2. **Tablero** en cada proyecto y en General (§6 "Tablero", sin la edición de fases).
3. **Panel de tarea** desde la derecha y su pantalla completa (§6 "Tarea abierta").
4. **Vistas de General con tareas:** Backlog, Fijadas y Archivados (§6 "Espacio General" y "Detalles de comportamiento").
5. **Resumen de Home** con la lista de tareas abiertas del proyecto.
6. **Volver donde lo dejaste:** se restaura la tarea abierta (panel o pantalla completa).
7. **Pendientes de planes anteriores** (ver más abajo), al principio.

## No-objetivos (van al 4b o al plan 5)

- Edición de fases en el tablero (renombrar, menú ⋯, "+ Fase", reglas, reordenar columnas): 4b.
- Command bar ⌘K y la creación con sintaxis rápida: 4b.
- Atajos de una letra (`N`, `P`, `L`, `D`, `A`, `F`) y la hoja `?`: 4b. En el 4a sí entran las flechas del tablero, ↩, Esc, ↑/↓ en el panel, ⌘↩, ⌥←/→ y ⌥↑/↓ para mover tareas, y ⌘⌫ archivar, porque sin ellos el tablero no se maneja.
- Filtros rápidos del proyecto (Todas, Mías, Esta semana, etiqueta, prioridad, responsable): 4b.
- Calendario, notas, contexto con editor, recordatorios y copias: plan 5. La descripción de la tarea en el 4a es un campo de texto multilínea sin vista previa de markdown.

## Anti-objetivos

- Que una tarea "desaparezca": tras crear, mover o editar, la tarea sigue visible y seleccionada.
- Que una regla de fase bloquee sin salida: la app explica qué regla falla y ofrece "Mover igualmente" (el núcleo acepta `force`, que queda en el historial).
- Que el tablero se trabe con proyectos grandes.

## Pendientes que entran primero

1. `list_archived_projects` decodifica todas las tareas archivadas en cada recarga (cada segundo). Debe leer solo lo necesario.
2. `DependencyCycle` y `HasDependents` llegan a la app en inglés: necesitan códigos y textos en/es como el resto de errores.
3. `NewTask` admite descripción (hoy crear con descripción son dos escrituras y dos pasos de deshacer).
4. Comprobar a mano que arrastrar un proyecto a otra colección en el árbol sigue funcionando con el gesto de la sidebar; si no, arreglarlo.

## Enfoques considerados

- **Panel de tarea superpuesto (elegido por el usuario):** se desliza desde la derecha encima de la tarjeta de trabajo; el tablero queda detrás sin cambiar de tamaño, como dice §6.
- Inspector nativo de macOS: más barato, pero estrecha el tablero al abrir una tarea. Descartado.
- **Arrastre con SwiftUI (`draggable`/`dropDestination`) y pilas perezosas (elegido):** el mismo mecanismo que ya usa el árbol de colecciones.
- Vista de AppKit (`NSCollectionView`): más control, bastante más trabajo. Descartado salvo que el rendimiento lo exija.

## Cómo se ve y se comporta

### Tablero
- Columnas por fase, en el orden de las fases. Las fases ocultas no aparecen. Cabecera de columna: nombre, color de la fase, número de tareas y, si tiene límite, "N/límite" (en rojo si lo supera).
- Tarjeta (§6): ID (CX-14) y título; etiquetas con su color; prioridad; fecha de fin (en rojo si vencida y abierta); responsable (iniciales); checklist "3/5"; "⏳ N" si tiene dependencias pendientes. Las tareas en fases "terminadas" se ven atenuadas.
- Arrastrar una tarjeta: a otra columna o a otra posición. Mientras se arrastra se marca el hueco de destino.
- "+ Nueva tarea" al pie de cada columna: un campo de una línea; ↩ crea y deja el campo abierto para la siguiente, Esc lo cierra.
- Teclado: flechas mueven la selección; ↩ abre el panel; ⌥←/⌥→ cambia de fase; ⌥↑/⌥↓ reordena; ⌘⌫ archiva (deshacible con ⌘Z). Si otras tareas dependen de ella, antes pide confirmación nombrando esas tareas (v1 §5); al confirmar se archiva con `force`.
- Con fondo de imagen, las columnas son translúcidas (§6 "Personalización visual").
- En General, el tablero muestra solo las tareas sin proyecto, con las fases de General.

### Regla de fase que bloquea
- Al soltar una tarjeta o usar ⌥←/→ contra una regla, la tarjeta vuelve a su sitio y aparece una alerta con la regla en palabras ("A Hecho solo se entra desde Revisión") y dos botones: "Cancelar" y "Mover igualmente".

### Panel de tarea
- Sale desde la derecha sobre la tarjeta, con sombra; ancho fijo razonable (≈ 420 pt) y redimensionable no hace falta.
- Arriba: selector Detalles | Historial, pantalla completa (⌘↩), menú ⋯ (Fijar, Archivar, Mover a otro proyecto…) y cerrar (Esc). Archivar sigue la misma confirmación que ⌘⌫.
- **Tarea archivada** (abierta desde Archivados): el panel la muestra de solo lectura, con "Restaurar" y "Eliminar definitivamente" (con confirmación). El borrado definitivo solo existe ahí (v1 §5).
- Detalles, en este orden: título editable; propiedades (fase, prioridad, etiquetas, responsable, inicio, fin, fijada); descripción (texto multilínea); checklist (añadir, marcar, editar, reordenar arrastrando, borrar); dependencias de los tres tipos de v1 §5: otra tarea del mismo ámbito (se resuelve sola), persona con nota y acción externa; las dos últimas se marcan resueltas a mano; se pueden quitar. Un ciclo se rechaza con un aviso en palabras.
- **Etiquetas y responsables:** los selectores muestran los existentes y permiten crear uno nuevo escribiendo su nombre (la etiqueta toma un color de la paleta; la persona, iniciales y color automáticos). Renombrar, recolorear y borrar etiquetas y personas llega en el 4b, junto a la edición de fases.
- Cada cambio se guarda al momento y es un paso de deshacer. El texto (título, descripción, elemento de checklist) se guarda al salir del campo o tras una pausa breve, no por cada tecla.
- ↑/↓ (con el foco fuera de un campo de texto) pasa a la tarea anterior o siguiente de la misma columna, o de la lista en Backlog/Fijadas.
- Historial: lista cronológica de eventos de la tarea y también de su checklist y sus dependencias (incluidas las resoluciones, v1 §5; necesita una consulta nueva en el núcleo), en palabras ("Movida de Por hacer a En curso", "Prioridad: alta"), con fecha y origen (app o agente).
- Pantalla completa: los detalles ocupan el centro de la tarjeta y el historial va en una columna lateral siempre visible. ⌘↩ o Esc vuelve al panel.
- Mover a otro proyecto (§5): pide destino (cualquier proyecto activo o General) y fase de destino (por defecto, la primera). También está en las tareas del tablero de General.

### General
- **Backlog:** las tareas no archivadas de todos los proyectos y las sin proyecto, agrupadas por colección y proyecto (por defecto), por fecha de fin o por prioridad; más el grupo "Sin proyecto". Cada fila: ID, título, chip de fase (menú para cambiarla sin salir), prioridad, fecha. Clic abre el panel.
- **Fijadas:** lista completa de tareas fijadas de todos los proyectos, con el mismo formato de fila.
- **Archivados:** proyectos archivados (ya existe) y tareas archivadas, filtrables por proyecto, con "Restaurar".
- **Resumen de Home:** debajo de lo que ya muestra, la lista de tareas abiertas del proyecto (no terminadas, no archivadas), ordenadas como "Siguiente tarea" (§6), hasta 10, con "Ver todas" que abre el espacio. Clic en una tarea abre el panel sin salir de Home.

### Volver donde lo dejaste
- `Session` guarda la tarea abierta y si estaba en panel o pantalla completa. Si la tarea ya no existe o está archivada, no se abre nada.

### Cambios externos (MCP)
- Las recargas que ya existen (cada segundo y al detectar escrituras) refrescan tablero, listas y panel. Si la tarea abierta desaparece, el panel se cierra. Un campo que el usuario está editando no se pisa mientras tiene el foco.

## Restricciones

- Toda la lógica de negocio sigue en el núcleo Rust; la app solo presenta. Si falta algo en el núcleo (por ejemplo, un dato que la tarjeta necesita), se añade al núcleo con sus tests.
- Rendimiento (§10): cambio de vista < 100 ms y respuesta a una acción < 50 ms percibidos, con 10.000 tareas y 100 proyectos.
- Textos nuevos en en y es (`scripts/l10n/catalog.py`).
- Accesibilidad: tarjetas y filas con etiqueta legible por VoiceOver; las acciones de arrastre tienen equivalente con teclado.
- Respeta Reduce Motion como el resto de la app.
- No se sube nada a GitHub sin que el usuario lo diga.

## Decisiones de Claude (el usuario puede corregirlas)

- La descripción en el 4a es texto plano multilínea; el editor markdown llega con el plan 5.
- Alerta con "Mover igualmente" para las reglas de fase.
- Ancho del panel ≈ 420 pt, fijo.
- Resumen de Home: hasta 10 tareas abiertas.
- ⌘⌫ archiva sin confirmación (se deshace con ⌘Z), salvo si otras tareas dependen de ella; "Eliminar definitivamente" sí confirma.
- Etiquetas y personas se crean desde los selectores del panel; su gestión completa va al 4b.
- Las tareas archivadas se abren en el panel de solo lectura.
- "Mover a otro proyecto" incluye General como destino y origen.

## Lo que queda a criterio de quien lo construya

- La forma exacta de los registros del puente (qué viaja ya resuelto, por ejemplo nombres y colores de etiquetas en la tarjeta).
- Cómo se cachean los datos del tablero entre recargas para cumplir los tiempos.
- Animaciones y espaciados, siguiendo `Motion` y lo hecho en las rondas de pulido.

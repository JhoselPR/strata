# Strata: tareas 4a, tercera ronda (panel nuevo, fechas, dependencias, Inicio)

Fecha: 2026-12-11. Rama: `feat/macos-tareas` (sin fusionar, sin subir). Parte de [2026-12-10-strata-tareas-4a-design.md](2026-12-10-strata-tareas-4a-design.md); lo que no se dice aquí sigue como allí.

## Por qué

El usuario probó la 4a a mano y encontró siete fricciones:
- crear una tarea no lleva a sus detalles;
- no se puede poner fecha de fin;
- el panel no se cierra al hacer clic fuera;
- se puede completar una tarea con dependencias pendientes sin aviso;
- en Inicio, "Abrir espacio" queda lejos del título y no hay forma de crear una tarea desde ahí;
- el panel de detalles se ve plano y con letra pequeña.

Esta ronda es un pulido de la 4a. No añade funciones de la 4b.

## Objetivos

1. **Nueva tarea abre el panel desde el principio.** Al pulsar "+", el panel se abre vacío, como borrador. La tarea se crea al escribir el título. Si se cierra sin título, no se guarda nada.
2. **Fechas que funcionan, con calendario.** Poner una fecha nunca falla por el orden inicio/fin. Elegir una fecha abre un calendario.
3. **Clic fuera cierra el panel.**
4. **Aviso al completar con dependencias pendientes.**
5. **Inicio:** "Abrir espacio" está a la altura del título del proyecto, con un "+" para una tarea nueva en el extremo derecho.
6. **Panel rediseñado según el boceto B ("Bloques"):**
   - el fondo del panel es el color de los bordes de la ventana;
   - cada parte va en su propia tarjeta;
   - la letra es más grande;
   - "Fijada" es un interruptor a la derecha del título.

## Fuera de alcance

- Un "+" en Backlog, Fijadas, Calendario o Notas.
- Cambios en el comportamiento de MCP o del agente.
- Cualquier cosa de la 4b: editar fases, ⌘K, filtros, gestión de etiquetas y personas.

## Lo que no debe pasar

- **Tareas fantasma:** un borrador cerrado sin título no deja ninguna fila ni ningún paso de deshacer.
- **Perder lo escrito:** el clic fuera guarda primero el campo que se está editando, igual que hoy al cerrar con Esc o ✕.
- **Avisos dobles:** si la fase de destino ya tiene la regla "bloquear dependencias pendientes", sale solo la alerta de la regla, no dos.

## Cómo funciona hoy (lo que se toca)

- **Panel:** `TaskPanelModel` (`openTaskId`, `open(_:siblings:)`, `close()`, `fullScreen`) y `TaskDetailModel`, una instancia por tarea abierta. La vista es `TaskPanelOverlay`, `TaskPanelView` y `TaskDetailsContent` en `StrataUI/TaskPanel.swift`. El fondo es `windowBackgroundColor`, con sombra.
- **Crear:** el pie de cada columna, "+ Nueva tarea", abre un campo `NewTaskField`; ↩ llama a `BoardModel.create(title:in:)`.
- **Fechas:** `OptionalDateRow` (`StrataUI/TaskPickers.swift`). "Añadir fecha" escribe hoy al instante. Después muestra un `DatePicker` compacto.
  - `TaskDetailModel.setDates(start:due:)` escribe las dos fechas.
  - El núcleo rechaza que el inicio sea posterior al fin (`validate_order` en `crates/strata-core/src/model/task.rs`). Por eso falla: el fin ya vale hoy.
- **Dependencias:** el núcleo bloquea un movimiento solo si la fase de destino tiene la regla `block_pending_deps`, que viene apagada. El tablero ya conoce el número de pendientes de cada tarjeta (⏳).
- **Inicio:** `ProjectSummaryCard` muestra el título arriba. "Abrir espacio" está al final, después de la lista de tareas.

## Enfoques considerados

- **Borrador sin tarea (elegido por el usuario).** El panel abre en modo borrador y la tarea nace al escribir el título. Sirve para cualquier "+", incluido el de Inicio, que no tiene columna donde escribir.
- **Título primero en la columna y después el panel.** Es más rápido para crear varias seguidas, pero no sirve para el "+" de Inicio. Descartado.
- **Crear "Sin título" al instante.** Es lo más simple, pero deja tareas fantasma y pasos de deshacer. Descartado por la tercera regla de "Lo que no debe pasar".

**Diseño del panel:** el usuario eligió B ("Bloques") entre tres bocetos. Los otros eran A ("Lista limpia") y C ("Chips bajo el título").

## Diseño

### 1. Borrador de tarea nueva

- **Dónde está el "+":**
  - el pie de cada columna del tablero, donde la tarea se crea en esa fase;
  - el "+" nuevo de la tarjeta de Inicio, donde se crea en la primera fase del proyecto.
  
  Ambos abren el panel en modo borrador, en lugar de un campo dentro de la columna. `NewTaskField` desaparece.
- **Al abrir:**
  - el panel muestra el título vacío con el foco puesto y el marcador "Título de la tarea";
  - debajo está la estructura de Detalles con los campos atenuados y sin uso hasta que exista la tarea (decisión mía, ver abajo);
  - no hay pestaña Historial ni menú ⋯.
- **Cuándo se crea la tarea:** cuando el título deja de estar vacío y se confirma, es decir, con la pausa de guardado normal, con ↩, al pasar el foco a otro campo o al cerrar el panel.
  - Al crearse, el panel pasa a ser el de esa tarea, con todos los campos activos y el foco donde estaba.
  - En el tablero, la tarjeta aparece en su columna, seleccionada y visible con scroll.
  - Crear cuenta como un solo paso de deshacer, el mismo de hoy.
- **Cerrar sin título** (Esc, ✕ o clic fuera): no se guarda nada.
- **↩ en un título recién creado:** deja el panel abierto en esa tarea, igual que hoy.

### 2. Fechas

- **"Añadir fecha" abre un calendario** en un popover, con el `DatePicker` gráfico de macOS, la semana empezando en lunes y el idioma de la app.
  - Hoy aparece marcado pero no elegido. No se escribe nada hasta que el usuario elige un día.
  - Esc o un clic fuera cierra el popover sin cambios.
- **Una fecha que ya existe** se ve como píldora ("📅 8 dic"). Al pulsarla se abre el mismo calendario. La ✕ de quitar se mantiene.
- **Orden inicio/fin:** la app nunca envía un par inválido.
  - Si el nuevo inicio queda después del fin, el fin pasa a ser ese mismo día.
  - Si el nuevo fin queda antes del inicio, el inicio pasa a ser ese mismo día.
  - Las dos fechas se guardan en una sola escritura (`setDates`) y cuentan como un solo paso de deshacer.
  - El núcleo no cambia.
- **Inicio y Fin** siguen siendo dos filas separadas en el panel, como en el boceto B.

### 3. Clic fuera cierra el panel

- Un clic en cualquier parte de la ventana que no sea el panel lo cierra. Eso incluye:
  - el fondo del tablero;
  - el espacio entre columnas;
  - el fondo de las listas y de Inicio;
  - la cabecera del proyecto;
  - la barra lateral.
- Antes de cerrar se guarda el campo en edición, igual que al cerrar con Esc o ✕.
- **Excepciones:** un clic en otra tarjeta o en otra fila de tarea abre esa tarea, como hoy. Un clic en la barra lateral también navega a donde se pulsó.
- **En pantalla completa** no hay "fuera" y no cambia nada.
- **Si hay un popover abierto** (calendario, selector de etiquetas), el primer clic fuera cierra solo el popover, como es normal en macOS.

### 4. Aviso de dependencias pendientes

- **Cuándo sale:** cuando la app va a mover una tarea a una fase de terminado (`done`) y la tarea tiene dependencias pendientes (contadas como el ⏳).
- **Qué dice:**
  - una alerta: "Esta tarea depende de N tarea(s) sin terminar";
  - debajo, la lista de esas tareas (id y título, hasta 5, y después "y N más");
  - los botones "Cancelar", que es el botón por defecto (↩), y "Completar igualmente".
- **Vale para todas las formas de completar en la app:**
  - arrastrar la tarjeta;
  - ⌥→ en el tablero;
  - el selector de fase del panel;
  - el selector de fase de Backlog y Fijadas.
- **Avisos dobles:** si la fase de destino tiene la regla `block_pending_deps`, el núcleo ya lo bloquea y sale la alerta de regla de siempre, no esta.
- **"Completar igualmente"** hace el movimiento normal, con un paso de deshacer.
- **MCP:** el agente no recibe el aviso. Su comportamiento sigue igual.

### 5. Inicio

La fila del título de la tarjeta de proyecto queda así:

```
[símbolo] Seed › Proyecto 0                 [Abrir espacio] [+]
```

- "Abrir espacio" conserva el atajo ↩ con las mismas condiciones de hoy: solo cuando no hay ninguna tarea abierta.
- El "+" abre el panel en modo borrador para ese proyecto (ver punto 1).
- El botón "Abrir espacio" del final de la tarjeta desaparece.

### 6. Panel de detalles (boceto B)

- **Fondo:** el color de los bordes de la ventana del tema activo, el mismo tono que se ve alrededor de la tarjeta de contenido. Se elimina el `windowBackgroundColor`. Se mantiene un borde sutil y la sombra hacia la izquierda.
- **Barra superior:** sin cambios. Contiene Detalles/Historial, ⤢, ⋯ y ✕.
- **Cabecera:**
  - arriba va el identificador (por ejemplo "AA-1"), monoespaciado y en gris;
  - debajo va el título editable, grande (`.title2` semibold) y en varias líneas si hace falta;
  - a la derecha del título, alineado con su primera línea, va "Fijada" con un interruptor.
  - La fila "Fijada" desaparece de las propiedades.
- **Tarjetas:** cada bloque va en su propia tarjeta redondeada, con un relleno translúcido sobre el fondo:
  - propiedades: Fase, Prioridad, Etiquetas, Responsable, Inicio y Fin;
  - descripción;
  - checklist, con el progreso "1/3" en el encabezado;
  - dependencias.
- **Tamaños de letra:**
  - las propiedades y sus valores, la descripción y los elementos de la checklist pasan de `.callout` a `.body`;
  - los encabezados de las tarjetas quedan en `.callout`, en gris.
- **Pestaña Historial:** los mismos fondo y tarjetas, con la lista dentro de una tarjeta.
- **Modo solo lectura** (tarea archivada): el mismo diseño, con el aviso "Esta tarea está archivada" como primera tarjeta.
- **Pantalla completa:** el mismo diseño a todo el ancho. La columna de historial va en su propia tarjeta.
- **Tema claro:** se mantiene un contraste legible, con la regla de texto secundario 3:1 del pulido visual.

## Decisiones mías (el usuario puede corregirlas)

- **El borrador no deja tocar otros campos hasta que hay título.** Así no hace falta guardar un borrador sin tarea, y crear sigue siendo una sola escritura. Coste si no gusta: guardar los valores del borrador y aplicarlos al crear.
- **"Cancelar" es el botón por defecto en la alerta nueva y también en la alerta de reglas de fase**, que hoy tiene "Mover igualmente" por defecto. Pulsar ↩ sin pensar no debe saltarse una regla. Era la pregunta pendiente de la ronda anterior.
- **El aviso de dependencias no se aplica al agente (MCP).** El usuario habló de completar en la app. Si se quiere para el agente, haría falta la regla de fase de la 4b.
- **Al ajustar una fecha,** la otra se mueve en silencio, sin toast. El cambio se ve en la fila de al lado.
- **El aviso de dependencias solo sale al pasar de una fase no terminada a una terminada.** Mover entre dos fases terminadas no avisa.
- **El "+" de Inicio se desactiva si el proyecto no tiene fases.**
- **El calendario escribe solo cuando el usuario pulsa un día.** El `DatePicker` gráfico siempre tiene un día seleccionado, así que no basta con mirar su valor.

## Lo que queda al constructor

- Cómo detectar el clic fuera, siempre que se cumpla el punto 3.
- Cómo obtener el color de los bordes del tema.
- Cómo modelar el borrador dentro de `TaskPanelModel` y `TaskDetailModel`.

## Pruebas

**Pruebas de modelo (StrataKit):**
- el borrador no escribe nada hasta que hay título;
- cerrar un borrador sin título no deja ni tarea ni paso de deshacer;
- un borrador con título crea la tarea en la fase indicada y el panel pasa a ella;
- el ajuste de fechas en los dos sentidos se hace en una sola escritura;
- el cálculo de "va a terminado con N pendientes" para el aviso.

**A mano en la app:**
- el clic fuera;
- el foco del título del borrador;
- el calendario;
- el aviso por cada forma de completar;
- la fila de Inicio;
- el panel en tema oscuro y claro, en español e inglés.

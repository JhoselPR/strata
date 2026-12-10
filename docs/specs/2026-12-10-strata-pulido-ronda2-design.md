# Strata: segunda ronda de pulido (macOS), diseño corto

**Fecha:** 2026-12-10
**Rama:** `feat/macos-pulido` (sigue a la primera ronda, `2026-12-10-strata-pulido-visual-design.md`)
**Aprobado por el usuario:** 2026-12-10

## Intención
Es el feedback del usuario después de probar la primera ronda. La ventana debe sentirse como una app nativa de Mac, como la app de Claude:
- las cosas no cambian de sitio;
- todo lo que se puede pulsar responde al cursor;
- cambiar de espacio se lee como un único cambio.

Desde Home se puede mirar un proyecto sin salir de Home.

## Decisiones del usuario

1. **Botón de la sidebar fijo.**
   - Va en la barra de título, justo a la derecha de los semáforos, con la misma posición y el mismo tamaño en los tres modos: fija, oculta y flotante.
   - Solo el icono, sin fondo de vidrio.
   - Al pasar el cursor aparece un fondo suave redondeado, como en Claude.

2. **Hover en todo lo que se puede pulsar.**
   - Afecta a las filas de vistas y del árbol, las pestañas del proyecto, los puntos, la casa, el ＋ y la búsqueda.
   - Es el mismo fondo suave en todos.
   - La fila seleccionada conserva su relleno más claro.

3. **Modo oculto: se mantiene la barra de iconos a la izquierda, pero menos llamativa.**
   - Sin tarjeta de vidrio ni sombra.
   - Los iconos van directamente sobre el degradado, como una franja estrecha de la sidebar.
   - Tienen hover y la vista actual queda marcada.
   - La sidebar flotante sigue apareciendo al acercar el cursor al borde, con vidrio y sombra, para que se note que se abre.

4. **Cambio de espacio sin gesto** (punto, menú, árbol o teclado).
   - La sidebar, el degradado y la tarjeta cambian juntos, con un solo fundido de 0,3 s.
   - El gesto conserva su deslizamiento.

5. **Mano al arrastrar.**
   - Mientras se arrastra la sidebar con el ratón para cambiar de espacio, el cursor es la mano cerrada.

6. **Resumen del proyecto en Home (opción A, con lo que ya existe).**
   - **Un clic** en un proyecto del árbol muestra su resumen en la tarjeta de General:
     - colección › nombre;
     - descripción y enlaces;
     - progreso;
     - tareas abiertas y tareas que vencen esta semana;
     - la tarea siguiente;
     - un botón **«Abrir espacio»**.
   - **Doble clic** abre el espacio directamente.
   - El árbol marca el proyecto que se está viendo.
   - El listado de tareas espera al plan 4.

## Enfoques
- **Resumen:**
  - (A) con los datos que el puente ya da: `project_summary` y el registro del proyecto;
  - (B) con las tareas actuales listadas, lo que adelanta el listado de tareas del puente previsto en el plan 4.
  - **El usuario eligió A.**
- Lo demás tenía una sola forma sensata de hacerse.

## Restricciones
- Se mantiene todo lo de la primera ronda:
  - Liquid Glass en macOS 26;
  - inglés y español: cada texto nuevo pasa por `L()` y el catálogo;
  - Reducir movimiento: los fundidos ya son fundidos, y el de 0,3 s se queda;
  - contraste de 4,5:1 y 3:1.
- No se sube nada a GitHub.

## Queda a criterio de quien lo construya
- **Valores exactos del hover:** alrededor del 8 % del color del texto en modo claro y del 10 % en oscuro, con esquinas de 6–7 pt.
- **Dónde vive el estado del resumen:** qué muestra General, separado de la vista (Backlog, Tablero…).
- **Clic y doble clic en el árbol:** el clic selecciona al instante y el doble clic abre, sin esperas.

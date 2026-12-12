#!/usr/bin/env python3
"""Regenerates apps/macos/Sources/StrataKit/{en,es}.lproj/Localizable.strings from the
app's L("…") calls (Spanish in ES below) and the core's error/undo code tables
(Spanish in core_es.py). Run after adding a text or a core code; it lists missing keys."""
import re, os, sys, glob
sys.path.insert(0, os.path.dirname(__file__))
from core_es import ERR_ES, UNDO_ES
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "../.."))
SRC = ROOT + "/apps/macos/Sources/"
ES = {
"Board":"Tablero","Calendar":"Calendario","Context":"Contexto","Notes":"Notas","Backlog":"Backlog","Pinned":"Fijadas","Pinned task":"Fijada","Archived":"Archivados",
"1 open":"1 abierta","%lld open":"%lld abiertas","1 due":"1 vence","%lld due":"%lld vencen","%@ · %@ this week":"%@ · %@ esta semana",
"Couldn't load the summary":"No se pudo cargar el resumen","Couldn't load":"No se pudo cargar","Couldn't complete that":"No se pudo completar",
"Couldn't read the session":"No se pudo leer la sesión","Couldn't save the session":"No se pudo guardar la sesión","Couldn't load settings":"No se pudieron cargar los ajustes",
"Couldn't load the theme":"No se pudo cargar el tema","Unsupported image":"Imagen no admitida","Use a png, jpg, jpeg, heic or webp image.":"Usa una imagen png, jpg, jpeg, heic o webp.",
"General":"General","The key must be 2 to 4 letters (A–Z) and can't be GEN.":"La clave debe tener de 2 a 4 letras (A–Z) y no puede ser GEN.",
"Another project already uses that key.":"Esa clave ya la usa otro proyecto.","Rename collection":"Renombrar colección","Rename project":"Renombrar proyecto",
"New project":"Nuevo proyecto","Name":"Nombre","Key":"Clave","Type a key of 2 to 4 letters":"Escribe una clave de 2 a 4 letras","Collection":"Colección","New…":"Nueva…",
"Collection name":"Nombre de la colección","Cancel":"Cancelar","Create":"Crear","Search symbols":"Buscar símbolo","No matching symbols":"Ningún símbolo coincide",
"Mode":"Modo","Auto":"Auto","Light":"Claro","Dark":"Oscuro",
"Grain":"Grano","Intensity":"Intensidad","Work area background":"Fondo del área de trabajo","Background":"Fondo","None":"Ninguno","Color":"Color",
"Image…":"Imagen…","Change image…":"Cambiar imagen…","Choose a background image":"Elige una imagen de fondo","Reminder time":"Hora del recordatorio","Default reminder":"Recordatorio por defecto",
"No reminder":"Sin recordatorio","On the due date":"El día de fin","N days before":"N días antes","1 day before":"1 día antes","%lld days before":"%lld días antes",
"Each task can change it on its own.":"Cada tarea puede cambiarlo por su cuenta.","Start by creating a collection or a project":"Empieza creando una colección o un proyecto",
"New collection":"Nueva colección","Color of “%@”":"Color de «%@»","Save":"Guardar","Rename":"Renombrar","No archived projects":"No hay proyectos archivados",
"Archived projects":"Proyectos archivados","Restore":"Restaurar","Show/Hide Sidebar":"Mostrar/ocultar barra lateral","Next: %@":"Siguiente: %@","Progress":"Progreso",
"Customize this space":"Personalizar este espacio","Undo":"Deshacer","Undo %@":"Deshacer %@","Redo":"Rehacer","Redo %@":"Rehacer %@",
"Connect Claude to your tasks: the MCP server uses the same data as the app.":"Conecta Claude a tus tareas: el servidor MCP usa los mismos datos que la app.",
"Bundle the app with scripts/bundle-app.sh to get the server's path":"Empaqueta la app con scripts/bundle-app.sh para obtener la ruta del servidor","Copy":"Copiar",
"Collections":"Colecciones","New collection…":"Nueva colección…","New project…":"Nuevo proyecto…","New collection or project":"Nueva colección o proyecto","Rename…":"Renombrar…",
"Color…":"Color…","Project details":"Detalles del proyecto","Change icon…":"Cambiar icono…","%lld of %lld done":"%1$lld de %2$lld hechas","Open space":"Abrir espacio","Open tasks":"Tareas abiertas","See all":"Ver todas","Customize…":"Personalizar…","Icon of “%@”":"Icono de «%@»","Delete…":"Eliminar…","Open":"Abrir","Unpin":"Desfijar","Pin":"Fijar","Move to collection":"Mover a colección","Archive":"Archivar",
"Collapse":"Contraer","Expand":"Expandir","Delete “%@”":"Eliminar «%@»",
"This collection has projects and there's no other collection to move them to. Create another collection first.":"Esta colección tiene proyectos y no hay otra a la que moverlos. Crea antes otra colección.",
"It has 1 project. Choose the collection to move it to.":"Tiene 1 proyecto. Elige a qué colección moverlo.",
"It has %lld projects. Choose the collection to move them to.":"Tiene %lld proyectos. Elige a qué colección moverlos.","Move to":"Mover a","Delete collection":"Eliminar colección",
"Couldn't open Strata's data":"No se pudieron abrir los datos de Strata","Coming soon":"Próximamente","Space":"Espacio","Previous Space":"Espacio anterior","Next Space":"Espacio siguiente",
"Reminders":"Recordatorios","Search":"Buscar","Color field":"Campo de color","Exact color":"Color exacto","Open the macOS color picker":"Abrir el selector de color de macOS",
"Quick color":"Color rápido","Remove the last color":"Quitar el último color","Add a matching color":"Añadir un color que combine",
"This color is lighter than usual in this mode; the text adjusts to stay readable.":"Este color es más claro de lo habitual en este modo; el texto se ajusta para seguir legible.",
"This color is darker than usual in this mode; the text adjusts to stay readable.":"Este color es más oscuro de lo habitual en este modo; el texto se ajusta para seguir legible.","Language":"Idioma","System":"Sistema","Restart Strata to change the language?":"¿Reiniciar Strata para cambiar el idioma?","Restart now":"Reiniciar ahora","Later":"Más tarde",
"The item was not found (%@).":"No se encontró el elemento (%@).","That key already exists: %@":"Esa clave ya existe: %@","The item is archived.":"El elemento está archivado.",
"The collection still has projects.":"La colección todavía tiene proyectos.","The item is not archived.":"El elemento no está archivado.",
"Can't undo: this changed afterwards (for example, from Claude over MCP).":"No se puede deshacer: esto cambió después (por ejemplo, desde Claude vía MCP).",
"That would create a dependency cycle.":"Eso crearía un ciclo de dependencias.",
"Other tasks depend on this one: %@.":"Otras tareas dependen de esta: %@.",
"The data is in use by another operation (for example, a restore). Try again in a moment.":"Los datos están en uso por otra operación (por ejemplo, una restauración). Inténtalo de nuevo en un momento.",
"Created":"Creada","Deleted":"Eliminada","Updated":"Actualizada","Moved from %@ to %@":"Movida de %1$@ a %2$@","%@ moved to %@":"%1$@ pasó a %2$@",
"Priority: none":"Prioridad: ninguna","Priority: low":"Prioridad: baja","Priority: medium":"Prioridad: media","Priority: high":"Prioridad: alta","Priority: urgent":"Prioridad: urgente",
"Labels: %@":"Etiquetas: %@","Labels removed":"Etiquetas quitadas","Assignee: %@":"Responsable: %@","Assignee removed":"Responsable quitado",
"Start date: %@":"Fecha de inicio: %@","Start date removed":"Fecha de inicio quitada","Due date: %@":"Fecha de fin: %@","Due date removed":"Fecha de fin quitada",
"Title: “%@”":"Título: «%@»","Description changed":"Descripción cambiada","Reordered":"Reordenada","Task pinned":"Tarea fijada","Task unpinned":"Tarea desfijada","Task archived":"Tarea archivada","Restored":"Restaurada","Moved despite a phase rule":"Movida pese a una regla de fase",
"Checklist: added “%@”":"Checklist: añadido «%@»","Checklist: removed “%@”":"Checklist: quitado «%@»","Checklist: “%@” done":"Checklist: «%@» hecho",
"Checklist: “%@” reopened":"Checklist: «%@» reabierto","Checklist: “%@” edited":"Checklist: «%@» editado",
"Dependency added: %@":"Dependencia añadida: %@","Dependency added":"Dependencia añadida","Dependency removed: %@":"Dependencia quitada: %@","Dependency removed":"Dependencia quitada",
"Dependency resolved: %@":"Dependencia resuelta: %@","Dependency resolved":"Dependencia resuelta","Dependency reopened: %@":"Dependencia reabierta: %@","Dependency reopened":"Dependencia reabierta",
"New task":"Nueva tarea","Task title":"Título de la tarea","Move blocked":"Movimiento bloqueado","Move anyway":"Mover igualmente","This task depends on %lld unfinished task(s)":"Esta tarea depende de %lld tarea(s) sin terminar","and %lld more":"y %lld más","Complete anyway":"Completar igualmente",
"Other tasks depend on this one":"Otras tareas dependen de esta","Archive anyway":"Archivar igualmente","Blocked by %lld":"Bloqueada por %lld",
"Checklist item":"Elemento de la lista",
}
ES.update({
"All projects":"Todos los proyectos","Archived tasks":"Tareas archivadas","Change phase":"Cambiar fase","Collection and project":"Colección y proyecto",
"Due date":"Fecha de fin","Group by":"Agrupar por","High":"Alta","Later on":"Más adelante","Low":"Baja","Medium":"Media","No archived tasks":"No hay tareas archivadas",
"No date":"Sin fecha","No pinned tasks":"No hay tareas fijadas","No priority":"Ninguna","No project":"Sin proyecto","No tasks":"No hay tareas","Overdue":"Vencidas",
"Phase: %@":"Fase: %@","This week":"Esta semana","Urgent":"Urgente",
})
ES.update({
"Add":"Añadir","Previous month":"Mes anterior","Next month":"Mes siguiente","Add date":"Añadir fecha","Add dependency":"Añadir dependencia","Add item":"Añadir elemento","Add labels":"Añadir etiquetas",
"Agent":"Agente","App":"App","Assignee":"Responsable","Back to panel":"Volver al panel","Back to panel (⌘↩)":"Volver al panel (⌘↩)",
"Checklist":"Checklist","Choose…":"Elegir…","Close":"Cerrar","Close (Esc)":"Cerrar (Esc)","Delete item":"Eliminar elemento",
"Delete permanently":"Eliminar definitivamente","Delete this task permanently?":"¿Eliminar esta tarea definitivamente?",
"Dependencies":"Dependencias","Description":"Descripción","Details":"Detalles","Done":"Hecho","Drag to reorder (⌥⌘↑/↓)":"Arrastra para reordenar (⌥⌘↑/↓)",
"Due":"Fin","External":"Externa","Full screen":"Pantalla completa","Full screen (⌘↩)":"Pantalla completa (⌘↩)","History":"Historial",
"Labels":"Etiquetas","More actions":"Más acciones","Move":"Mover","Move down":"Bajar","Move to another project":"Mover a otro proyecto",
"Move to another project…":"Mover a otro proyecto…","Move up":"Subir","New label":"Nueva etiqueta","New person":"Nueva persona",
"No assignee":"Sin responsable","No history yet":"Aún no hay historial","No labels yet":"Aún no hay etiquetas","No matching tasks":"Ninguna tarea coincide",
"Not done":"Sin hacer","Note":"Nota","Pending":"Pendiente","Person":"Persona","Phase":"Fase","Priority":"Prioridad","Project":"Proyecto",
"Remove date":"Quitar fecha","Remove dependency":"Quitar dependencia","Resolved":"Resuelta","Search tasks":"Buscar tareas","Start":"Inicio",
"Task":"Tarea","This can't be undone.":"Esto no se puede deshacer.","This task is archived":"Esta tarea está archivada",
"What are you waiting for?":"¿Qué estás esperando?",
})
# keys whose English value differs from the key
EN_SPECIAL = {"a11y.pinned": ("Pinned", "Fijado"),
 "rule.only_from": ("Only from: %@", "Solo desde: %@"),
 "rule.wip_limit": ("This phase is at its limit (%lld).", "Esta fase está en su límite (%lld)."),
 "rule.missing.assignee": ("It needs an assignee.", "Necesita un responsable."),
 "rule.missing.start_date": ("It needs a start date.", "Necesita fecha de inicio."),
 "rule.missing.due_date": ("It needs a due date.", "Necesita fecha de fin."),
 "rule.pending_dependencies": ("It has %lld pending dependencies.", "Tiene %lld dependencias pendientes."),
}
INT_EXPR = {"days", "projectCount"}
def spec(expr):
    return "%lld" if expr.startswith("Int(") or expr in INT_EXPR else "%@"
def keyof(lit):
    out = ""; i = 0
    while i < len(lit):
        if lit.startswith("\\(", i):
            depth = 1; j = i + 2
            while depth:
                depth += {"(":1, ")":-1}.get(lit[j], 0); j += 1
            out += spec(lit[i+2:j-1]); i = j
        else:
            out += lit[i]; i += 1
    return out
keys = set()
for f in glob.glob(SRC + "Strata*/**/*.swift", recursive=True):
    if "StrataBindings" in f: continue
    for m in re.finditer(r'\bL\("((?:[^"\\]|\\.|\\\([^)]*(?:\([^)]*\))?[^)]*\))*)"', open(f).read()):
        keys.add(keyof(m.group(1)))
en, es = {}, {}
missing = []
for k in sorted(keys):
    if k in EN_SPECIAL: en[k], es[k] = EN_SPECIAL[k]
    elif k in ES: en[k], es[k] = k, ES[k]
    else: missing.append(k)
for k, (e, s) in EN_SPECIAL.items(): en[k], es[k] = e, s
unused = set(ES) - keys
def braces(t): return re.sub(r"\{(\d)\}", lambda m: "%%%d$@" % (int(m.group(1)) + 1), t)
inv = re.findall(r'\("([a-z_.]+)", "((?:[^"\\]|\\.)*)"\)', open(ROOT + "/crates/strata-core/src/invalid.rs").read())
for code, text in inv:
    en["error." + code] = braces(text); es["error." + code] = braces(ERR_ES[code])
und = re.findall(r'\("([a-z_.]+)", "((?:[^"\\]|\\.)*)"\)', open(ROOT + "/crates/strata-core/src/undo.rs").read())
for code, text in und:
    en["undo." + code] = text; es["undo." + code] = UNDO_ES[code]
def q(s): return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'
for lang, d in (("en", en), ("es", es)):
    with open(SRC + "StrataKit/%s.lproj/Localizable.strings" % lang, "w") as fh:
        fh.write("/* Generated from the app's L(...) calls and the core's code tables. */\n")
        for k in sorted(d): fh.write("%s = %s;\n" % (q(k), q(d[k])))
print("keys", len(en), "missing", missing, "unused", sorted(unused), "inv", len(inv), "undo", len(und))

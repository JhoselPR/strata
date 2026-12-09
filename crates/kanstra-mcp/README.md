# kanstra-mcp

An MCP (Model Context Protocol) server that lets an AI client work with your
Kanstra data: it can search and read tasks, projects, collections, notes and
context, create and edit tasks, move them between phases, tick checklist items
and dependencies, set reminders, and create and edit notes.

It speaks JSON-RPC 2.0 over stdio (one JSON message per line) and opens the
same local database as the Kanstra app. Every change it makes is recorded in
the task history as coming from `mcp`, so you can tell it apart from your own.

## Configuration

The data folder is taken from `--data-dir <path>` (or `--data-dir=<path>`),
otherwise from the `KANSTRA_DATA_DIR` environment variable, otherwise
`$HOME/Library/Application Support/Kanstra` (the folder the app uses). Any other
command-line argument is an error (exit code 2). At startup the server writes
the data folder it uses to stderr.

### Claude Desktop

Add this to `claude_desktop_config.json`, using the absolute path of the binary
(add `"--data-dir", "<path>"` to `args` to use another data folder):

```json
{
  "mcpServers": {
    "kanstra": {
      "command": "/Applications/Kanstra.app/Contents/MacOS/kanstra-mcp",
      "args": []
    }
  }
}
```

### Claude Code

```sh
claude mcp add kanstra -- /Applications/Kanstra.app/Contents/MacOS/kanstra-mcp
```

(or `... kanstra-mcp --data-dir <path>`).

## Tools

Read-only:

- `search`, `list_collections`, `list_projects`, `get_project`, `list_tasks`,
  `get_task`, `calendar_week`, `list_notes`, `get_note`, `list_people`,
  `task_history`.

Write:

- Tasks: `create_task`, `quick_add`, `update_task`, `move_task`,
  `complete_task`, `move_task_to_project`, `archive_task`, `restore_task`.
- Checklist, dependencies and reminders: `add_checklist_item`,
  `set_checklist_item`, `add_dependency`, `set_dependency_resolved`,
  `set_reminder`, `snooze_reminder`.
- Notes: `create_note`, `update_note`.

Tasks are addressed by display id (`CX-14`, any case) or UUID, projects by key
(`CX`) or UUID, the space as `"general"` (or `GEN`) or a project, and notes,
collections, dependencies and checklist items by UUID. Dates are
`YYYY-MM-DD`; date and time `YYYY-MM-DDTHH:MM` (local time).

`list_tasks` is paged: it returns `{items, total, offset, truncated}`, with
`limit` (default 50, at most 200) and `offset` (default 0); its rows leave out
the description (`get_task` has it). `search` returns at most 100 results
(`limit`, default 20). A larger `limit` is an error. Tasks of an archived
project are listed only with `include_archived: true`.

### Quick add

`quick_add` reads one line: the words that are not tokens form the title.
The keywords are Spanish and ignore case and accents.

- `#label`: a label of the scope, created if missing.
- Priority: `!urgente`, `!alta`, `!media`, `!baja`.
- `@person`: an existing person.
- Due date: `^hoy`, `^mañana`, a weekday `^lun` … `^dom` (the next one, today
  included), `^DD/MM` (next occurrence) or `^YYYY-MM-DD`.
- Phase: `>name` or `>"multi word phase"` (a name or its prefix).

A token that does not parse (for example `!high`) stays in the title. Example:
`Pagar factura #finanzas !alta ^mañana`.

### Phase rules

Phase rules (WIP limit, only-from, required fields, pending dependencies) apply
to the agent too: in `move_task` and `complete_task`, and when `create_task`,
`quick_add` or `move_task_to_project` are given a phase (the task is created or
moved into the first phase, then moved to the one asked for). `force: true`
overrides them and the override is recorded in the history. If the rules refuse,
the error names the task and the phase it stayed in; the task exists, so do not
repeat the call.

## What it does not allow

There is no tool for any of these, so an agent cannot do them:

- permanently delete anything (tasks, checklist items, dependencies, notes);
- change phases, phase rules or customisation (themes, colours, symbols);
- create, archive or delete projects and collections;
- restore backups or import data.

Archiving and restoring a task is allowed: it is reversible. Archived projects
are read-only. The server opens the database per call and releases it, so it
never blocks the app from restoring a backup while idle.

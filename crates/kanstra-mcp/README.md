# kanstra-mcp

An MCP (Model Context Protocol) server that lets an AI client work with your
Kanstra data: it can search and read tasks, projects, collections, notes and
context, create and edit tasks, move them between phases, tick checklist items
and dependencies, set reminders, and create and edit notes.

It speaks JSON-RPC 2.0 over stdio (one JSON message per line) and opens the
same local database as the Kanstra app. Every change it makes is recorded in
the task history as coming from `mcp`, so you can tell it apart from your own.

## Configuration

The data folder is taken from `--data-dir <path>`, otherwise from the
`KANSTRA_DATA_DIR` environment variable, otherwise
`$HOME/Library/Application Support/Kanstra` (the folder the app uses).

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

- `search`, `list_projects`, `get_project`, `list_collections`, `list_tasks`,
  `get_task`, `list_notes`, `get_note`, `list_people`, and the other lookup
  tools reported by `tools/list`.

Write:

- Tasks: `create_task`, `quick_add`, `update_task`, `move_task`,
  `complete_task`, `move_task_to_project`, `archive_task`, `restore_task`.
- Checklist, dependencies and reminders: `add_checklist_item`,
  `set_checklist_item`, `add_dependency`, `set_dependency_resolved`,
  `set_reminder`, `snooze_reminder`.
- Notes: `create_note`, `update_note`.

Tasks are addressed by display id (`CX-14`, any case) or UUID, projects by key
(`CX`) or UUID, the space as `"general"` or a project, and notes,
collections, dependencies and checklist items by UUID. Dates are
`YYYY-MM-DD`; date and time `YYYY-MM-DDTHH:MM` (local time).

Phase rules (WIP limit, only-from, required fields, pending dependencies) apply
to the agent too; `force: true` overrides them and the override is recorded in
the history.

## What it does not allow

There is no tool for any of these, so an agent cannot do them:

- permanently delete anything (tasks, checklist items, dependencies, notes);
- change phases, phase rules or customisation (themes, colours, symbols);
- create, archive or delete projects and collections;
- restore backups or import data.

Archiving and restoring a task is allowed: it is reversible. Archived projects
are read-only. The server opens the database per call and releases it, so it
never blocks the app from restoring a backup while idle.

# Strata

Strata is a personal task and project manager for macOS. It is fast, local and needs no account. It is meant as a light alternative to Jira, Linear or Notion, with few concepts and plenty of room to customise.

- **Everything stays local:** one SQLite database on your Mac, with no network and no server.
- **Collections, projects and tasks,** with Arc-style spaces. Each project has its own kanban board with custom phases and optional rules.
- **Built-in MCP server,** so an agent such as Claude can read and manage your tasks.
- **Interface in English and Spanish.**

> **Status:** v1 is in development.
> - **Works today:**
>   - the core and the MCP server;
>   - the app's spaces, themes, board, task panel, Backlog, Pinned, Archived and Home summary;
>   - undo, and reopening where you left off.
> - **Not yet:**
>   - the Calendar, Notes and Context views show "Coming soon";
>   - the command bar and phase editing are coming in plan 4b.

## Layout

```
crates/
  strata-core/   Rust core: model, SQLite (WAL), history, undo, rules, search, backups, export/import
  strata-ffi/    UniFFI bridge that exposes the core to Swift
  strata-mcp/    Local MCP server (stdio) built on the same core
apps/macos/      SwiftUI app (SwiftPM)
  StrataKit/     Observable models, strings and app logic, with tests (Swift Testing)
  StrataUI/      Views
scripts/         Build, test and package
docs/specs/      Design documents
docs/superpowers/plans/  Implementation plans
```

All business logic lives in the core, and the app only presents it. The app and the MCP server share the same core and the same data folder, so a change made in one shows up in the other.

## Requirements

- macOS 26 and Xcode with Swift 6.2
- Stable Rust (`rustup`)

## Build and run

```bash
./scripts/bundle-app.sh
```

```bash
open build/Strata.app
```

`bundle-app.sh` does four things:
1. builds the core;
2. generates the Swift bridge;
3. builds the app in release mode;
4. packages `build/Strata.app` with the MCP server inside.

`scripts/build-core.sh` only builds the core and regenerates the bridge. The bridge lives in `apps/macos/Sources/StrataBindings` and `apps/macos/Frameworks`, which are not tracked in git.

## Tests

```bash
cargo test --workspace
```

```bash
./scripts/test-app.sh
```

`test-app.sh` regenerates the bridge and runs the app's tests.

There is also a performance test with 10,000 tasks. It only runs when asked for:

```bash
STRATA_PERF=1 swift test --package-path apps/macos --filter Performance
```

## Data

By default, data is stored in `~/Library/Application Support/Strata`: the database, attachments and daily backups. To use another folder, for example with test data, set `STRATA_DATA_DIR`:

```bash
STRATA_DATA_DIR=/path/to/data build/Strata.app/Contents/MacOS/Strata
```

Only one copy of the app can open a given data folder at a time.

## MCP server

The `strata-mcp` binary ships inside the app. **Settings › MCP** gives you a ready-to-copy configuration. To set it up by hand:

**Claude Code:**

```bash
claude mcp add strata -- "/Applications/Strata.app/Contents/MacOS/strata-mcp" --data-dir "$HOME/Library/Application Support/Strata"
```

**Claude Desktop** (`claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "strata": {
      "command": "/Applications/Strata.app/Contents/MacOS/strata-mcp",
      "args": ["--data-dir", "/Users/<you>/Library/Application Support/Strata"]
    }
  }
}
```

The server provides these tools:

| Kind | Tools |
|---|---|
| Read | `list_collections`, `list_projects`, `get_project`, `list_tasks`, `get_task`, `task_history`, `calendar_week`, `search`, `list_people` |
| Tasks | `create_task`, `quick_add`, `update_task`, `move_task`, `move_task_to_project`, `complete_task`, `archive_task`, `restore_task` |
| Details | `add_checklist_item`, `set_checklist_item`, `add_dependency`, `set_dependency_resolved`, `set_reminder`, `snooze_reminder` |
| Notes | `list_notes`, `get_note`, `create_note`, `update_note` |

Everything the agent does is recorded in the task's history, marked "Agent", and can be undone from the app.

## Development

- **Strings:** every visible string goes through `L()`. After adding strings, run `python3 scripts/l10n/catalog.py`, with the Spanish text in its `ES` dictionary, and check that it ends with `missing []`.
- **Rust formatting:** don't run `cargo fmt`, because the code doesn't follow its format.
- **Design:** the v1 design is in [docs/specs/2026-12-09-strata-design.md](docs/specs/2026-12-09-strata-design.md). Each later round has its own document in `docs/specs/`.

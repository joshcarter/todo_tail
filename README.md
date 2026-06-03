# todo_tail

`tail -f` for [`/refine`](https://github.com/) TODO files — a split-pane terminal
UI that shows what's critical, what's queued, and what was just finished, and
live-updates as the files change.

```
┌ CRITICAL — 2 open, 1 ⚠ blocked ──────────────────────────────────┐
│ ⚠ TD-12 fix the panic on empty input                             │
│ • TD-15 handle the reconnect race                                │
└──────────────────────────────────────────────────────────────────┘
┌ BACKLOG — 5 open ────────────────────────────────────────────────┐
│ • TD-20 add retry/backoff to the uploader                        │
│   • TD-20.a config knob for max attempts                         │
│ • TD-21 document the plugin API                                  │
└──────────────────────────────────────────────────────────────────┘
┌ RECENTLY FINISHED — 4 ───────────────────────────────────────────┐
│ closed — not yet swept to DONE.md                                │
│ ✓ TD-18 cache the parsed config                                  │
│ 2026-06-02                                                        │
│ ✓ TD-17 split the watcher into its own module                    │
└──────────────────────────────────────────────────────────────────┘
 q/^C quit  │  ~/Projects/titanic  │  updated 3s ago
```

## What it shows

`todo_tail` reads the TODO/DONE files maintained by the `/refine` loop and
renders three stacked panes:

| Pane | Source | Contents |
| --- | --- | --- |
| **Critical** (top) | `TODO_CRITICAL.md` | Open `[ ]` items, hierarchy preserved. **Hidden entirely when nothing is open**, so the pane only appears when something needs attention. Items with a matching `HELP_NEEDED-<id>.md` at the project root are flagged ⚠. |
| **Backlog** (middle) | `TODO_BACKLOG.md` | Open `[ ]` candidate items, hierarchy preserved. |
| **Recently finished** (bottom) | `DONE.md` + unswept `[x]` items from `TODO_CRITICAL.md`, `TODO_BACKLOG.md`, `TODO_SCRAPS.md` | Completed items, newest first. Items already checked off but not yet swept into `DONE.md` show at the very top under a yellow *“closed — not yet swept”* header; archived items follow, grouped under their `## YYYY-MM-DD` heading. |

The view refreshes automatically (within ~500 ms) whenever any watched file
changes — no need to restart.

### Expected file format

`todo_tail` follows the `/refine` conventions:

- Checkbox lines: `- [ ] TD-<id> text` (open) or `- [x] TD-<id> text` (done).
  The `*` bullet and any indentation are accepted; nesting is preserved by
  indentation.
- `DONE.md` groups completed items under `## YYYY-MM-DD ...` headings.
- A `HELP_NEEDED-<id>.md` file at the project root marks the matching critical
  item as blocked.

Missing files are treated as empty — a project that hasn't created every file
yet still works.

## Usage

```sh
# Watch the current directory
todo_tail

# Watch a specific project root
todo_tail ../titanic
```

| Key | Action |
| --- | --- |
| `q` / `Q` | quit |
| `Ctrl-C` | quit |

The app takes over the full terminal (alternate screen) and restores it on exit,
including after a panic.

### Options

```
todo_tail [PATH]      Project root (defaults to the current directory)
  -h, --help          Show help
  -V, --version       Show version
```

## Building

Requires a recent stable Rust toolchain.

```sh
cargo build --release
./target/release/todo_tail [PATH]
```

Or run directly during development:

```sh
cargo run -- ../titanic
```

## Dependencies

- [`ratatui`](https://ratatui.rs/) — terminal UI widgets and layout
- [`notify`](https://docs.rs/notify) — cross-platform filesystem change watching
- `crossterm` (re-exported by `ratatui`) — terminal backend and input events

## Roadmap

The first version is display-only. Planned next:

- Per-pane scrolling — mouse wheel, arrow keys (by line), Page Up/Down (by page)
- Optional inclusion of context notes and completed sub-items
- Configurable pane proportions
- /review status
- Status of other claude actions?
- Git status

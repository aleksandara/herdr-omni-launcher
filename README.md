# herdr-omni-launcher

A fast, extensible, keyboard- and mouse-driven omni-launcher plugin for [Herdr](https://herdr.dev), built in Rust with `ratatui` and `crossterm`.

## Overview

`herdr-omni-launcher` unifies command execution, workspace/agent navigation, file & directory browsing, full-text code search, shell history, git workflows, and remote SSH hosts into a single popup interface with live ANSI-styled previews and customizable actions.

## Features

- **Up to 10 Dedicated Tabs** (`Tab` / `Shift+Tab`, `Alt+1..9` / `Alt+0`, or mouse click):
  - **All** — Unified fuzzy search across commands, tasks, snippets, agents, listening ports, projects, files, git status/branches, and frecency-ranked items.
  - **Commands** — Auto-discovers project tasks (`mise.toml`/`mise-tasks/`, `package.json`, `Makefile`, `justfile`, `Cargo.toml`), saved `[[snippets]]`, Herdr internal keybinding actions, user `[[keys.command]]` entries, and installed plugin actions.
  - **Agents** — Indented `Workspace` → `Tab` → `Pane/Agent` tree with live 1.5s auto-refresh, status glyphs (`◉`, `◐`, `●`, `✓`), vendor-colored icons, cleaned task titles, quick blocked-agent triage (`Alt+A` approve, `Alt+D` deny, `Alt+N` next blocked, `Ctrl+M` prompt/broadcast), `Ctrl+R` inline rename, and close confirmation.
  - **Files** — Sub-bar modes for `Files (^f)`, `Dirs (^d)`, `Git Root (^g)`, `Zoxide (^x)` (including declarative `[[projects]]`), `Home (^o)`, and `All (^a)`, with `@` prefixing for AI agent panes and `Ctrl+Enter` to pivot the launcher into any directory in-place.
  - **Search** — Live full-text code search powered by `rg` (with a pure-Rust fallback), `-- <glob>` / `-g <glob>` filters, `%` pane scrollback grep, and `%` / `%refs` URL & `file:line` reference extraction.
  - **History** — Reverse-chronological, deduplicated shell history (`$HISTFILE`, `~/.zsh_history`, `~/.bash_history`).
  - **Git** — Status (staged/unstaged/untracked/conflicts), branches, commits, worktrees, stashes, GitHub **PRs** & **Issues** (`gh` with worktree + AI agent checkout), and arbitrary `git diff` expressions (e.g. `HEAD..main`, `HEAD~3`, `--staged`).
  - **Hosts** — Saved remote SSH profiles from `herdr machine list --json`.
  - **Processes** — Sub-bar modes for **All**, **Listening Ports** (`lsof`), **Processes** (`ps` sorted by CPU/MEM), and **Docker** (`docker ps -a` with live log previews, `exec`, start/stop/restart).
  - **Sources** — Automatically enabled when you define `[[custom_sources]]` in `config.toml` (any CLI list + preview + action picker).
- **Sigil Scope Filters**: Type a prefix on an empty query (`@` agents, `!` blocked, `%` panes, `$` shells, `>` commands, `+` staged, `~` unstaged); press `Backspace` to clear.
- **Multi-Select & Batch Actions**: Mark multiple items with `Ctrl+Space` or `Shift+Up`/`Shift+Down` to batch-paste paths, diff multiple files together, or batch-close panes/tabs.
- **Flexible Launch Targets**: Open interactive tools (`hunk`, `lazygit`, `fresh`, `spf`/`yazi`, and popup commands) in the **current popup**, a **new pane** (with `herdr-tilish` auto-tiling support), or a **new tab** via `Ctrl+K` Actions.
- **Live ANSI Previews**: Colorized terminal tails (`pane.read --format ansi`), syntax-highlighted files (`bat` with native fallback), and colored git diffs (`Ctrl+P` to toggle).
- **Zero Hard Dependencies**: Optional external tools (`fd`, `rg`, `bat`, `zoxide`) can be swapped or disabled in favor of built-in pure-Rust fallbacks.

## Installation

### Link Local Build

```bash
cargo build --release
herdr plugin link /path/to/herdr-omni-launcher
```

### Keybindings

Add bindings to `~/.config/herdr/config.toml` and run `herdr server reload-config`:

```toml
[[keys.command]]
key = "prefix+h"
type = "plugin_action"
command = "herdr-omni-launcher.open"
description = "omni launcher"
```

Every tab also exposes a direct plugin action:
- `herdr-omni-launcher.open` (All)
- `herdr-omni-launcher.open-commands`
- `herdr-omni-launcher.open-agents`
- `herdr-omni-launcher.open-files`
- `herdr-omni-launcher.open-search`
- `herdr-omni-launcher.open-history`
- `herdr-omni-launcher.open-git`
- `herdr-omni-launcher.open-hosts`
- `herdr-omni-launcher.open-processes`

## Keybindings & Mouse

| Key / Mouse | Action |
| :--- | :--- |
| `Tab` / `Shift+Tab` / `Alt+1..9,0` | Switch top-level tab (or click tab pill) |
| `Ctrl+F/D/G/X/O/A` | Switch `Files` sub-bar (`Files`, `Dirs`, `Git Root`, `Zoxide`, `Home`, `All`) |
| `Ctrl+Space` / `Shift+↑↓` | Mark / unmark item for batch actions |
| `Enter` (or double-click) | Execute default action (or batch action if items are marked) |
| `Ctrl+Enter` | Pivot launcher `cwd` into selected directory/worktree/project in-place |
| `Ctrl+K` / `Alt+Enter` / Right-click | Open Actions popover |
| `Ctrl+P` / `Alt+↑↓` | Toggle / scroll live preview pane |
| `Ctrl+E` / `Ctrl+T` / `Ctrl+W` / `Ctrl+Y` | Quick-open in new pane / new tab / new workspace / copy |
| `Ctrl+M` | Send prompt / broadcast to agent pane(s) |
| `Alt+A` / `Alt+D` / `Alt+N` | Approve / deny / jump to next blocked agent (`Agents` / `All`) |
| `Ctrl+R` | Rename selected tab or pane (`Agents` / `All`) |
| `Ctrl+X` | Close tab/pane (`Agents`), or terminate process / toggle container (`Processes`) |
| `Esc` | Close popover / clear marks / close launcher |

## Configuration

Optional configuration file at `~/.config/herdr/plugins/config/herdr-omni-launcher/config.toml` (all fields are optional and default to the values below):

```toml
[features]
zoxide = true
home_search = true
ripgrep_search = true
shell_history = true
remote_hosts = true
processes = true
bat_preview = true
mru_ranking = true

[tools]
editor = "fresh"
diff_tool = "hunk"
git_ui = "lazygit"
file_browser = "yazi"  # e.g. "spf", "yazi", "lf"
finder = "fd"          # or "native" for pure-Rust directory walker
grep = "rg"            # or "native" for pure-Rust search

[launch]
diff_target = "popup"  # "popup" | "pane" | "tab"
git_ui_target = "popup"
editor_target = "pane"
browser_target = "pane"
popup_commands_target = "popup"

[layout]
pane_strategy = "auto" # "auto" | "tilish" | "split_right" | "split_down"
tilish_action = "herdr-tilish.new-pane"

# Add custom context-aware actions:
# [[custom_actions]]
# label = "Open in yazi"
# command = "yazi {dir}"
# contexts = ["dir"]   # "file" | "dir" | "git" | "pane" | "command" | "all"
# target = "pane"      # "popup" | "pane" | "tab"
#
# Declarative project workspaces with startup recipes:
# [[projects]]
# name = "my-api"
# path = "~/Projects/my-api"
# startup_command = "cargo watch -x run"
# spawn_agent = "claude api-agent"
#
# Reusable prompt / command snippets:
# [[snippets]]
# title = "Review diff"
# body = "Review uncommitted changes in {git_root} for bugs and edge cases."
# category = "agent"
# auto_submit = true
#
# User-defined external data sources (enables the "Sources" tab):
# [[custom_sources]]
# name = "k8s-pods"
# icon = "☸"
# list_command = "kubectl get pods -A --no-headers"
# preview_command = "kubectl describe pod -n {0} {1}"
# action_command = "kubectl logs -f -n {0} {1}"
# target = "pane"
```

Supported placeholders in `[[custom_actions]]`: `{path}`, `{dir}`, `{cwd}`, `{file}`, `{git_root}`, `{branch}`, `{pane_id}`, `{tab_id}`, `{workspace_id}`, `{agent_status}`, `{line}`.
Supported placeholders in `[[custom_sources]]`: `{line}` (escaped), `{raw}` (unescaped), `{0}`, `{1}`, ... (split fields).

## Testing

### Unit & Integration Tests

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

### Docker End-to-End Tests

Run the full test suite and end-to-end binary checks inside an isolated Linux container:

```bash
./scripts/e2e-docker.sh
```

## License

MIT

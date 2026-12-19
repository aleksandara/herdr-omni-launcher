# herdr-omni-launcher

[![CI](https://github.com/aleksandara/herdr-omni-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/aleksandara/herdr-omni-launcher/actions/workflows/ci.yml)

A fast, extensible, keyboard- and mouse-driven omni-launcher plugin for [Herdr](https://herdr.dev), built in Rust with `ratatui` and `crossterm`.

![herdr-omni-launcher demo](assets/demo.gif)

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
- **Flexible Launch Targets**: Open interactive tools (editors, diff viewers, git TUIs, file browsers, and popup commands) in the **current popup**, a **new pane** (with `herdr-tilish` auto-tiling support), or a **new tab** via `Ctrl+K` Actions.
- **Live ANSI Previews**: Colorized terminal tails (`pane.read --format ansi`), syntax-highlighted files (`bat` with native fallback), and colored git diffs (`Ctrl+P` to toggle).
- **Zero Hard Dependencies**: Works out of the box on a plain Herdr setup — optional external tools (`fd`, `rg`, `bat`, `zoxide`, `hunk`, `lazygit`, `yazi`, `gh`, `docker`) are auto-detected and fall back cleanly to built-in Rust/Git implementations when absent.

## Requirements & Optional Tools

Only **Herdr** (v0.9.0+) and **Rust** (MSRV 1.88, for building) are required. Every external tool is optional and auto-detected on startup:

| Feature | Without extra tools (default) | Enhanced when installed |
| :--- | :--- | :--- |
| File & dir listing | Built-in pure-Rust walker | `fd` / `fdfind` |
| Code search | Built-in pure-Rust grep | `rg` (ripgrep) |
| File previews | Built-in plain-text reader | `bat` (syntax highlighting) |
| Git diffs & commits | `git diff` / `git show` piped to `less -R` | `hunk` (or custom `diff_tool`) |
| Editor | `$VISUAL` → `$EDITOR` → `nvim`/`vim`/`nano`/`vi` | Any editor via `[tools].editor` |
| Git TUI / File browser | Hidden from Actions menu | `lazygit`/`tig`/`gitui`, `yazi`/`spf`/`lf`/`ranger`/`nnn` |
| Listening ports | `lsof` (macOS/Linux) or `ss` (Linux) | — |
| GitHub PRs / Issues | Sub-modes hidden automatically | `gh` (GitHub CLI) |
| Docker containers | Sub-mode hidden automatically | `docker` |
| Zoxide history | Sub-mode hidden (unless `[[projects]]` set) | `zoxide` |

## Installation

### Herdr Plugin Manager (recommended)

Install directly through Herdr (requires Rust 1.88+ to build locally, Linux or macOS):

```sh
herdr plugin install aleksandara/herdr-omni-launcher
```

Update later with:

```sh
herdr plugin update herdr-omni-launcher
```

### Homebrew (prebuilt, no Rust required)

```sh
brew tap aleksandara/tap
brew install herdr-omni-launcher
herdr plugin link "$(brew --prefix)/share/herdr-omni-launcher"
```

### Prebuilt Release Archive (verify SHA256)

Download the archive for your platform along with `SHA256SUMS` from the [Releases](https://github.com/aleksandara/herdr-omni-launcher/releases) page, then verify the checksum before extracting:

```sh
# macOS
shasum -a 256 -c SHA256SUMS --ignore-missing

# Linux
sha256sum -c SHA256SUMS --ignore-missing

# Optional: verify GitHub build provenance attestation (requires gh CLI)
gh attestation verify herdr-omni-launcher-<version>-<target>.tar.gz --repo aleksandara/herdr-omni-launcher
```

Extract the archive and link the folder into Herdr:

```sh
tar -xzf herdr-omni-launcher-<version>-<target>.tar.gz
herdr plugin link ./herdr-omni-launcher-<version>-<target>
```

### Build & Install from Source (local link)

Requires Rust 1.88+ (Linux or macOS).

```sh
git clone https://github.com/aleksandara/herdr-omni-launcher.git
cd herdr-omni-launcher
cargo build --release
herdr plugin link "$(pwd)"
```

### Keybindings

Add a binding to `~/.config/herdr/config.toml` and run `herdr server reload-config`:

```toml
[[keys.command]]
key = "ctrl+space"
type = "plugin_action"
command = "herdr-omni-launcher.open"
description = "omni launcher"
```

Every tab also exposes a direct plugin action:
- `herdr-omni-launcher.open` (All / configured default tab)
- `herdr-omni-launcher.open-commands`
- `herdr-omni-launcher.open-agents`
- `herdr-omni-launcher.open-files`
- `herdr-omni-launcher.open-search`
- `herdr-omni-launcher.open-history`
- `herdr-omni-launcher.open-git`
- `herdr-omni-launcher.open-hosts`
- `herdr-omni-launcher.open-processes`
- `herdr-omni-launcher.open-sources`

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

Optional configuration file at `~/.config/herdr/plugins/config/herdr-omni-launcher/config.toml` (all sections and fields are optional). Generate a starter config anytime with:

```bash
./target/release/herdr-omni-launcher --init-config
```

Or inspect the full commented template in [config.example.toml](config.example.toml) (or via `--print-default-config`).

```toml
[tabs]
# Show only specific tabs (and control their order):
# enabled = ["all", "commands", "agents", "files", "search", "git"]
# Or simply hide tabs you don't use:
# disabled = ["hosts", "processes"]
# Default tab when opening without `--tab`:
# default = "all"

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
# "auto" detects installed tools and falls back cleanly with zero extra dependencies.
editor = "auto"          # $VISUAL -> $EDITOR -> nvim/vim/nano/vi (or e.g. "fresh", "hx")
diff_tool = "auto"       # hunk if installed, else built-in `git diff | less -R`
git_ui = "auto"          # lazygit / tig / gitui if installed (or "none")
file_browser = "auto"    # yazi / spf / lf / ranger / nnn if installed (or "none")
finder = "auto"          # fd / fdfind if installed, else pure-Rust walker ("native")
grep = "auto"            # rg if installed, else pure-Rust search ("native")
default_agent = "claude" # default agent kind for spawn/PR/issue actions

[launch]
# "submenu" (default): group multi-target actions under a › submenu in Ctrl+K
# "flat": list every target as a separate row
menu = "submenu"
# Single target ("pane") => direct Enter with no submenu; list => submenu (first = default)
diff = ["popup", "pane", "tab"]
git_ui = ["popup", "pane", "tab"]
editor = ["pane", "tab", "popup"]
browser = ["pane", "tab", "popup"]
popup_commands = ["popup", "pane", "tab"]
agent = ["pane", "tab"]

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

### Regenerating the Demo GIF

Record a fresh, deterministic `assets/demo.gif` against a sandboxed mock Herdr daemon and sample repository:

```bash
./scripts/record-demo.sh
```

## Security

See [SECURITY.md](SECURITY.md) for reporting vulnerabilities privately.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under the [MIT License](LICENSE).

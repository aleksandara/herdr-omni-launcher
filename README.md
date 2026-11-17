# herdr-omni-launcher

A fast, extensible omni-launcher plugin for [Herdr](https://herdr.dev), built in Rust with `ratatui` and `crossterm`.

## Features

- **Extensible Top Tabs** (`Tab` / `Shift+Tab`, `Alt+1..5`, or mouse click):
  - **All** — Unified fuzzy search across agents, workspaces, commands, git, zoxide, and files
  - **Commands** — Herdr built-in actions, `[[keys.command]]` from `config.toml`, and installed plugin actions
  - **Files** — Sub-bar mirroring `C-b C-p` plus **Home**:
    - `Files (^f)` · `Dirs (^d)` · `Git Root (^g)` · `Zoxide (^x)` · `Home (^o)` · `All (^a)`
    - Smart `@` prefixing when pasting into an AI agent pane
  - **Agents** — Indented `C-b g` tree layout (`Workspace` → `Tab` → `Pane/Agent`) with live status glyphs (`◉`, `◐`, `●`, `✓`), `Herdr Agent Icons Max` support, collapse/expand, and elapsed time
  - **Git** — Modified/untracked files, branches, recent commits, and worktrees
- **Actions Popover** (`Ctrl+K`, `Alt+Enter`, right-click, or click `Actions ^K`):
  - **Files**: Paste to pane (`Enter`), open in `fresh` in new pane right/down (`^E`), open in `fresh` in new tab (`^T`), copy path (`^Y`)
  - **Directories**: Paste to pane (`Enter`), create new tab (`^T`), create new workspace (`^W`), split pane right/down, open `yazi` in new pane (`^E`)
  - **Agents / Panes / Tabs / Workspaces**: Focus (`Enter`), expand/collapse (`Space`), close (`^X`), copy ID/CWD
- **Live Preview Pane** (`Ctrl+P` to toggle):
  - Line-numbered file previews, directory listings, live `pane.read` terminal tail, git diffs, and command details.
- **Native Herdr Theme**: Automatically reads `~/.config/herdr/config.toml` (`auto_switch`, `theme.custom.light/dark`, and built-in palettes).

## Install & Link

```bash
cargo build --release
herdr plugin link /Users/aleksandara/Projects/personal/herdr-omni-launcher
```

Add a keybinding to `~/.config/herdr/config.toml`:

```toml
[[keys.command]]
key = "prefix+space"
type = "plugin_action"
command = "herdr-omni-launcher.open"
description = "omni launcher"
```

Then run `herdr server reload-config`.

## Configuration

Optional config file at `~/.config/herdr/plugins/config/herdr-omni-launcher/config.toml`:

```toml
[features]
zoxide = true
home_search = true
ripgrep_search = true
shell_history = true
remote_hosts = true
bat_preview = true
mru_ranking = true

[tools]
editor = "fresh"
diff_tool = "hunk"
git_ui = "lazygit"
file_browser = "yazi"
finder = "fd"          # or "native" for pure-Rust walker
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

# Add custom actions for any item context ("file", "dir", "git", "pane", "all"):
# [[custom_actions]]
# label = "Open in yazi"
# command = "yazi {dir}"
# contexts = ["dir"]
# target = "pane"      # "popup" | "pane" | "tab"
```

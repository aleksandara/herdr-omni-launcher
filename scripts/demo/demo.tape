Output "/out/demo.gif"

Set Shell "bash"
Set FontSize 16
Set Width 1280
Set Height 740
Set Padding 12
Set Framerate 24
Set TypingSpeed 65ms
Set Theme "Catppuccin Mocha"

Hide
Type "cd /demo-repo && herdr-omni-launcher"
Enter
Sleep 1.2s
Show

# 1. All tab: unified fuzzy search
Sleep 1.0s
Type "auth"
Sleep 1.1s
Ctrl+U
Sleep 0.4s

# 2. Commands tab: auto-discovered tasks, snippets & Herdr actions
Tab
Sleep 1.1s
Down
Sleep 0.8s

# 3. Agents tab: workspace/tab/agent tree + live ANSI previews
Tab
Sleep 1.0s
Down
Sleep 0.5s
Down
Sleep 1.1s
Down
Sleep 1.1s

# 4. Files tab: syntax-highlighted previews
Tab
Sleep 0.9s
Down
Sleep 0.7s
Down
Sleep 0.9s

# 5. Search tab: live code grep with match highlight
Tab
Sleep 0.5s
Type "verify_token"
Sleep 1.3s
Ctrl+U
Sleep 0.4s

# 6. History tab: deduplicated shell history (synthetic container history)
Tab
Sleep 1.0s
Down
Sleep 0.8s

# 7. Git tab: staged/unstaged diff previews + Actions submenu popover
Tab
Sleep 1.1s
Down
Sleep 1.0s
Ctrl+K
Sleep 1.0s
Right
Sleep 1.1s
Down
Sleep 0.6s
Left
Sleep 0.6s
Escape
Sleep 0.4s

# 8. Processes tab: listening ports & running processes
Tab
Sleep 1.1s
Down
Sleep 0.9s
Escape

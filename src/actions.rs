//! Action catalog and execution engine.

use crate::model::{ActionEntry, ActionKind, AppContext, ItemPayload, LauncherItem};
use anyhow::Result;
use std::path::Path;
use std::process::{Command, Stdio};

/// Return the ordered list of actions for `item`.
#[must_use]
pub fn actions_for_item(item: &LauncherItem) -> Vec<ActionEntry> {
    match &item.payload {
        ItemPayload::File { .. } | ItemPayload::SearchMatch { .. } => vec![
            ActionEntry {
                kind: ActionKind::PasteToPane,
                label: "Paste path into pane".into(),
                shortcut: "Enter",
                icon: "📋",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::OpenFreshNewPaneRight,
                label: "Open in fresh (new pane right)".into(),
                shortcut: "Ctrl+E",
                icon: "📝",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenFreshNewPaneDown,
                label: "Open in fresh (new pane down)".into(),
                shortcut: "",
                icon: "📝",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenFreshNewTab,
                label: "Open in fresh (new tab)".into(),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyPath,
                label: "Copy full path".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::Dir { .. } => vec![
            ActionEntry {
                kind: ActionKind::PasteToPane,
                label: "Paste directory into pane".into(),
                shortcut: "Enter",
                icon: "📋",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CreateTabInDir,
                label: "Create new tab in directory".into(),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CreateWorkspaceInDir,
                label: "Create new workspace in directory".into(),
                shortcut: "Ctrl+W",
                icon: "▣",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SplitPaneRightInDir,
                label: "Split pane right in directory".into(),
                shortcut: "Ctrl+V",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SplitPaneDownInDir,
                label: "Split pane down in directory".into(),
                shortcut: "",
                icon: "⬓",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenYaziNewPane,
                label: "Open yazi in new pane".into(),
                shortcut: "Ctrl+E",
                icon: "📁",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyPath,
                label: "Copy full path".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::Workspace { .. } => vec![
            ActionEntry {
                kind: ActionKind::FocusTarget,
                label: "Focus workspace".into(),
                shortcut: "Enter",
                icon: "🎯",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::ToggleCollapse,
                label: "Expand / Collapse".into(),
                shortcut: "Space",
                icon: "▾",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CreateTabInDir,
                label: "Create new tab in workspace".into(),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyCwd,
                label: "Copy workspace directory".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::Tab { .. } => vec![
            ActionEntry {
                kind: ActionKind::FocusTarget,
                label: "Focus tab".into(),
                shortcut: "Enter",
                icon: "🎯",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::ToggleCollapse,
                label: "Expand / Collapse".into(),
                shortcut: "Space",
                icon: "▾",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CloseTarget,
                label: "Close tab".into(),
                shortcut: "Ctrl+X",
                icon: "✕",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyId,
                label: "Copy tab ID".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::Pane { .. } => vec![
            ActionEntry {
                kind: ActionKind::FocusTarget,
                label: "Focus pane / agent".into(),
                shortcut: "Enter",
                icon: "🎯",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::ApproveAgent,
                label: "Approve / send Enter to agent".into(),
                shortcut: "",
                icon: "✓",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SendYesToAgent,
                label: "Send 'y' + Enter to agent".into(),
                shortcut: "",
                icon: "💬",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::InterruptAgent,
                label: "Send Ctrl+C (interrupt)".into(),
                shortcut: "",
                icon: "⏹",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CreateTabInDir,
                label: "New tab in pane directory".into(),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CloseTarget,
                label: "Close pane".into(),
                shortcut: "Ctrl+X",
                icon: "✕",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyCwd,
                label: "Copy pane directory".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyId,
                label: "Copy pane ID".into(),
                shortcut: "",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::Host { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenHostInNewTab,
                label: "Attach remote Herdr in new tab".into(),
                shortcut: "Enter",
                icon: "🌐",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CopyId,
                label: "Copy host target".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::Command { .. } => vec![
            ActionEntry {
                kind: ActionKind::RunCommand,
                label: "Run command".into(),
                shortcut: "Enter",
                icon: "▶",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::RunCommandInNewPane,
                label: "Run in new pane".into(),
                shortcut: "Ctrl+E",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyCommand,
                label: "Copy command".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::HistoryCmd { .. } => vec![
            ActionEntry {
                kind: ActionKind::PasteToPane,
                label: "Paste command into pane".into(),
                shortcut: "Enter",
                icon: "📋",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::RunCommandInPane,
                label: "Run command in pane".into(),
                shortcut: "",
                icon: "▶",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::RunCommandInNewPane,
                label: "Run in new pane".into(),
                shortcut: "Ctrl+E",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyCommand,
                label: "Copy command".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::GitFile { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenHunkFileDiff,
                label: "Diff this file in hunk".into(),
                shortcut: "Enter",
                icon: "±",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkStagedDiff,
                label: "Review all staged changes in hunk".into(),
                shortcut: "",
                icon: "🟢",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkWorkingDiff,
                label: "Review all unstaged changes in hunk".into(),
                shortcut: "",
                icon: "📝",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenFreshNewPaneRight,
                label: "Open in fresh (new pane)".into(),
                shortcut: "Ctrl+E",
                icon: "📄",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::PasteToPane,
                label: "Paste path into pane".into(),
                shortcut: "Ctrl+P",
                icon: "📋",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenLazygit,
                label: "Open lazygit".into(),
                shortcut: "Ctrl+G",
                icon: "🌿",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyPath,
                label: "Copy full path".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::GitBranch { .. } => vec![
            ActionEntry {
                kind: ActionKind::CompareWithHunk,
                label: "Compare all changes vs branch in hunk".into(),
                shortcut: "Enter",
                icon: "±",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CheckoutBranch,
                label: "Checkout branch".into(),
                shortcut: "",
                icon: "🌿",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkStagedDiff,
                label: "Review staged changes in hunk".into(),
                shortcut: "",
                icon: "🟢",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkWorkingDiff,
                label: "Review unstaged changes in hunk".into(),
                shortcut: "",
                icon: "📝",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::PasteGitValue,
                label: "Paste branch name into pane".into(),
                shortcut: "",
                icon: "📋",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenLazygit,
                label: "Open lazygit".into(),
                shortcut: "Ctrl+G",
                icon: "🌿",
                is_default: false,
            },
        ],
        ItemPayload::GitCommit { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenHunkCommitShow,
                label: "Show commit in hunk".into(),
                shortcut: "Enter",
                icon: "±",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CompareWithHunk,
                label: "Compare all changes vs commit in hunk".into(),
                shortcut: "",
                icon: "±",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::PasteGitValue,
                label: "Paste commit hash into pane".into(),
                shortcut: "",
                icon: "📋",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenLazygit,
                label: "Open lazygit".into(),
                shortcut: "Ctrl+G",
                icon: "🌿",
                is_default: false,
            },
        ],
        ItemPayload::GitDiffExpr { .. } => vec![
            ActionEntry {
                kind: ActionKind::CompareWithHunk,
                label: "Run hunk diff with these args".into(),
                shortcut: "Enter",
                icon: "±",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::OpenLazygit,
                label: "Open lazygit".into(),
                shortcut: "Ctrl+G",
                icon: "🌿",
                is_default: false,
            },
        ],
        ItemPayload::GitWorktree { .. } => vec![
            ActionEntry {
                kind: ActionKind::CreateTabInDir,
                label: "Open worktree in new tab".into(),
                shortcut: "Enter",
                icon: "🗂",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CreateWorkspaceInDir,
                label: "Open worktree in new workspace".into(),
                shortcut: "Ctrl+W",
                icon: "▣",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::PasteToPane,
                label: "Paste worktree path into pane".into(),
                shortcut: "",
                icon: "📋",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyPath,
                label: "Copy worktree path".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
    }
}

/// Outcome of executing an action: whether the launcher should exit, stay open, or hand off the popup TTY.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecOutcome {
    CloseLauncher,
    StayOpen,
    RunInCurrentTerminal(String),
}

/// Execute `action` on `item`.
pub fn execute_action(
    ctx: &AppContext,
    item: &LauncherItem,
    action: ActionKind,
) -> Result<ExecOutcome> {
    match action {
        ActionKind::PasteToPane => {
            if let Some(pane_id) = &ctx.caller_pane_id
                && let Some(raw) = paste_string_for_item(ctx, item)
            {
                ctx.client.pane_send_text(pane_id, &raw)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenFreshNewPaneRight => {
            if let Some(path) = file_or_dir_path(item) {
                let dir = path.parent().unwrap_or(&ctx.cwd);
                let new_pane =
                    ctx.client
                        .pane_split(ctx.caller_pane_id.as_deref(), "right", dir)?;
                let cmd = format!("fresh {}", shell_escape(&path.to_string_lossy()));
                ctx.client.pane_run(&new_pane, &cmd)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenFreshNewPaneDown => {
            if let Some(path) = file_or_dir_path(item) {
                let dir = path.parent().unwrap_or(&ctx.cwd);
                let new_pane =
                    ctx.client
                        .pane_split(ctx.caller_pane_id.as_deref(), "down", dir)?;
                let cmd = format!("fresh {}", shell_escape(&path.to_string_lossy()));
                ctx.client.pane_run(&new_pane, &cmd)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenFreshNewTab => {
            if let Some(path) = file_or_dir_path(item) {
                let dir = path.parent().unwrap_or(&ctx.cwd);
                let new_pane = ctx
                    .client
                    .tab_create(ctx.caller_workspace_id.as_deref(), dir)?;
                let cmd = format!("fresh {}", shell_escape(&path.to_string_lossy()));
                ctx.client.pane_run(&new_pane, &cmd)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenYaziNewPane => {
            if let Some(dir) = dir_path(item, &ctx.cwd) {
                let new_pane =
                    ctx.client
                        .pane_split(ctx.caller_pane_id.as_deref(), "right", &dir)?;
                ctx.client.pane_run(&new_pane, "yazi")?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CreateTabInDir => {
            if let Some(dir) = dir_path(item, &ctx.cwd) {
                let ws_id = match &item.payload {
                    ItemPayload::Workspace { workspace_id, .. }
                    | ItemPayload::Pane { workspace_id, .. }
                    | ItemPayload::Tab { workspace_id, .. } => Some(workspace_id.as_str()),
                    _ => ctx.caller_workspace_id.as_deref(),
                };
                ctx.client.tab_create(ws_id, &dir)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CreateWorkspaceInDir => {
            if let Some(dir) = dir_path(item, &ctx.cwd) {
                ctx.client.workspace_create(&dir)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::SplitPaneRightInDir => {
            if let Some(dir) = dir_path(item, &ctx.cwd) {
                ctx.client
                    .pane_split(ctx.caller_pane_id.as_deref(), "right", &dir)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::SplitPaneDownInDir => {
            if let Some(dir) = dir_path(item, &ctx.cwd) {
                ctx.client
                    .pane_split(ctx.caller_pane_id.as_deref(), "down", &dir)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CopyPath => {
            if let Some(p) = file_or_dir_path(item) {
                copy_to_clipboard(&p.to_string_lossy());
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::FocusTarget => {
            match &item.payload {
                ItemPayload::Workspace { workspace_id, .. } => {
                    ctx.client.workspace_focus(workspace_id)?;
                }
                ItemPayload::Tab { tab_id, .. } => {
                    ctx.client.tab_focus(tab_id)?;
                }
                ItemPayload::Pane { pane_id, .. } => {
                    ctx.client.pane_focus(pane_id)?;
                }
                _ => {}
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::ToggleCollapse => Ok(ExecOutcome::StayOpen),
        ActionKind::ApproveAgent => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.pane_send_keys(pane_id, "enter")?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::SendYesToAgent => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.pane_run(pane_id, "y")?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::InterruptAgent => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.pane_send_keys(pane_id, "ctrl+c")?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::OpenHostInNewTab => {
            if let ItemPayload::Host { target, .. } = &item.payload {
                let new_pane = ctx
                    .client
                    .tab_create(ctx.caller_workspace_id.as_deref(), &ctx.cwd)?;
                ctx.client
                    .pane_run(&new_pane, &format!("herdr --remote {}", shell_escape(target)))?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CloseTarget => {
            match &item.payload {
                ItemPayload::Tab { tab_id, .. } => ctx.client.tab_close(tab_id)?,
                ItemPayload::Pane { pane_id, .. } => ctx.client.pane_close(pane_id)?,
                _ => {}
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::CopyId => {
            let id = match &item.payload {
                ItemPayload::Workspace { workspace_id, .. } => workspace_id.as_str(),
                ItemPayload::Tab { tab_id, .. } => tab_id.as_str(),
                ItemPayload::Pane { pane_id, .. } => pane_id.as_str(),
                ItemPayload::Host { target, .. } => target.as_str(),
                _ => item.id.as_str(),
            };
            copy_to_clipboard(id);
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CopyCwd => {
            if let Some(dir) = dir_path(item, &ctx.cwd) {
                copy_to_clipboard(&dir.to_string_lossy());
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::RunCommand => {
            if let ItemPayload::Command {
                command_type,
                shell_command,
                plugin_action,
                herdr_subcommand,
                ..
            } = &item.payload
            {
                if let Some((plugin_id, action_id)) = plugin_action {
                    ctx.client.plugin_action_invoke(plugin_id, action_id)?;
                } else if let Some(args) = herdr_subcommand {
                    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                    ctx.client.cli_run(&refs)?;
                } else if let Some(cmd) = shell_command {
                    let expanded = expand_env_vars(cmd);
                    if command_type == "popup" {
                        return Ok(ExecOutcome::RunInCurrentTerminal(expanded));
                    } else if command_type == "pane" {
                        let new_pane = ctx.client.pane_split(
                            ctx.caller_pane_id.as_deref(),
                            "right",
                            &ctx.cwd,
                        )?;
                        ctx.client.pane_run(&new_pane, &format!("{expanded}; exit"))?;
                    } else {
                        let _ = Command::new("sh")
                            .args(["-c", &expanded])
                            .current_dir(&ctx.cwd)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn();
                    }
                }
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::RunCommandInPane => {
            if let ItemPayload::HistoryCmd { command } = &item.payload
                && let Some(pane_id) = &ctx.caller_pane_id
            {
                ctx.client.pane_run(pane_id, command)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::RunCommandInNewPane => {
            let cmd_text = match &item.payload {
                ItemPayload::Command {
                    shell_command,
                    herdr_subcommand,
                    ..
                } => {
                    if let Some(cmd) = shell_command {
                        expand_env_vars(cmd)
                    } else if let Some(args) = herdr_subcommand {
                        format!("herdr {}", args.join(" "))
                    } else {
                        return Ok(ExecOutcome::CloseLauncher);
                    }
                }
                ItemPayload::HistoryCmd { command } => command.clone(),
                _ => return Ok(ExecOutcome::CloseLauncher),
            };
            let new_pane =
                ctx.client
                    .pane_split(ctx.caller_pane_id.as_deref(), "right", &ctx.cwd)?;
            ctx.client.pane_run(&new_pane, &cmd_text)?;
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CopyCommand => {
            let text = match &item.payload {
                ItemPayload::Command {
                    shell_command,
                    plugin_action,
                    herdr_subcommand,
                    ..
                } => {
                    if let Some(c) = shell_command {
                        c.clone()
                    } else if let Some((p, a)) = plugin_action {
                        format!("herdr plugin action invoke {p}.{a}")
                    } else if let Some(args) = herdr_subcommand {
                        format!("herdr {}", args.join(" "))
                    } else {
                        item.title.clone()
                    }
                }
                ItemPayload::HistoryCmd { command } => command.clone(),
                _ => item.title.clone(),
            };
            copy_to_clipboard(&text);
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CheckoutBranch => {
            if let ItemPayload::GitBranch { name, git_root, .. } = &item.payload {
                let _ = Command::new("git")
                    .args(["checkout", name])
                    .current_dir(git_root)
                    .output();
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenLazygit => {
            let dir = git_root_of(item, &ctx.cwd);
            let new_pane = ctx
                .client
                .pane_split(ctx.caller_pane_id.as_deref(), "right", &dir)?;
            ctx.client.pane_run(&new_pane, "lazygit")?;
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenHunkFileDiff => {
            let dir = git_root_of(item, &ctx.cwd);
            let cmd = if let ItemPayload::GitFile {
                rel_path,
                staged,
                status_code,
                ..
            } = &item.payload
            {
                let escaped_dir = shell_escape(&dir.to_string_lossy());
                let escaped_file = shell_escape(rel_path);
                if *staged {
                    format!("cd {escaped_dir} && hunk diff --staged -- {escaped_file}")
                } else if status_code == "??" {
                    format!("cd {escaped_dir} && hunk open {escaped_file}")
                } else {
                    format!("cd {escaped_dir} && hunk diff -- {escaped_file}")
                }
            } else {
                format!("cd {} && hunk diff", shell_escape(&dir.to_string_lossy()))
            };
            Ok(ExecOutcome::RunInCurrentTerminal(cmd))
        }
        ActionKind::OpenHunkStagedDiff => {
            let dir = git_root_of(item, &ctx.cwd);
            Ok(ExecOutcome::RunInCurrentTerminal(format!(
                "cd {} && hunk diff --staged",
                shell_escape(&dir.to_string_lossy())
            )))
        }
        ActionKind::OpenHunkWorkingDiff => {
            let dir = git_root_of(item, &ctx.cwd);
            Ok(ExecOutcome::RunInCurrentTerminal(format!(
                "cd {} && hunk diff",
                shell_escape(&dir.to_string_lossy())
            )))
        }
        ActionKind::CompareWithHunk => {
            let dir = git_root_of(item, &ctx.cwd);
            let escaped_dir = shell_escape(&dir.to_string_lossy());
            let cmd = match &item.payload {
                ItemPayload::GitBranch { name, .. } => {
                    format!("cd {escaped_dir} && hunk diff {}", shell_escape(name))
                }
                ItemPayload::GitCommit { hash, .. } => {
                    format!("cd {escaped_dir} && hunk diff {}", shell_escape(hash))
                }
                ItemPayload::GitDiffExpr { expr, .. } => {
                    format!("cd {escaped_dir} && hunk diff {expr}")
                }
                _ => format!("cd {escaped_dir} && hunk diff"),
            };
            Ok(ExecOutcome::RunInCurrentTerminal(cmd))
        }
        ActionKind::OpenHunkCommitShow => {
            let dir = git_root_of(item, &ctx.cwd);
            let escaped_dir = shell_escape(&dir.to_string_lossy());
            let cmd = if let ItemPayload::GitCommit { hash, .. } = &item.payload {
                format!("cd {escaped_dir} && hunk show {}", shell_escape(hash))
            } else {
                format!("cd {escaped_dir} && hunk show")
            };
            Ok(ExecOutcome::RunInCurrentTerminal(cmd))
        }
        ActionKind::PasteGitValue => {
            if let Some(pane_id) = &ctx.caller_pane_id {
                let val = match &item.payload {
                    ItemPayload::GitBranch { name, .. } => format!("{name} "),
                    ItemPayload::GitCommit { hash, .. } => format!("{hash} "),
                    _ => String::new(),
                };
                if !val.is_empty() {
                    ctx.client.pane_send_text(pane_id, &val)?;
                }
            }
            Ok(ExecOutcome::CloseLauncher)
        }
    }
}

fn paste_string_for_item(ctx: &AppContext, item: &LauncherItem) -> Option<String> {
    if let ItemPayload::HistoryCmd { command } = &item.payload {
        return Some(command.clone());
    }
    let raw = match &item.payload {
        ItemPayload::File {
            path, display_path, ..
        }
        | ItemPayload::Dir {
            path, display_path, ..
        } => {
            if display_path.starts_with("~/") || display_path.starts_with('/') {
                path.to_string_lossy().to_string()
            } else {
                display_path.clone()
            }
        }
        ItemPayload::SearchMatch {
            rel_path, line_num, ..
        } => format!("{rel_path}:{line_num}"),
        ItemPayload::GitFile { rel_path, .. } => rel_path.clone(),
        ItemPayload::GitWorktree { path, .. } => path.to_string_lossy().to_string(),
        _ => return None,
    };

    if ctx.is_agent_pane {
        Some(format!("@{raw} "))
    } else {
        Some(format!("{} ", shell_escape(&raw)))
    }
}

/// Format multiple items into a single paste string for the originating pane.
#[must_use]
pub fn batch_paste_string(ctx: &AppContext, items: &[&LauncherItem]) -> Option<String> {
    let mut out = String::new();
    for item in items {
        if let Some(part) = paste_string_for_item(ctx, item) {
            out.push_str(&part);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Execute default batch action on multiple marked items.
pub fn execute_batch_default(ctx: &AppContext, items: &[&LauncherItem]) -> Result<ExecOutcome> {
    if let Some(text) = batch_paste_string(ctx, items) {
        if let Some(pane_id) = &ctx.caller_pane_id {
            ctx.client.pane_send_text(pane_id, &text)?;
        }
        return Ok(ExecOutcome::CloseLauncher);
    }

    // Batch close panes/tabs if marked items are panes or tabs
    for item in items {
        match &item.payload {
            ItemPayload::Pane { pane_id, .. } => {
                let _ = ctx.client.pane_close(pane_id);
            }
            ItemPayload::Tab { tab_id, .. } => {
                let _ = ctx.client.tab_close(tab_id);
            }
            _ => {}
        }
    }
    Ok(ExecOutcome::StayOpen)
}

/// Build a `hunk diff -- <files...>` command for multiple marked git/file items.
#[must_use]
pub fn batch_hunk_diff_command(ctx: &AppContext, items: &[&LauncherItem]) -> Option<String> {
    let mut files = Vec::new();
    let mut root = ctx.git_root.clone().unwrap_or_else(|| ctx.cwd.clone());
    for item in items {
        match &item.payload {
            ItemPayload::GitFile {
                rel_path, git_root, ..
            } => {
                root.clone_from(git_root);
                files.push(shell_escape(rel_path));
            }
            ItemPayload::File { path, .. } => {
                files.push(shell_escape(&path.to_string_lossy()));
            }
            _ => {}
        }
    }
    if files.is_empty() {
        return None;
    }
    Some(format!(
        "cd {} && hunk diff -- {}",
        shell_escape(&root.to_string_lossy()),
        files.join(" ")
    ))
}

fn file_or_dir_path(item: &LauncherItem) -> Option<std::path::PathBuf> {
    match &item.payload {
        ItemPayload::File { path, .. }
        | ItemPayload::Dir { path, .. }
        | ItemPayload::GitFile { path, .. }
        | ItemPayload::GitWorktree { path, .. }
        | ItemPayload::SearchMatch { path, .. } => Some(path.clone()),
        _ => None,
    }
}

fn dir_path(item: &LauncherItem, fallback: &Path) -> Option<std::path::PathBuf> {
    match &item.payload {
        ItemPayload::Dir { path, .. }
        | ItemPayload::Workspace { cwd: path, .. }
        | ItemPayload::Pane { cwd: path, .. }
        | ItemPayload::GitWorktree { path, .. } => Some(path.clone()),
        ItemPayload::Tab { cwd, .. } => Some(cwd.clone().unwrap_or_else(|| fallback.to_path_buf())),
        ItemPayload::File { path, .. }
        | ItemPayload::GitFile { path, .. }
        | ItemPayload::SearchMatch { path, .. } => {
            Some(path.parent().unwrap_or(fallback).to_path_buf())
        }
        _ => None,
    }
}

fn git_root_of(item: &LauncherItem, fallback: &Path) -> std::path::PathBuf {
    match &item.payload {
        ItemPayload::GitFile { git_root, .. }
        | ItemPayload::GitBranch { git_root, .. }
        | ItemPayload::GitCommit { git_root, .. }
        | ItemPayload::GitDiffExpr { git_root, .. } => git_root.clone(),
        ItemPayload::GitWorktree { path, .. } => path.clone(),
        _ => fallback.to_path_buf(),
    }
}

fn shell_escape(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '~' | ':'))
    {
        return s.to_string();
    }
    let escaped = s.replace('\'', "'\\''");
    format!("'{escaped}'")
}

fn expand_env_vars(s: &str) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        s.replace("$HOME", &home.to_string_lossy())
    } else {
        s.to_string()
    }
}

fn copy_to_clipboard(text: &str) {
    let cmds: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    };
    for (bin, args) in cmds {
        if let Ok(mut child) = Command::new(bin)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::herdr::HerdrClient;
    use crate::model::{ItemKind, StatusTone};
    use std::path::PathBuf;

    fn test_ctx(is_agent_pane: bool) -> AppContext {
        AppContext {
            client: HerdrClient::from_env(),
            caller_pane_id: Some("w1:p1".into()),
            caller_workspace_id: Some("w1".into()),
            cwd: PathBuf::from("/repo"),
            git_root: Some(PathBuf::from("/repo")),
            home_dir: PathBuf::from("/home/user"),
            is_agent_pane,
        }
    }

    fn make_item(kind: ItemKind, payload: ItemPayload) -> LauncherItem {
        LauncherItem {
            id: "test".into(),
            kind,
            title: "test".into(),
            subtitle: String::new(),
            meta: String::new(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Normal,
            icon: String::new(),
            icon_color: None,
            search_extra: String::new(),
            score_boost: 0,
            payload,
        }
    }

    #[test]
    fn paste_string_prefixes_at_for_agent_panes_and_escapes_for_shells() {
        let item = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/my file.rs"),
                display_path: "my file.rs".into(),
            },
        );
        assert_eq!(
            paste_string_for_item(&test_ctx(true), &item).as_deref(),
            Some("@my file.rs ")
        );
        assert_eq!(
            paste_string_for_item(&test_ctx(false), &item).as_deref(),
            Some("'my file.rs' ")
        );
    }

    #[test]
    fn popup_command_returns_run_in_current_terminal() {
        let ctx = test_ctx(false);
        let item = make_item(
            ItemKind::Command,
            ItemPayload::Command {
                action_name: "cheatsheet".into(),
                command_type: "popup".into(),
                shell_command: Some("echo hi".into()),
                plugin_action: None,
                herdr_subcommand: None,
                description: String::new(),
            },
        );
        let outcome = execute_action(&ctx, &item, ActionKind::RunCommand).unwrap();
        assert_eq!(
            outcome,
            ExecOutcome::RunInCurrentTerminal("echo hi".to_string())
        );
    }

    #[test]
    fn hunk_actions_build_expected_commands_for_staged_and_branch() {
        let ctx = test_ctx(false);
        let staged = make_item(
            ItemKind::GitFile,
            ItemPayload::GitFile {
                path: PathBuf::from("/repo/src/main.rs"),
                rel_path: "src/main.rs".into(),
                status_code: "M".into(),
                staged: true,
                git_root: PathBuf::from("/repo"),
            },
        );
        assert_eq!(
            execute_action(&ctx, &staged, ActionKind::OpenHunkFileDiff).unwrap(),
            ExecOutcome::RunInCurrentTerminal(
                "cd /repo && hunk diff --staged -- src/main.rs".into()
            )
        );

        let branch = make_item(
            ItemKind::GitBranch,
            ItemPayload::GitBranch {
                name: "main".into(),
                git_root: PathBuf::from("/repo"),
            },
        );
        assert_eq!(
            execute_action(&ctx, &branch, ActionKind::CompareWithHunk).unwrap(),
            ExecOutcome::RunInCurrentTerminal("cd /repo && hunk diff main".into())
        );
    }

    #[test]
    fn batch_paste_and_hunk_diff_work_for_multiple_items() {
        let a = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/src/a.rs"),
                display_path: "src/a.rs".into(),
            },
        );
        let b = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/src/b.rs"),
                display_path: "src/b.rs".into(),
            },
        );
        let refs = [&a, &b];
        assert_eq!(
            batch_paste_string(&test_ctx(true), &refs).as_deref(),
            Some("@src/a.rs @src/b.rs ")
        );
        assert_eq!(
            batch_hunk_diff_command(&test_ctx(false), &refs).as_deref(),
            Some("cd /repo && hunk diff -- /repo/src/a.rs /repo/src/b.rs")
        );
    }

    #[test]
    fn git_diff_expr_passes_raw_args_to_hunk() {
        let ctx = test_ctx(false);
        let expr_item = make_item(
            ItemKind::GitDiffExpr,
            ItemPayload::GitDiffExpr {
                expr: "HEAD..main -- src/".into(),
                git_root: PathBuf::from("/repo"),
            },
        );
        assert_eq!(
            execute_action(&ctx, &expr_item, ActionKind::CompareWithHunk).unwrap(),
            ExecOutcome::RunInCurrentTerminal("cd /repo && hunk diff HEAD..main -- src/".into())
        );
    }
}

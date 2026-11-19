//! Action catalog and execution engine.

use crate::config::{LaunchTarget, LauncherConfig, PaneStrategy};
use crate::model::{ActionEntry, ActionKind, AppContext, ItemPayload, LauncherItem};
use anyhow::{Result, anyhow};
use std::collections::HashSet;
use std::path::Path;
use std::process::{Command, Stdio};

/// Return the ordered list of actions for `item`.
#[must_use]
pub fn actions_for_item(item: &LauncherItem, cfg: &LauncherConfig) -> Vec<ActionEntry> {
    let editor = &cfg.tools.editor;
    let diff = &cfg.tools.diff_tool;
    let git_ui = &cfg.tools.git_ui;
    let browser = &cfg.tools.file_browser;
    let tilish = cfg.uses_tilish();
    let editor_target = cfg.launch.editor_target;
    let browser_target = cfg.launch.browser_target;

    let mut actions = match &item.payload {
        ItemPayload::File { .. } | ItemPayload::SearchMatch { .. } => vec![
            ActionEntry {
                kind: ActionKind::PasteToPane,
                label: "Paste path into pane".into(),
                shortcut: "Enter",
                icon: "📋",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::OpenEditorIn(editor_target),
                label: format!("Open in {editor} ({})", target_label(editor_target)),
                shortcut: "Ctrl+E",
                icon: "📝",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenEditorIn(LaunchTarget::Tab),
                label: format!("Open in {editor} (new tab)"),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenEditorIn(LaunchTarget::Popup),
                label: format!("Open in {editor} (popup)"),
                shortcut: "",
                icon: "◫",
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
        ItemPayload::Dir { .. } => {
            let mut list = vec![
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
            ];
            if tilish {
                list.push(ActionEntry {
                    kind: ActionKind::NewPaneInDir,
                    label: "New pane in directory (tilish)".into(),
                    shortcut: "Ctrl+V",
                    icon: "◫",
                    is_default: false,
                });
            } else {
                list.push(ActionEntry {
                    kind: ActionKind::SplitPaneRightInDir,
                    label: "Split pane right in directory".into(),
                    shortcut: "Ctrl+V",
                    icon: "◫",
                    is_default: false,
                });
                list.push(ActionEntry {
                    kind: ActionKind::SplitPaneDownInDir,
                    label: "Split pane down in directory".into(),
                    shortcut: "",
                    icon: "⬓",
                    is_default: false,
                });
            }
            list.extend([
                ActionEntry {
                    kind: ActionKind::OpenBrowserIn(browser_target),
                    label: format!("Open {browser} ({})", target_label(browser_target)),
                    shortcut: "Ctrl+E",
                    icon: "📁",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::OpenBrowserIn(LaunchTarget::Tab),
                    label: format!("Open {browser} (new tab)"),
                    shortcut: "",
                    icon: "🗂",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::OpenBrowserIn(LaunchTarget::Popup),
                    label: format!("Open {browser} (popup)"),
                    shortcut: "",
                    icon: "◫",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::SpawnAgent(LaunchTarget::Pane),
                    label: "Spawn AI agent in new pane".into(),
                    shortcut: "",
                    icon: "",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::SpawnAgent(LaunchTarget::Tab),
                    label: "Spawn AI agent in new tab".into(),
                    shortcut: "",
                    icon: "",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::CopyPath,
                    label: "Copy full path".into(),
                    shortcut: "Ctrl+Y",
                    icon: "📎",
                    is_default: false,
                },
            ]);
            list
        }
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
                kind: ActionKind::SpawnAgent(LaunchTarget::Pane),
                label: "Spawn AI agent in new pane".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SpawnAgent(LaunchTarget::Tab),
                label: "Spawn AI agent in new tab".into(),
                shortcut: "",
                icon: "",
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
                kind: ActionKind::PromptAgent,
                label: "Send prompt / broadcast to agent(s)".into(),
                shortcut: "Ctrl+M",
                icon: "",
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
                kind: ActionKind::ZoomPane,
                label: "Toggle pane zoom".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::MovePaneToNewTab,
                label: "Move pane to new tab".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::MovePaneToNewWorkspace,
                label: "Move pane to new workspace".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SwapPane("left"),
                label: "Swap pane left".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SwapPane("right"),
                label: "Swap pane right".into(),
                shortcut: "",
                icon: "",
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
                kind: ActionKind::ReconnectHost,
                label: "Reconnect / authenticate machine".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::ListRemoteAgents,
                label: "List remote agents".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyId,
                label: "Copy host target".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            },
        ],
        ItemPayload::Command { command_type, .. } => {
            let mut list = vec![ActionEntry {
                kind: ActionKind::RunCommand,
                label: "Run command (default)".into(),
                shortcut: "Enter",
                icon: "▶",
                is_default: true,
            }];
            if command_type == "popup" {
                list.push(ActionEntry {
                    kind: ActionKind::RunPopupCommandIn(LaunchTarget::Pane),
                    label: "Run in new pane".into(),
                    shortcut: "Ctrl+E",
                    icon: "◫",
                    is_default: false,
                });
                list.push(ActionEntry {
                    kind: ActionKind::RunPopupCommandIn(LaunchTarget::Tab),
                    label: "Run in new tab".into(),
                    shortcut: "Ctrl+T",
                    icon: "🗂",
                    is_default: false,
                });
            } else {
                list.push(ActionEntry {
                    kind: ActionKind::RunCommandInNewPane,
                    label: "Run in new pane".into(),
                    shortcut: "Ctrl+E",
                    icon: "◫",
                    is_default: false,
                });
            }
            list.push(ActionEntry {
                kind: ActionKind::CopyCommand,
                label: "Copy command".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            });
            list
        }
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
                kind: ActionKind::OpenHunkFileDiffIn(cfg.launch.diff_target),
                label: format!("Diff file in {diff}"),
                shortcut: "Enter",
                icon: "±",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkFileDiffIn(LaunchTarget::Pane),
                label: format!("Diff file in {diff} (new pane)"),
                shortcut: "",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkFileDiffIn(LaunchTarget::Tab),
                label: format!("Diff file in {diff} (new tab)"),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkStagedDiffIn(cfg.launch.diff_target),
                label: format!("Review all staged in {diff}"),
                shortcut: "",
                icon: "🟢",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkWorkingDiffIn(cfg.launch.diff_target),
                label: format!("Review all unstaged in {diff}"),
                shortcut: "",
                icon: "📝",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenEditorIn(LaunchTarget::Pane),
                label: format!("Open in {editor} (new pane)"),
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
                kind: ActionKind::OpenLazygitIn(LaunchTarget::Popup),
                label: format!("Open {git_ui} (popup)"),
                shortcut: "Ctrl+G",
                icon: "🌿",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenLazygitIn(LaunchTarget::Pane),
                label: format!("Open {git_ui} (new pane)"),
                shortcut: "",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenLazygitIn(LaunchTarget::Tab),
                label: format!("Open {git_ui} (new tab)"),
                shortcut: "",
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
        ItemPayload::GitBranch { .. } => vec![
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(cfg.launch.diff_target),
                label: format!("Compare all changes vs branch in {diff}"),
                shortcut: "Enter",
                icon: "±",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(LaunchTarget::Pane),
                label: format!("Compare vs branch in {diff} (new pane)"),
                shortcut: "",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(LaunchTarget::Tab),
                label: format!("Compare vs branch in {diff} (new tab)"),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CheckoutBranch,
                label: "Checkout branch".into(),
                shortcut: "",
                icon: "🌿",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CreateHerdrWorktree,
                label: "Create Herdr worktree from branch".into(),
                shortcut: "",
                icon: "",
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
                kind: ActionKind::OpenLazygitIn(cfg.launch.git_ui_target),
                label: format!("Open {git_ui}"),
                shortcut: "Ctrl+G",
                icon: "🌿",
                is_default: false,
            },
        ],
        ItemPayload::GitCommit { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenHunkCommitShowIn(cfg.launch.diff_target),
                label: format!("Show commit in {diff}"),
                shortcut: "Enter",
                icon: "±",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkCommitShowIn(LaunchTarget::Pane),
                label: format!("Show commit in {diff} (new pane)"),
                shortcut: "",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenHunkCommitShowIn(LaunchTarget::Tab),
                label: format!("Show commit in {diff} (new tab)"),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(cfg.launch.diff_target),
                label: format!("Compare all changes vs commit in {diff}"),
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
                kind: ActionKind::OpenLazygitIn(cfg.launch.git_ui_target),
                label: format!("Open {git_ui}"),
                shortcut: "Ctrl+G",
                icon: "🌿",
                is_default: false,
            },
        ],
        ItemPayload::GitDiffExpr { .. } => vec![
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(cfg.launch.diff_target),
                label: format!("Run {diff} diff (default)"),
                shortcut: "Enter",
                icon: "±",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(LaunchTarget::Popup),
                label: format!("Run {diff} diff (popup)"),
                shortcut: "",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(LaunchTarget::Pane),
                label: format!("Run {diff} diff (new pane)"),
                shortcut: "Ctrl+E",
                icon: "◫",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(LaunchTarget::Tab),
                label: format!("Run {diff} diff (new tab)"),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::OpenLazygitIn(cfg.launch.git_ui_target),
                label: format!("Open {git_ui}"),
                shortcut: "Ctrl+G",
                icon: "🌿",
                is_default: false,
            },
        ],
        ItemPayload::GitWorktree { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenHerdrWorktree,
                label: "Open worktree in Herdr".into(),
                shortcut: "Enter",
                icon: "",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CreateTabInDir,
                label: "Open worktree in new tab".into(),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CreateWorkspaceInDir,
                label: "Open worktree in new workspace".into(),
                shortcut: "Ctrl+W",
                icon: "▣",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::RemoveHerdrWorktree,
                label: "Remove worktree".into(),
                shortcut: "Ctrl+X",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SpawnAgent(LaunchTarget::Pane),
                label: "Spawn AI agent in new pane".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SpawnAgent(LaunchTarget::Tab),
                label: "Spawn AI agent in new tab".into(),
                shortcut: "",
                icon: "",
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
        ItemPayload::GitStash { .. } => vec![
            ActionEntry {
                kind: ActionKind::ApplyStash,
                label: "Apply stash".into(),
                shortcut: "Enter",
                icon: "",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::PopStash,
                label: "Pop stash".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::DropStash,
                label: "Drop stash".into(),
                shortcut: "Ctrl+X",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::PasteGitValue,
                label: "Paste stash ref into pane".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
        ],
        ItemPayload::Port { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenPortUrl,
                label: "Open http://localhost:<port> in browser".into(),
                shortcut: "Enter",
                icon: "",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CopyPortOrUrl,
                label: "Copy localhost URL".into(),
                shortcut: "Ctrl+Y",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::KillPortProcess { force: false },
                label: "Kill process (SIGTERM)".into(),
                shortcut: "Ctrl+X",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::KillPortProcess { force: true },
                label: "Force kill process (SIGKILL)".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
        ],
        ItemPayload::Process { .. } => vec![
            ActionEntry {
                kind: ActionKind::CopyPid,
                label: "Copy PID".into(),
                shortcut: "Enter",
                icon: "",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::KillProcess { force: false },
                label: "Terminate process (SIGTERM)".into(),
                shortcut: "Ctrl+X",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::KillProcess { force: true },
                label: "Force kill process (SIGKILL)".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyCommand,
                label: "Copy command line".into(),
                shortcut: "Ctrl+Y",
                icon: "",
                is_default: false,
            },
        ],
        ItemPayload::Session { .. } => vec![
            ActionEntry {
                kind: ActionKind::AttachSession,
                label: "Attach session in new tab".into(),
                shortcut: "Enter",
                icon: "",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::StopSession,
                label: "Stop session".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::DeleteSession,
                label: "Delete session".into(),
                shortcut: "Ctrl+X",
                icon: "",
                is_default: false,
            },
        ],
    };

    let ctx_tag = item_context_tag(item);
    for (idx, ca) in cfg.custom_actions.iter().enumerate() {
        if ca.label.trim().is_empty() || ca.command.trim().is_empty() {
            continue;
        }
        let matches_ctx = if ca.contexts.is_empty() {
            matches!(ctx_tag, "file" | "dir")
        } else {
            ca.contexts
                .iter()
                .any(|c| c.eq_ignore_ascii_case("all") || c.eq_ignore_ascii_case(ctx_tag))
        };
        if matches_ctx {
            actions.push(ActionEntry {
                kind: ActionKind::CustomAction(idx),
                label: ca.label.clone(),
                shortcut: if ca.shortcut.is_empty() {
                    ""
                } else {
                    "custom"
                },
                icon: "",
                is_default: false,
            });
        }
    }

    actions
}

fn item_context_tag(item: &LauncherItem) -> &'static str {
    match &item.payload {
        ItemPayload::File { .. } | ItemPayload::SearchMatch { .. } => "file",
        ItemPayload::Dir { .. } | ItemPayload::GitWorktree { .. } => "dir",
        ItemPayload::GitFile { .. }
        | ItemPayload::GitBranch { .. }
        | ItemPayload::GitCommit { .. }
        | ItemPayload::GitStash { .. }
        | ItemPayload::GitDiffExpr { .. } => "git",
        ItemPayload::Pane { .. }
        | ItemPayload::Tab { .. }
        | ItemPayload::Workspace { .. }
        | ItemPayload::Session { .. } => "pane",
        ItemPayload::Command { .. }
        | ItemPayload::HistoryCmd { .. }
        | ItemPayload::Host { .. }
        | ItemPayload::Port { .. }
        | ItemPayload::Process { .. } => "command",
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
    let editor = &ctx.config.tools.editor;
    let diff = &ctx.config.tools.diff_tool;
    let git_ui = &ctx.config.tools.git_ui;
    let browser = &ctx.config.tools.file_browser;

    match action {
        ActionKind::PasteToPane => {
            if let Some(pane_id) = &ctx.caller_pane_id
                && let Some(raw) = paste_string_for_item(ctx, item)
            {
                ctx.client.pane_send_text(pane_id, &raw)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenEditorIn(target) => {
            if let Some(path) = file_or_dir_path(item) {
                let dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(&ctx.cwd);
                let line = match &item.payload {
                    ItemPayload::SearchMatch { line_num, .. } => Some(*line_num),
                    ItemPayload::File { .. } => ctx.query_line,
                    _ => None,
                };
                let cmd = editor_open_command(editor, &path, line);
                return launch_command_at(ctx, target, dir, &cmd);
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenBrowserIn(target) => {
            if let Some(dir) = dir_path(item, &ctx.cwd) {
                return launch_command_at(ctx, target, &dir, browser);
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
        ActionKind::NewPaneInDir => {
            if let Some(dir) = dir_path(item, &ctx.cwd) {
                let new_pane = create_pane_for_launch(ctx, &dir)?;
                if dir != ctx.cwd {
                    ctx.client
                        .pane_run(&new_pane, &format!("cd {}", shell_escape(&dir.to_string_lossy())))?;
                }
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
        ActionKind::ToggleCollapse | ActionKind::PromptAgent | ActionKind::SpawnAgent(_) => {
            Ok(ExecOutcome::StayOpen)
        }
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
        ActionKind::ZoomPane => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.pane_zoom(pane_id)?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::MovePaneToNewTab => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.pane_move_to_new_tab(pane_id)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::MovePaneToNewWorkspace => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.pane_move_to_new_workspace(pane_id)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::SwapPane(direction) => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.pane_swap(pane_id, direction)?;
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
        ActionKind::ReconnectHost => {
            if let ItemPayload::Host { target, .. } = &item.payload {
                return Ok(ExecOutcome::RunInCurrentTerminal(format!(
                    "herdr machine reconnect {}",
                    shell_escape(target)
                )));
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::ListRemoteAgents => {
            if let ItemPayload::Host { target, .. } = &item.payload {
                return Ok(ExecOutcome::RunInCurrentTerminal(format!(
                    "herdr --machine {} agent list; printf '\\nPress Enter to close...'; read -r _",
                    shell_escape(target)
                )));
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
                        return launch_command_at(
                            ctx,
                            ctx.config.launch.popup_commands_target,
                            &ctx.cwd,
                            &expanded,
                        );
                    } else if command_type == "pane" {
                        let new_pane = create_pane_for_launch(ctx, &ctx.cwd)?;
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
        ActionKind::RunPopupCommandIn(target) => {
            if let ItemPayload::Command {
                shell_command: Some(cmd),
                ..
            } = &item.payload
            {
                let expanded = expand_env_vars(cmd);
                return launch_command_at(ctx, target, &ctx.cwd, &expanded);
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
                        let escaped: Vec<String> = args.iter().map(|a| shell_escape(a)).collect();
                        format!("herdr {}", escaped.join(" "))
                    } else {
                        return Ok(ExecOutcome::CloseLauncher);
                    }
                }
                ItemPayload::HistoryCmd { command } => command.clone(),
                _ => return Ok(ExecOutcome::CloseLauncher),
            };
            let new_pane = create_pane_for_launch(ctx, &ctx.cwd)?;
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
                        let escaped: Vec<String> = args.iter().map(|a| shell_escape(a)).collect();
                        format!("herdr {}", escaped.join(" "))
                    } else {
                        item.title.clone()
                    }
                }
                ItemPayload::HistoryCmd { command } | ItemPayload::Process { command, .. } => {
                    command.clone()
                }
                _ => item.title.clone(),
            };
            copy_to_clipboard(&text);
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CheckoutBranch => {
            if let ItemPayload::GitBranch { name, git_root } = &item.payload {
                run_checked(
                    Command::new("git")
                        .args(["checkout", name])
                        .current_dir(git_root),
                    "git checkout",
                )?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CreateHerdrWorktree => {
            if let ItemPayload::GitBranch { name, git_root } = &item.payload {
                ctx.client.worktree_create(git_root, name)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::OpenHerdrWorktree => {
            if let ItemPayload::GitWorktree { path, .. } = &item.payload {
                ctx.client.worktree_open(path)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::RemoveHerdrWorktree => {
            if let ItemPayload::GitWorktree { path, .. } = &item.payload {
                let target_ws = ctx.client.session_snapshot().ok().and_then(|snap| {
                    snap.workspaces.into_iter().find_map(|ws| {
                        (Path::new(&ws.cwd) == path.as_path()).then_some(ws.workspace_id)
                    })
                });
                if let Some(ws_id) = target_ws {
                    ctx.client.worktree_remove(&ws_id)?;
                } else {
                    let root = ctx.git_root.as_deref().unwrap_or(&ctx.cwd);
                    run_checked(
                        Command::new("git")
                            .args(["worktree", "remove"])
                            .arg(path)
                            .current_dir(root),
                        "git worktree remove",
                    )?;
                }
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::ApplyStash => {
            if let ItemPayload::GitStash {
                reference,
                git_root,
                ..
            } = &item.payload
            {
                run_checked(
                    Command::new("git")
                        .args(["stash", "apply", reference])
                        .current_dir(git_root),
                    "git stash apply",
                )?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::PopStash => {
            if let ItemPayload::GitStash {
                reference,
                git_root,
                ..
            } = &item.payload
            {
                run_checked(
                    Command::new("git")
                        .args(["stash", "pop", reference])
                        .current_dir(git_root),
                    "git stash pop",
                )?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::DropStash => {
            if let ItemPayload::GitStash {
                reference,
                git_root,
                ..
            } = &item.payload
            {
                run_checked(
                    Command::new("git")
                        .args(["stash", "drop", reference])
                        .current_dir(git_root),
                    "git stash drop",
                )?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::OpenPortUrl => {
            if let ItemPayload::Port { port, .. } = &item.payload {
                let url = format!("http://localhost:{port}");
                let opener = if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                let _ = Command::new(opener).arg(&url).spawn();
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CopyPortOrUrl => {
            if let ItemPayload::Port { port, .. } = &item.payload {
                copy_to_clipboard(&format!("http://localhost:{port}"));
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::KillPortProcess { force } => {
            if let ItemPayload::Port { pid, .. } = &item.payload {
                let sig = if force { "-KILL" } else { "-TERM" };
                run_checked(Command::new("kill").args([sig, pid]), "kill")?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::KillProcess { force } => {
            if let ItemPayload::Process { pid, .. } = &item.payload {
                let sig = if force { "-KILL" } else { "-TERM" };
                run_checked(Command::new("kill").args([sig, pid]), "kill")?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::CopyPid => {
            match &item.payload {
                ItemPayload::Process { pid, .. } | ItemPayload::Port { pid, .. } => {
                    copy_to_clipboard(pid);
                }
                _ => {}
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::AttachSession => {
            if let ItemPayload::Session { name, .. } = &item.payload {
                let new_pane = ctx
                    .client
                    .tab_create(ctx.caller_workspace_id.as_deref(), &ctx.cwd)?;
                ctx.client.pane_run(
                    &new_pane,
                    &format!("herdr session attach {}", shell_escape(name)),
                )?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::StopSession => {
            if let ItemPayload::Session { name, .. } = &item.payload {
                ctx.client.cli_run(&["session", "stop", name])?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::DeleteSession => {
            if let ItemPayload::Session { name, .. } = &item.payload {
                ctx.client.cli_run(&["session", "delete", name])?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::OpenLazygitIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            launch_command_at(ctx, target, &dir, git_ui)
        }
        ActionKind::OpenHunkFileDiffIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            let cmd = if let ItemPayload::GitFile {
                rel_path,
                staged,
                status_code,
                ..
            } = &item.payload
            {
                let escaped_file = shell_escape(rel_path);
                if *staged {
                    format!("{diff} diff --staged -- {escaped_file}")
                } else if status_code == "??" {
                    format!("{diff} open {escaped_file}")
                } else {
                    format!("{diff} diff -- {escaped_file}")
                }
            } else {
                format!("{diff} diff")
            };
            launch_command_at(ctx, target, &dir, &cmd)
        }
        ActionKind::OpenHunkStagedDiffIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            launch_command_at(ctx, target, &dir, &format!("{diff} diff --staged"))
        }
        ActionKind::OpenHunkWorkingDiffIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            launch_command_at(ctx, target, &dir, &format!("{diff} diff"))
        }
        ActionKind::CompareWithHunkIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            let cmd = match &item.payload {
                ItemPayload::GitBranch { name, .. } => {
                    format!("{diff} diff {}", shell_escape(name))
                }
                ItemPayload::GitCommit { hash, .. } => {
                    format!("{diff} diff {}", shell_escape(hash))
                }
                ItemPayload::GitDiffExpr { expr, .. } => {
                    let escaped: Vec<String> = expr.split_whitespace().map(shell_escape).collect();
                    format!("{diff} diff {}", escaped.join(" "))
                }
                _ => format!("{diff} diff"),
            };
            launch_command_at(ctx, target, &dir, &cmd)
        }
        ActionKind::OpenHunkCommitShowIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            let cmd = if let ItemPayload::GitCommit { hash, .. } = &item.payload {
                format!("{diff} show {}", shell_escape(hash))
            } else {
                format!("{diff} show")
            };
            launch_command_at(ctx, target, &dir, &cmd)
        }
        ActionKind::PasteGitValue => {
            if let Some(pane_id) = &ctx.caller_pane_id {
                let val = match &item.payload {
                    ItemPayload::GitBranch { name, .. } => format!("{name} "),
                    ItemPayload::GitCommit { hash, .. } => format!("{hash} "),
                    ItemPayload::GitStash { reference, .. } => format!("{reference} "),
                    _ => String::new(),
                };
                if !val.is_empty() {
                    ctx.client.pane_send_text(pane_id, &val)?;
                }
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CustomAction(idx) => {
            if let Some(ca) = ctx.config.custom_actions.get(idx) {
                let dir = dir_path(item, &ctx.cwd).unwrap_or_else(|| ctx.cwd.clone());
                let cmd = render_custom_command(ctx, item, &ca.command, &dir);
                return launch_command_at(ctx, ca.target, &dir, &cmd);
            }
            Ok(ExecOutcome::CloseLauncher)
        }
    }
}

fn render_custom_command(ctx: &AppContext, item: &LauncherItem, template: &str, dir: &Path) -> String {
    let path_str = file_or_dir_path(item).map_or_else(
        || shell_escape(&dir.to_string_lossy()),
        |p| shell_escape(&p.to_string_lossy()),
    );
    let dir_str = shell_escape(&dir.to_string_lossy());
    let file_str = file_or_dir_path(item)
        .and_then(|p| p.file_name().map(|n| shell_escape(&n.to_string_lossy())))
        .unwrap_or_default();
    let git_root_str = shell_escape(&git_root_of(item, &ctx.cwd).to_string_lossy());
    let branch_str = match &item.payload {
        ItemPayload::GitBranch { name, .. } => shell_escape(name),
        ItemPayload::GitWorktree { branch, .. } => shell_escape(branch),
        _ => String::new(),
    };
    let (pane_id, tab_id, workspace_id, agent_status) = match &item.payload {
        ItemPayload::Pane {
            pane_id,
            workspace_id,
            ..
        } => {
            let tab = item
                .parent_keys
                .iter()
                .find(|k| k.starts_with("tab:"))
                .map_or("", |k| k.strip_prefix("tab:").unwrap_or(""));
            (
                pane_id.as_str(),
                tab,
                workspace_id.as_str(),
                item.meta.as_str(),
            )
        }
        ItemPayload::Tab {
            tab_id,
            workspace_id,
            ..
        } => ("", tab_id.as_str(), workspace_id.as_str(), ""),
        ItemPayload::Workspace { workspace_id, .. } => ("", "", workspace_id.as_str(), ""),
        _ => ("", "", "", ""),
    };
    let line_str = match &item.payload {
        ItemPayload::SearchMatch { line_num, .. } => line_num.to_string(),
        ItemPayload::File { .. } => ctx.query_line.map(|n| n.to_string()).unwrap_or_default(),
        _ => String::new(),
    };

    let pane_id_esc = shell_escape(pane_id);
    let tab_id_esc = shell_escape(tab_id);
    let workspace_id_esc = shell_escape(workspace_id);
    let agent_status_esc = shell_escape(agent_status);

    let expanded = expand_env_vars(template);
    let mut out = String::with_capacity(expanded.len());
    let mut rest = expanded.as_str();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('}') {
            let key = &after_open[..close];
            let replacement = match key {
                "path" => Some(path_str.as_str()),
                "dir" | "cwd" => Some(dir_str.as_str()),
                "file" => Some(file_str.as_str()),
                "git_root" => Some(git_root_str.as_str()),
                "branch" => Some(branch_str.as_str()),
                "pane_id" => Some(pane_id_esc.as_str()),
                "tab_id" => Some(tab_id_esc.as_str()),
                "workspace_id" => Some(workspace_id_esc.as_str()),
                "agent_status" => Some(agent_status_esc.as_str()),
                "line" => Some(line_str.as_str()),
                _ => None,
            };
            if let Some(val) = replacement {
                out.push_str(val);
            } else {
                out.push('{');
                out.push_str(key);
                out.push('}');
            }
            rest = &after_open[close + 1..];
        } else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

/// Launch `cmd` in `cwd` using the specified [`LaunchTarget`].
pub fn launch_command_at(
    ctx: &AppContext,
    target: LaunchTarget,
    cwd: &Path,
    cmd: &str,
) -> Result<ExecOutcome> {
    let escaped_dir = shell_escape(&cwd.to_string_lossy());
    match target {
        LaunchTarget::Popup => Ok(ExecOutcome::RunInCurrentTerminal(format!(
            "cd {escaped_dir} && {cmd}"
        ))),
        LaunchTarget::Pane => {
            let new_pane = create_pane_for_launch(ctx, cwd)?;
            let full = format!("cd {escaped_dir} && {cmd}");
            ctx.client.pane_run(&new_pane, &full)?;
            Ok(ExecOutcome::CloseLauncher)
        }
        LaunchTarget::Tab => {
            let new_pane = ctx
                .client
                .tab_create(ctx.caller_workspace_id.as_deref(), cwd)?;
            ctx.client.pane_run(&new_pane, cmd)?;
            Ok(ExecOutcome::CloseLauncher)
        }
    }
}

/// Create a pane respecting `cfg.effective_pane_strategy()` (`tilish` vs `split_right`/`split_down`).
pub fn create_pane_for_launch(ctx: &AppContext, cwd: &Path) -> Result<String> {
    match ctx.config.effective_pane_strategy() {
        PaneStrategy::Tilish | PaneStrategy::Auto => {
            let before: HashSet<String> = ctx
                .client
                .session_snapshot()
                .map(|s| s.all_panes().map(|p| p.pane_id.clone()).collect())
                .unwrap_or_default();

            let mut parts = ctx.config.layout.tilish_action.splitn(2, '.');
            let plugin_id = parts.next().unwrap_or("herdr-tilish");
            let action_id = parts.next().unwrap_or("new-pane");
            if ctx.client.plugin_action_invoke(plugin_id, action_id).is_ok()
                && let Ok(snap) = ctx.client.session_snapshot()
            {
                if let Some(new_id) = snap
                    .all_panes()
                    .map(|p| &p.pane_id)
                    .find(|id| !before.contains(*id))
                {
                    return Ok(new_id.clone());
                }
                if let Some(fid) = snap.focused_pane_id
                    && !before.contains(&fid)
                    && Some(&fid) != ctx.caller_pane_id.as_ref()
                {
                    return Ok(fid);
                }
            }
            // Fallback to normal split if tilish plugin is unavailable
            ctx.client
                .pane_split(ctx.caller_pane_id.as_deref(), "right", cwd)
        }
        PaneStrategy::SplitRight => {
            ctx.client
                .pane_split(ctx.caller_pane_id.as_deref(), "right", cwd)
        }
        PaneStrategy::SplitDown => {
            ctx.client
                .pane_split(ctx.caller_pane_id.as_deref(), "down", cwd)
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
        "cd {} && {} diff -- {}",
        shell_escape(&root.to_string_lossy()),
        ctx.config.tools.diff_tool,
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
        | ItemPayload::SearchMatch { path, .. } => Some(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(fallback)
                .to_path_buf(),
        ),
        _ => None,
    }
}

fn git_root_of(item: &LauncherItem, fallback: &Path) -> std::path::PathBuf {
    match &item.payload {
        ItemPayload::GitFile { git_root, .. }
        | ItemPayload::GitBranch { git_root, .. }
        | ItemPayload::GitCommit { git_root, .. }
        | ItemPayload::GitStash { git_root, .. }
        | ItemPayload::GitDiffExpr { git_root, .. } => git_root.clone(),
        ItemPayload::GitWorktree { path, .. } => path.clone(),
        _ => fallback.to_path_buf(),
    }
}

/// Parse `"kind [name]"` input for spawning an AI agent (defaults name to kind).
#[must_use]
pub fn parse_spawn_agent_input(input: &str) -> (&str, &str) {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return ("claude", "claude");
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let kind = parts.next().unwrap_or("claude");
    let name = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(kind);
    (kind, name)
}

/// Create a pane/tab at `cwd` and start an agent using `herdr agent start`.
pub fn spawn_agent_at(
    ctx: &AppContext,
    target: LaunchTarget,
    cwd: &Path,
    workspace_id: Option<&str>,
    input: &str,
) -> Result<()> {
    let (kind, name) = parse_spawn_agent_input(input);
    let new_pane = match target {
        LaunchTarget::Tab => ctx
            .client
            .tab_create(workspace_id.or(ctx.caller_workspace_id.as_deref()), cwd)?,
        LaunchTarget::Pane | LaunchTarget::Popup => {
            let pane = create_pane_for_launch(ctx, cwd)?;
            if ctx.config.uses_tilish() && cwd != ctx.cwd {
                let cd_cmd = format!("cd {}", shell_escape(&cwd.to_string_lossy()));
                let _ = ctx.client.pane_run(&pane, &cd_cmd);
            }
            pane
        }
    };
    ctx.client.agent_start(name, kind, &new_pane)
}

/// Build an editor launch command, jumping to `line` when provided.
#[must_use]
pub fn editor_open_command(editor: &str, path: &Path, line: Option<usize>) -> String {
    let escaped = shell_escape(&path.to_string_lossy());
    let Some(ln) = line else {
        return format!("{editor} {escaped}");
    };
    let exe = editor.split_whitespace().next().unwrap_or(editor);
    let bin = Path::new(exe)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(exe)
        .to_ascii_lowercase();
    if matches!(bin.as_str(), "vim" | "nvim" | "vi") {
        format!("{editor} +{ln} {escaped}")
    } else if matches!(bin.as_str(), "code" | "cursor" | "codium") {
        format!("{editor} -g {escaped}:{ln}")
    } else {
        // `fresh`, `hx`, `zed`, etc. natively support `file:line`
        format!("{editor} {escaped}:{ln}")
    }
}

fn target_label(target: LaunchTarget) -> &'static str {
    match target {
        LaunchTarget::Pane => "new pane",
        LaunchTarget::Tab => "new tab",
        LaunchTarget::Popup => "popup",
    }
}

fn run_checked(cmd: &mut Command, label: &str) -> Result<()> {
    let out = cmd.output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = stderr.trim();
        if msg.is_empty() {
            return Err(anyhow!("{label} failed with status {}", out.status));
        }
        return Err(anyhow!("{label} failed: {msg}"));
    }
    Ok(())
}

fn shell_escape(s: &str) -> String {
    if !s.is_empty()
        && !s.starts_with('~')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '~' | ':'))
    {
        return s.to_string();
    }
    let escaped = s.replace('\'', "'\\''");
    format!("'{escaped}'")
}

fn expand_env_vars(s: &str) -> String {
    let Some(home) = std::env::var_os("HOME") else {
        return s.to_string();
    };
    expand_home_var(s, &home.to_string_lossy())
}

fn expand_home_var(s: &str, home: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            if s[i..].starts_with("${HOME}") {
                out.push_str(home);
                i += 7;
                continue;
            }
            if s[i..].starts_with("$HOME") {
                let next = bytes.get(i + 5).copied();
                let is_ident = next.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_');
                if !is_ident {
                    out.push_str(home);
                    i += 5;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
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
            if child.wait().is_ok_and(|s| s.success()) {
                return;
            }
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
            config: LauncherConfig::default(),
            caller_pane_id: Some("w1:p1".into()),
            caller_workspace_id: Some("w1".into()),
            cwd: PathBuf::from("/repo"),
            git_root: Some(PathBuf::from("/repo")),
            home_dir: PathBuf::from("/home/user"),
            is_agent_pane,
            query_line: None,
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
            ExecOutcome::RunInCurrentTerminal("cd /repo && echo hi".to_string())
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
            execute_action(
                &ctx,
                &staged,
                ActionKind::OpenHunkFileDiffIn(LaunchTarget::Popup)
            )
            .unwrap(),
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
            execute_action(
                &ctx,
                &branch,
                ActionKind::CompareWithHunkIn(LaunchTarget::Popup)
            )
            .unwrap(),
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
            execute_action(
                &ctx,
                &expr_item,
                ActionKind::CompareWithHunkIn(LaunchTarget::Popup)
            )
            .unwrap(),
            ExecOutcome::RunInCurrentTerminal("cd /repo && hunk diff HEAD..main -- src/".into())
        );
    }

    #[test]
    fn tilish_dir_actions_collapse_splits_into_single_new_pane() {
        let mut cfg = LauncherConfig::default();
        cfg.layout.pane_strategy = PaneStrategy::Tilish;
        let dir = make_item(
            ItemKind::Dir,
            ItemPayload::Dir {
                path: PathBuf::from("/repo/src"),
                display_path: "src".into(),
            },
        );
        let actions = actions_for_item(&dir, &cfg);
        assert!(actions.iter().any(|a| a.kind == ActionKind::NewPaneInDir));
        assert!(!actions.iter().any(|a| a.kind == ActionKind::SplitPaneRightInDir));
    }

    #[test]
    fn custom_actions_filter_by_context_and_expand_placeholders() {
        let mut cfg = LauncherConfig::default();
        cfg.custom_actions.push(crate::config::CustomActionConfig {
            label: "Open in yazi".into(),
            command: "yazi {dir}".into(),
            contexts: vec!["dir".into()],
            target: LaunchTarget::Popup,
            shortcut: String::new(),
        });
        let dir = make_item(
            ItemKind::Dir,
            ItemPayload::Dir {
                path: PathBuf::from("/repo/my dir"),
                display_path: "my dir".into(),
            },
        );
        let file = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/a.rs"),
                display_path: "a.rs".into(),
            },
        );
        assert!(actions_for_item(&dir, &cfg)
            .iter()
            .any(|a| a.label == "Open in yazi"));
        assert!(!actions_for_item(&file, &cfg)
            .iter()
            .any(|a| a.label == "Open in yazi"));

        let mut ctx = test_ctx(false);
        ctx.config = cfg;
        let outcome = execute_action(&ctx, &dir, ActionKind::CustomAction(0)).unwrap();
        assert_eq!(
            outcome,
            ExecOutcome::RunInCurrentTerminal("cd '/repo/my dir' && yazi '/repo/my dir'".into())
        );
    }

    #[test]
    fn editor_open_command_formats_line_flags() {
        let p = PathBuf::from("/repo/main.rs");
        assert_eq!(editor_open_command("fresh", &p, None), "fresh /repo/main.rs");
        assert_eq!(
            editor_open_command("fresh", &p, Some(42)),
            "fresh /repo/main.rs:42"
        );
        assert_eq!(
            editor_open_command("nvim", &p, Some(42)),
            "nvim +42 /repo/main.rs"
        );
        assert_eq!(
            editor_open_command("code", &p, Some(42)),
            "code -g /repo/main.rs:42"
        );
    }

    #[test]
    fn custom_actions_expand_rich_agent_and_line_placeholders() {
        use crate::config::CustomActionConfig;
        let mut cfg = LauncherConfig {
            custom_actions: vec![CustomActionConfig {
                label: "Inspect agent".into(),
                command: "echo {pane_id} {tab_id} {workspace_id} {agent_status} {cwd}".into(),
                contexts: vec!["pane".into()],
                target: LaunchTarget::Popup,
                shortcut: String::new(),
            }],
            ..Default::default()
        };
        let mut pane = make_item(
            ItemKind::Agent,
            ItemPayload::Pane {
                pane_id: "w1:p2".into(),
                workspace_id: "w1".into(),
                cwd: PathBuf::from("/repo/sub"),
            },
        );
        pane.parent_keys = vec!["ws:w1".into(), "tab:w1:t1".into()];
        pane.meta = "blocked".into();
        let mut ctx = test_ctx(false);
        ctx.config = cfg.clone();
        let outcome = execute_action(&ctx, &pane, ActionKind::CustomAction(0)).unwrap();
        assert_eq!(
            outcome,
            ExecOutcome::RunInCurrentTerminal(
                "cd /repo/sub && echo w1:p2 w1:t1 w1 blocked /repo/sub".into()
            )
        );

        cfg.custom_actions = vec![CustomActionConfig {
            label: "Jump".into(),
            command: "ed {path}:{line}".into(),
            contexts: vec!["search_match".into()],
            target: LaunchTarget::Popup,
            shortcut: String::new(),
        }];
        ctx.config = cfg;
        let sm = make_item(
            ItemKind::SearchMatch,
            ItemPayload::SearchMatch {
                path: PathBuf::from("/repo/src/lib.rs"),
                rel_path: "src/lib.rs".into(),
                line_num: 99,
            },
        );
        let outcome = execute_action(&ctx, &sm, ActionKind::CustomAction(0)).unwrap();
        assert_eq!(
            outcome,
            ExecOutcome::RunInCurrentTerminal("cd /repo/src && ed /repo/src/lib.rs:99".into())
        );
    }

    #[test]
    fn topology_host_and_worktree_actions_are_registered() {
        let cfg = LauncherConfig::default();
        let pane = make_item(
            ItemKind::Pane,
            ItemPayload::Pane {
                pane_id: "w1:p1".into(),
                workspace_id: "w1".into(),
                cwd: PathBuf::from("/repo"),
            },
        );
        let pane_actions = actions_for_item(&pane, &cfg);
        assert!(pane_actions.iter().any(|a| a.kind == ActionKind::ZoomPane));
        assert!(pane_actions
            .iter()
            .any(|a| a.kind == ActionKind::MovePaneToNewTab));
        assert!(pane_actions
            .iter()
            .any(|a| a.kind == ActionKind::MovePaneToNewWorkspace));
        assert!(pane_actions
            .iter()
            .any(|a| a.kind == ActionKind::SwapPane("left")));

        let host = make_item(
            ItemKind::Host,
            ItemPayload::Host {
                id: "box".into(),
                label: "dev@box".into(),
                target: "dev@box".into(),
            },
        );
        let host_actions = actions_for_item(&host, &cfg);
        assert!(host_actions
            .iter()
            .any(|a| a.kind == ActionKind::ReconnectHost));
        assert!(host_actions
            .iter()
            .any(|a| a.kind == ActionKind::ListRemoteAgents));

        let wt = make_item(
            ItemKind::GitWorktree,
            ItemPayload::GitWorktree {
                path: PathBuf::from("/repo-wt"),
                branch: "feat/x".into(),
            },
        );
        let wt_actions = actions_for_item(&wt, &cfg);
        assert!(wt_actions
            .iter()
            .any(|a| a.kind == ActionKind::OpenHerdrWorktree));
        assert!(wt_actions
            .iter()
            .any(|a| a.kind == ActionKind::RemoveHerdrWorktree));
    }

    #[test]
    fn stash_port_and_session_actions_are_registered() {
        let cfg = LauncherConfig::default();
        let stash = make_item(
            ItemKind::GitStash,
            ItemPayload::GitStash {
                reference: "stash@{0}".into(),
                summary: "wip".into(),
                git_root: PathBuf::from("/repo"),
            },
        );
        let stash_actions = actions_for_item(&stash, &cfg);
        assert!(stash_actions
            .iter()
            .any(|a| a.kind == ActionKind::ApplyStash));
        assert!(stash_actions.iter().any(|a| a.kind == ActionKind::PopStash));
        assert!(stash_actions
            .iter()
            .any(|a| a.kind == ActionKind::DropStash));

        let port = make_item(
            ItemKind::Port,
            ItemPayload::Port {
                port: 3000,
                pid: "123".into(),
                process: "node".into(),
                address: "*:3000".into(),
            },
        );
        let port_actions = actions_for_item(&port, &cfg);
        assert!(port_actions
            .iter()
            .any(|a| a.kind == ActionKind::OpenPortUrl));
        assert!(port_actions
            .iter()
            .any(|a| a.kind == ActionKind::KillPortProcess { force: false }));

        let proc_item = make_item(
            ItemKind::Process,
            ItemPayload::Process {
                pid: "456".into(),
                ppid: "1".into(),
                cpu: "12.3".into(),
                mem: "1.4".into(),
                user: "alice".into(),
                name: "node".into(),
                command: "node server.js".into(),
            },
        );
        let proc_actions = actions_for_item(&proc_item, &cfg);
        assert!(proc_actions.iter().any(|a| a.kind == ActionKind::CopyPid));
        assert!(proc_actions
            .iter()
            .any(|a| a.kind == ActionKind::KillProcess { force: false }));
        assert!(proc_actions
            .iter()
            .any(|a| a.kind == ActionKind::KillProcess { force: true }));

        let session = make_item(
            ItemKind::Session,
            ItemPayload::Session {
                name: "work".into(),
                running: true,
                is_default: false,
            },
        );
        let session_actions = actions_for_item(&session, &cfg);
        assert!(session_actions
            .iter()
            .any(|a| a.kind == ActionKind::AttachSession));
        assert!(session_actions
            .iter()
            .any(|a| a.kind == ActionKind::StopSession));
    }

    #[test]
    fn spawn_agent_and_prompt_actions_and_parser() {
        assert_eq!(parse_spawn_agent_input(""), ("claude", "claude"));
        assert_eq!(parse_spawn_agent_input("codex"), ("codex", "codex"));
        assert_eq!(
            parse_spawn_agent_input("claude fix-auth"),
            ("claude", "fix-auth")
        );

        let cfg = LauncherConfig::default();
        let dir = make_item(
            ItemKind::Dir,
            ItemPayload::Dir {
                path: PathBuf::from("/repo"),
                display_path: "/repo".into(),
            },
        );
        let dir_actions = actions_for_item(&dir, &cfg);
        assert!(dir_actions
            .iter()
            .any(|a| a.kind == ActionKind::SpawnAgent(LaunchTarget::Pane)));

        let pane = make_item(
            ItemKind::Agent,
            ItemPayload::Pane {
                pane_id: "w1:p2".into(),
                workspace_id: "w1".into(),
                cwd: PathBuf::from("/repo"),
            },
        );
        let pane_actions = actions_for_item(&pane, &cfg);
        assert!(pane_actions
            .iter()
            .any(|a| a.kind == ActionKind::PromptAgent));
    }

    #[test]
    fn shell_escape_and_expand_home_handle_edge_cases() {
        assert_eq!(shell_escape(""), "''");
        assert_eq!(shell_escape("~backup"), "'~backup'");
        assert_eq!(shell_escape("foo/bar~1"), "foo/bar~1");
        assert_eq!(
            expand_home_var("echo $HOME $HOMEBREW_PREFIX ${HOME}/bin", "/Users/alex"),
            "echo /Users/alex $HOMEBREW_PREFIX /Users/alex/bin"
        );
    }

    #[test]
    fn editor_open_command_handles_editor_with_flags() {
        assert_eq!(
            editor_open_command("nvim -u NONE", Path::new("src/main.rs"), Some(42)),
            "nvim -u NONE +42 src/main.rs"
        );
    }

    #[test]
    fn render_custom_command_does_not_double_substitute_placeholders() {
        let mut ctx = test_ctx(false);
        ctx.cwd = PathBuf::from("/repo");
        let item = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/{dir}/a.rs"),
                display_path: "{dir}/a.rs".into(),
            },
        );
        let cmd = render_custom_command(&ctx, &item, "echo {path} {dir}", Path::new("/repo/{dir}"));
        assert_eq!(cmd, "echo '/repo/{dir}/a.rs' '/repo/{dir}'");
    }

    #[test]
    fn git_diff_expr_escapes_shell_metacharacters() {
        let ctx = test_ctx(false);
        let item = make_item(
            ItemKind::GitDiffExpr,
            ItemPayload::GitDiffExpr {
                expr: "HEAD^..HEAD; rm -rf /".into(),
                git_root: PathBuf::from("/repo"),
            },
        );
        let out = execute_action(&ctx, &item, ActionKind::CompareWithHunkIn(LaunchTarget::Popup))
            .unwrap();
        assert_eq!(
            out,
            ExecOutcome::RunInCurrentTerminal(
                "cd /repo && hunk diff 'HEAD^..HEAD;' rm -rf /".into()
            )
        );
    }
}

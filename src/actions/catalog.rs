//! Context-sensitive action catalog (`actions_for_item`).

use crate::config::{LaunchTarget, LauncherConfig, ResolvedTools};
use crate::model::{ActionEntry, ActionKind, ItemPayload, LauncherItem};

#[must_use]
pub fn actions_for_item(
    item: &LauncherItem,
    cfg: &LauncherConfig,
    tools: &ResolvedTools,
) -> Vec<ActionEntry> {
    let editor = tools.editor.as_str();
    let diff = tools.diff_label();
    let git_ui = tools.git_ui.as_deref();
    let browser = tools.file_browser.as_deref();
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
        ItemPayload::Project { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenProject,
                label: "Open project workspace (focus or create + run recipe)".into(),
                shortcut: "Enter",
                icon: "🚀",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::PivotCwd,
                label: "Browse project in launcher".into(),
                shortcut: "Ctrl+Enter",
                icon: "📂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CreateTabInDir,
                label: "Open project in new tab".into(),
                shortcut: "Ctrl+T",
                icon: "🗂",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SpawnAgent(LaunchTarget::Pane),
                label: "Spawn AI agent in project".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyPath,
                label: "Copy project path".into(),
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
                    kind: ActionKind::PivotCwd,
                    label: "Browse directory in launcher".into(),
                    shortcut: "Ctrl+Enter",
                    icon: "📂",
                    is_default: false,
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
            if let Some(browser) = browser {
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
                ]);
            }
            list.extend([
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
                kind: ActionKind::DenyAgent,
                label: "Deny / send 'n' + Enter".into(),
                shortcut: "Alt+D",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SendPaneOutputToAgent,
                label: "Send pane output snippet to AI agent".into(),
                shortcut: "",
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
        ItemPayload::Snippet { auto_submit, .. } => vec![
            ActionEntry {
                kind: ActionKind::PasteSnippet {
                    submit: *auto_submit,
                },
                label: if *auto_submit {
                    "Send snippet to pane (submit)".into()
                } else {
                    "Paste snippet into pane".into()
                },
                shortcut: "Enter",
                icon: "✂",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::PasteSnippet {
                    submit: !*auto_submit,
                },
                label: if *auto_submit {
                    "Paste snippet without submitting".into()
                } else {
                    "Send snippet + press Enter".into()
                },
                shortcut: "Ctrl+E",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CopyCommand,
                label: "Copy snippet".into(),
                shortcut: "Ctrl+Y",
                icon: "",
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
        ItemPayload::GitFile { .. } => {
            let mut list = vec![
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
            ];
            if let Some(git_ui) = git_ui {
                list.extend([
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
                ]);
            }
            list.push(ActionEntry {
                kind: ActionKind::CopyPath,
                label: "Copy full path".into(),
                shortcut: "Ctrl+Y",
                icon: "📎",
                is_default: false,
            });
            list
        }
        ItemPayload::GitBranch { .. } => {
            let mut list = vec![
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
            ];
            if let Some(git_ui) = git_ui {
                list.push(ActionEntry {
                    kind: ActionKind::OpenLazygitIn(cfg.launch.git_ui_target),
                    label: format!("Open {git_ui}"),
                    shortcut: "Ctrl+G",
                    icon: "🌿",
                    is_default: false,
                });
            }
            list
        }
        ItemPayload::GitCommit { .. } => {
            let mut list = vec![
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
            ];
            if let Some(git_ui) = git_ui {
                list.push(ActionEntry {
                    kind: ActionKind::OpenLazygitIn(cfg.launch.git_ui_target),
                    label: format!("Open {git_ui}"),
                    shortcut: "Ctrl+G",
                    icon: "🌿",
                    is_default: false,
                });
            }
            list
        }
        ItemPayload::GitDiffExpr { .. } => {
            let mut list = vec![
                ActionEntry {
                    kind: ActionKind::CompareWithHunkIn(cfg.launch.diff_target),
                    label: format!("Run {diff} (default)"),
                    shortcut: "Enter",
                    icon: "±",
                    is_default: true,
                },
                ActionEntry {
                    kind: ActionKind::CompareWithHunkIn(LaunchTarget::Popup),
                    label: format!("Run {diff} (popup)"),
                    shortcut: "",
                    icon: "◫",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::CompareWithHunkIn(LaunchTarget::Pane),
                    label: format!("Run {diff} (new pane)"),
                    shortcut: "Ctrl+E",
                    icon: "◫",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::CompareWithHunkIn(LaunchTarget::Tab),
                    label: format!("Run {diff} (new tab)"),
                    shortcut: "Ctrl+T",
                    icon: "🗂",
                    is_default: false,
                },
            ];
            if let Some(git_ui) = git_ui {
                list.push(ActionEntry {
                    kind: ActionKind::OpenLazygitIn(cfg.launch.git_ui_target),
                    label: format!("Open {git_ui}"),
                    shortcut: "Ctrl+G",
                    icon: "🌿",
                    is_default: false,
                });
            }
            list
        }
        ItemPayload::GitWorktree { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenHerdrWorktree,
                label: "Open worktree in Herdr".into(),
                shortcut: "Enter",
                icon: "",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::PivotCwd,
                label: "Browse worktree in launcher".into(),
                shortcut: "Ctrl+Enter",
                icon: "",
                is_default: false,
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
        ItemPayload::Container { state, .. } => {
            let running = state.eq_ignore_ascii_case("running");
            vec![
                ActionEntry {
                    kind: ActionKind::DockerExecIn(LaunchTarget::Pane),
                    label: "Shell into container (new pane)".into(),
                    shortcut: "Enter",
                    icon: "",
                    is_default: true,
                },
                ActionEntry {
                    kind: ActionKind::DockerLogsIn(LaunchTarget::Pane),
                    label: "Tail container logs (new pane)".into(),
                    shortcut: "Ctrl+L",
                    icon: "",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::DockerExecIn(LaunchTarget::Tab),
                    label: "Shell into container (new tab)".into(),
                    shortcut: "Ctrl+T",
                    icon: "",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::DockerToggle { restart: true },
                    label: "Restart container".into(),
                    shortcut: "Ctrl+R",
                    icon: "",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::DockerToggle { restart: false },
                    label: if running {
                        "Stop container".into()
                    } else {
                        "Start container".into()
                    },
                    shortcut: "Ctrl+X",
                    icon: "",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::CopyId,
                    label: "Copy container ID".into(),
                    shortcut: "Ctrl+Y",
                    icon: "",
                    is_default: false,
                },
            ]
        }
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
        ItemPayload::GitHubPr { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenGitHubWeb,
                label: "Open PR in browser".into(),
                shortcut: "Enter",
                icon: "",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::CheckoutPrWorktree,
                label: "Checkout PR in Herdr worktree".into(),
                shortcut: "Ctrl+W",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::SpawnAgentForGitHubItem,
                label: "Checkout PR in worktree + spawn AI agent".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::CompareWithHunkIn(cfg.launch.diff_target),
                label: format!("Compare PR branch in {diff}"),
                shortcut: "",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::PasteGitValue,
                label: "Paste PR summary into pane".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
        ],
        ItemPayload::GitHubIssue { .. } => vec![
            ActionEntry {
                kind: ActionKind::OpenGitHubWeb,
                label: "Open issue in browser".into(),
                shortcut: "Enter",
                icon: "",
                is_default: true,
            },
            ActionEntry {
                kind: ActionKind::SpawnAgentForGitHubItem,
                label: "Create worktree + spawn AI agent for issue".into(),
                shortcut: "Ctrl+W",
                icon: "",
                is_default: false,
            },
            ActionEntry {
                kind: ActionKind::PasteGitValue,
                label: "Paste issue summary into pane".into(),
                shortcut: "",
                icon: "",
                is_default: false,
            },
        ],
        ItemPayload::CustomSourceItem { source_idx, .. } => {
            let target = cfg
                .custom_sources
                .get(*source_idx)
                .map_or(LaunchTarget::Popup, |s| s.target);
            vec![
                ActionEntry {
                    kind: ActionKind::RunCustomSourceAction(target),
                    label: format!("Run source action ({})", target_label(target)),
                    shortcut: "Enter",
                    icon: "⚡",
                    is_default: true,
                },
                ActionEntry {
                    kind: ActionKind::RunCustomSourceAction(LaunchTarget::Pane),
                    label: "Run source action (new pane)".into(),
                    shortcut: "Ctrl+E",
                    icon: "",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::RunCustomSourceAction(LaunchTarget::Tab),
                    label: "Run source action (new tab)".into(),
                    shortcut: "Ctrl+T",
                    icon: "",
                    is_default: false,
                },
                ActionEntry {
                    kind: ActionKind::CopyCommand,
                    label: "Copy raw line".into(),
                    shortcut: "Ctrl+Y",
                    icon: "",
                    is_default: false,
                },
            ]
        }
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
        ItemPayload::Dir { .. }
        | ItemPayload::Project { .. }
        | ItemPayload::GitWorktree { .. } => "dir",
        ItemPayload::GitFile { .. }
        | ItemPayload::GitBranch { .. }
        | ItemPayload::GitCommit { .. }
        | ItemPayload::GitStash { .. }
        | ItemPayload::GitDiffExpr { .. }
        | ItemPayload::GitHubPr { .. }
        | ItemPayload::GitHubIssue { .. } => "git",
        ItemPayload::Pane { .. }
        | ItemPayload::Tab { .. }
        | ItemPayload::Workspace { .. }
        | ItemPayload::Session { .. } => "pane",
        ItemPayload::Command { .. }
        | ItemPayload::HistoryCmd { .. }
        | ItemPayload::Snippet { .. }
        | ItemPayload::Host { .. }
        | ItemPayload::Port { .. }
        | ItemPayload::Process { .. }
        | ItemPayload::Container { .. }
        | ItemPayload::CustomSourceItem { .. } => "command",
    }
}


fn target_label(target: LaunchTarget) -> &'static str {
    match target {
        LaunchTarget::Pane => "new pane",
        LaunchTarget::Tab => "new tab",
        LaunchTarget::Popup => "popup",
    }
}


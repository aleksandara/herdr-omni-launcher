//! Context-sensitive action catalog (`actions_for_item`).

use crate::config::{ActionMenuStyle, LaunchTarget, LauncherConfig, ResolvedTools, TargetList};
use crate::model::{ActionEntry, ActionKind, ItemPayload, LauncherItem};

#[must_use]
pub fn actions_for_item(
    item: &LauncherItem,
    cfg: &LauncherConfig,
    tools: &ResolvedTools,
) -> Vec<ActionEntry> {
    let editor = tools.editor.as_str();
    let ext_diff = tools.diff_tool.as_deref();
    let git_ui = tools.git_ui.as_deref();
    let browser = tools.file_browser.as_deref();
    let tilish = cfg.uses_tilish();

    let mut actions = match &item.payload {
        ItemPayload::File { .. } | ItemPayload::SearchMatch { .. } => {
            let mut list = vec![ActionEntry::leaf(
                ActionKind::PasteToPane,
                "Paste path",
                "Enter",
                "📋",
                true,
            )];
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.editor,
                format!("Open in {editor}"),
                "Ctrl+E",
                "📝",
                false,
                ActionKind::OpenEditorIn,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyPath,
                "Copy path",
                "Ctrl+Y",
                "📎",
                false,
            ));
            list
        }
        ItemPayload::Project { .. } => {
            let mut list = vec![
                ActionEntry::leaf(
                    ActionKind::OpenProject,
                    "Open project",
                    "Enter",
                    "🚀",
                    true,
                ),
                ActionEntry::leaf(
                    ActionKind::PivotCwd,
                    "Browse here",
                    "Ctrl+Enter",
                    "📂",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateTabInDir,
                    "New tab",
                    "Ctrl+T",
                    "🗂",
                    false,
                ),
            ];
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.agent,
                "Spawn agent".into(),
                "",
                "",
                false,
                ActionKind::SpawnAgent,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyPath,
                "Copy path",
                "Ctrl+Y",
                "📎",
                false,
            ));
            list
        }
        ItemPayload::Dir { .. } => {
            let mut list = vec![
                ActionEntry::leaf(
                    ActionKind::PasteToPane,
                    "Paste path",
                    "Enter",
                    "📋",
                    true,
                ),
                ActionEntry::leaf(
                    ActionKind::PivotCwd,
                    "Browse here",
                    "Ctrl+Enter",
                    "📂",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateTabInDir,
                    "New tab",
                    "Ctrl+T",
                    "🗂",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateWorkspaceInDir,
                    "New workspace",
                    "Ctrl+W",
                    "▣",
                    false,
                ),
            ];
            if tilish {
                list.push(ActionEntry::leaf(
                    ActionKind::NewPaneInDir,
                    "New pane",
                    "Ctrl+V",
                    "◫",
                    false,
                ));
            } else {
                list.push(ActionEntry::leaf(
                    ActionKind::SplitPaneRightInDir,
                    "Split right",
                    "Ctrl+V",
                    "◫",
                    false,
                ));
                list.push(ActionEntry::leaf(
                    ActionKind::SplitPaneDownInDir,
                    "Split down",
                    "",
                    "⬓",
                    false,
                ));
            }
            if let Some(browser) = browser {
                push_target_actions(
                    &mut list,
                    cfg,
                    &cfg.launch.browser,
                    format!("Open {browser}"),
                    "Ctrl+E",
                    "📁",
                    false,
                    ActionKind::OpenBrowserIn,
                );
            }
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.agent,
                "Spawn agent".into(),
                "",
                "",
                false,
                ActionKind::SpawnAgent,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyPath,
                "Copy path",
                "Ctrl+Y",
                "📎",
                false,
            ));
            list
        }
        ItemPayload::Workspace { .. } => {
            let mut list = vec![
                ActionEntry::leaf(ActionKind::FocusTarget, "Focus", "Enter", "🎯", true),
                ActionEntry::leaf(
                    ActionKind::ToggleCollapse,
                    "Toggle fold",
                    "Space",
                    "▾",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateTabInDir,
                    "New tab",
                    "Ctrl+T",
                    "🗂",
                    false,
                ),
            ];
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.agent,
                "Spawn agent".into(),
                "",
                "",
                false,
                ActionKind::SpawnAgent,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyCwd,
                "Copy path",
                "Ctrl+Y",
                "📎",
                false,
            ));
            list
        }
        ItemPayload::Tab { .. } => vec![
            ActionEntry::leaf(ActionKind::FocusTarget, "Focus", "Enter", "🎯", true),
            ActionEntry::leaf(
                ActionKind::ToggleCollapse,
                "Toggle fold",
                "Space",
                "▾",
                false,
            ),
            ActionEntry::leaf(ActionKind::CloseTarget, "Close tab", "Ctrl+X", "✕", false),
            ActionEntry::leaf(ActionKind::CopyId, "Copy ID", "Ctrl+Y", "📎", false),
        ],
        ItemPayload::Pane { .. } => vec![
            ActionEntry::leaf(ActionKind::FocusTarget, "Focus", "Enter", "🎯", true),
            ActionEntry::leaf(ActionKind::ApproveAgent, "Approve", "", "✓", false),
            ActionEntry::leaf(ActionKind::SendYesToAgent, "Send \"y\"", "", "💬", false),
            ActionEntry::leaf(ActionKind::InterruptAgent, "Interrupt", "", "⏹", false),
            ActionEntry::leaf(ActionKind::PromptAgent, "Send prompt", "Ctrl+M", "", false),
            ActionEntry::leaf(ActionKind::DenyAgent, "Deny", "Alt+D", "", false),
            ActionEntry::leaf(
                ActionKind::SendPaneOutputToAgent,
                "Send output to agent",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::CreateTabInDir,
                "New tab here",
                "Ctrl+T",
                "🗂",
                false,
            ),
            ActionEntry::leaf(ActionKind::ZoomPane, "Toggle zoom", "", "", false),
            ActionEntry::leaf(
                ActionKind::MovePaneToNewTab,
                "Move to new tab",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::MovePaneToNewWorkspace,
                "Move to new workspace",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::SwapPane("left"), "Swap left", "", "", false),
            ActionEntry::leaf(ActionKind::SwapPane("right"), "Swap right", "", "", false),
            ActionEntry::leaf(ActionKind::CloseTarget, "Close pane", "Ctrl+X", "✕", false),
            ActionEntry::leaf(ActionKind::CopyCwd, "Copy path", "Ctrl+Y", "📎", false),
            ActionEntry::leaf(ActionKind::CopyId, "Copy ID", "", "📎", false),
        ],
        ItemPayload::Host { .. } => vec![
            ActionEntry::leaf(ActionKind::OpenHostInNewTab, "Attach", "Enter", "🌐", true),
            ActionEntry::leaf(ActionKind::ReconnectHost, "Reconnect", "", "", false),
            ActionEntry::leaf(ActionKind::ListRemoteAgents, "List agents", "", "", false),
            ActionEntry::leaf(ActionKind::CopyId, "Copy host", "Ctrl+Y", "📎", false),
        ],
        ItemPayload::Command {
            command_type,
            shell_command,
            plugin_action,
            herdr_subcommand,
            ..
        } => {
            let mut list = Vec::new();
            if command_type == "popup" {
                push_target_actions(
                    &mut list,
                    cfg,
                    &cfg.launch.popup_commands,
                    "Run".into(),
                    "Enter",
                    "▶",
                    true,
                    ActionKind::RunPopupCommandIn,
                );
            } else {
                list.push(ActionEntry::leaf(
                    ActionKind::RunCommand,
                    "Run",
                    "Enter",
                    "▶",
                    true,
                ));
                if shell_command.is_some() || herdr_subcommand.is_some() {
                    list.push(ActionEntry::leaf(
                        ActionKind::RunCommandInNewPane,
                        "Run in new pane",
                        "Ctrl+E",
                        "◫",
                        false,
                    ));
                }
            }
            if shell_command.is_some() || herdr_subcommand.is_some() || plugin_action.is_some() {
                list.push(ActionEntry::leaf(
                    ActionKind::CopyCommand,
                    "Copy command",
                    "Ctrl+Y",
                    "📎",
                    false,
                ));
            }
            list
        }
        ItemPayload::Snippet { auto_submit, .. } => vec![
            ActionEntry::leaf(
                ActionKind::PasteSnippet {
                    submit: *auto_submit,
                },
                if *auto_submit {
                    "Send snippet"
                } else {
                    "Paste snippet"
                },
                "Enter",
                "✂",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::PasteSnippet {
                    submit: !*auto_submit,
                },
                if *auto_submit {
                    "Paste only"
                } else {
                    "Send + Enter"
                },
                "Ctrl+E",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::CopyCommand, "Copy snippet", "Ctrl+Y", "", false),
        ],
        ItemPayload::HistoryCmd { .. } => vec![
            ActionEntry::leaf(ActionKind::PasteToPane, "Paste command", "Enter", "📋", true),
            ActionEntry::leaf(ActionKind::RunCommandInPane, "Run in pane", "", "▶", false),
            ActionEntry::leaf(
                ActionKind::RunCommandInNewPane,
                "Run in new pane",
                "Ctrl+E",
                "◫",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::CopyCommand,
                "Copy command",
                "Ctrl+Y",
                "📎",
                false,
            ),
        ],
        ItemPayload::GitFile { .. } => {
            let mut list = Vec::new();
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.diff,
                diff_action_label("Diff", ext_diff),
                "Enter",
                "±",
                true,
                ActionKind::OpenHunkFileDiffIn,
            );
            list.push(ActionEntry::leaf(
                ActionKind::OpenHunkStagedDiffIn(cfg.launch.diff.default_target()),
                diff_action_label("Staged diff", ext_diff),
                "",
                "🟢",
                false,
            ));
            list.push(ActionEntry::leaf(
                ActionKind::OpenHunkWorkingDiffIn(cfg.launch.diff.default_target()),
                diff_action_label("Unstaged diff", ext_diff),
                "",
                "📝",
                false,
            ));
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.editor,
                format!("Open in {editor}"),
                "Ctrl+E",
                "📄",
                false,
                ActionKind::OpenEditorIn,
            );
            list.push(ActionEntry::leaf(
                ActionKind::PasteToPane,
                "Paste path",
                "Ctrl+P",
                "📋",
                false,
            ));
            if let Some(git_ui) = git_ui {
                push_target_actions(
                    &mut list,
                    cfg,
                    &cfg.launch.git_ui,
                    format!("Open {git_ui}"),
                    "Ctrl+G",
                    "🌿",
                    false,
                    ActionKind::OpenLazygitIn,
                );
            }
            list.push(ActionEntry::leaf(
                ActionKind::CopyPath,
                "Copy path",
                "Ctrl+Y",
                "📎",
                false,
            ));
            list
        }
        ItemPayload::GitBranch { .. } => {
            let mut list = Vec::new();
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.diff,
                diff_action_label("Diff vs branch", ext_diff),
                "Enter",
                "±",
                true,
                ActionKind::CompareWithHunkIn,
            );
            list.extend([
                ActionEntry::leaf(ActionKind::CheckoutBranch, "Checkout", "", "🌿", false),
                ActionEntry::leaf(
                    ActionKind::CreateHerdrWorktree,
                    "New worktree",
                    "",
                    "",
                    false,
                ),
                ActionEntry::leaf(ActionKind::PasteGitValue, "Paste branch", "", "📋", false),
            ]);
            if let Some(git_ui) = git_ui {
                push_target_actions(
                    &mut list,
                    cfg,
                    &cfg.launch.git_ui,
                    format!("Open {git_ui}"),
                    "Ctrl+G",
                    "🌿",
                    false,
                    ActionKind::OpenLazygitIn,
                );
            }
            list
        }
        ItemPayload::GitCommit { .. } => {
            let mut list = Vec::new();
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.diff,
                diff_action_label("Show commit", ext_diff),
                "Enter",
                "±",
                true,
                ActionKind::OpenHunkCommitShowIn,
            );
            list.extend([
                ActionEntry::leaf(
                    ActionKind::CompareWithHunkIn(cfg.launch.diff.default_target()),
                    diff_action_label("Diff vs commit", ext_diff),
                    "",
                    "±",
                    false,
                ),
                ActionEntry::leaf(ActionKind::PasteGitValue, "Paste hash", "", "📋", false),
            ]);
            if let Some(git_ui) = git_ui {
                push_target_actions(
                    &mut list,
                    cfg,
                    &cfg.launch.git_ui,
                    format!("Open {git_ui}"),
                    "Ctrl+G",
                    "🌿",
                    false,
                    ActionKind::OpenLazygitIn,
                );
            }
            list
        }
        ItemPayload::GitDiffExpr { .. } => {
            let mut list = Vec::new();
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.diff,
                diff_action_label("Run diff", ext_diff),
                "Enter",
                "±",
                true,
                ActionKind::CompareWithHunkIn,
            );
            if let Some(git_ui) = git_ui {
                push_target_actions(
                    &mut list,
                    cfg,
                    &cfg.launch.git_ui,
                    format!("Open {git_ui}"),
                    "Ctrl+G",
                    "🌿",
                    false,
                    ActionKind::OpenLazygitIn,
                );
            }
            list
        }
        ItemPayload::GitWorktree { .. } => {
            let mut list = vec![
                ActionEntry::leaf(
                    ActionKind::OpenHerdrWorktree,
                    "Open worktree",
                    "Enter",
                    "",
                    true,
                ),
                ActionEntry::leaf(
                    ActionKind::PivotCwd,
                    "Browse here",
                    "Ctrl+Enter",
                    "",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateTabInDir,
                    "New tab",
                    "Ctrl+T",
                    "🗂",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateWorkspaceInDir,
                    "New workspace",
                    "Ctrl+W",
                    "▣",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::RemoveHerdrWorktree,
                    "Remove worktree",
                    "Ctrl+X",
                    "",
                    false,
                ),
            ];
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.agent,
                "Spawn agent".into(),
                "",
                "",
                false,
                ActionKind::SpawnAgent,
            );
            list.extend([
                ActionEntry::leaf(ActionKind::PasteToPane, "Paste path", "", "📋", false),
                ActionEntry::leaf(ActionKind::CopyPath, "Copy path", "Ctrl+Y", "📎", false),
            ]);
            list
        }
        ItemPayload::GitStash { .. } => vec![
            ActionEntry::leaf(ActionKind::ApplyStash, "Apply stash", "Enter", "", true),
            ActionEntry::leaf(ActionKind::PopStash, "Pop stash", "", "", false),
            ActionEntry::leaf(ActionKind::DropStash, "Drop stash", "Ctrl+X", "", false),
            ActionEntry::leaf(ActionKind::PasteGitValue, "Paste ref", "", "", false),
        ],
        ItemPayload::Port { .. } => vec![
            ActionEntry::leaf(
                ActionKind::OpenPortUrl,
                "Open in browser",
                "Enter",
                "",
                true,
            ),
            ActionEntry::leaf(ActionKind::CopyPortOrUrl, "Copy URL", "Ctrl+Y", "", false),
            ActionEntry::leaf(
                ActionKind::KillPortProcess { force: false },
                "Stop (SIGTERM)",
                "Ctrl+X",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::KillPortProcess { force: true },
                "Kill (SIGKILL)",
                "",
                "",
                false,
            ),
        ],
        ItemPayload::Process { .. } => vec![
            ActionEntry::leaf(ActionKind::CopyPid, "Copy PID", "Enter", "", true),
            ActionEntry::leaf(
                ActionKind::KillProcess { force: false },
                "Stop (SIGTERM)",
                "Ctrl+X",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::KillProcess { force: true },
                "Kill (SIGKILL)",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::CopyCommand, "Copy command", "Ctrl+Y", "", false),
        ],
        ItemPayload::Container { state, .. } => {
            let running = state.eq_ignore_ascii_case("running");
            let mut list = Vec::new();
            let shell_targets = TargetList::new(vec![LaunchTarget::Pane, LaunchTarget::Tab]);
            push_target_actions(
                &mut list,
                cfg,
                &shell_targets,
                "Exec shell".into(),
                "Enter",
                "",
                true,
                ActionKind::DockerExecIn,
            );
            list.extend([
                ActionEntry::leaf(
                    ActionKind::DockerLogsIn(LaunchTarget::Pane),
                    "Tail logs",
                    "Ctrl+L",
                    "",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::DockerToggle { restart: true },
                    "Restart",
                    "Ctrl+R",
                    "",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::DockerToggle { restart: false },
                    if running { "Stop" } else { "Start" },
                    "Ctrl+X",
                    "",
                    false,
                ),
                ActionEntry::leaf(ActionKind::CopyId, "Copy ID", "Ctrl+Y", "", false),
            ]);
            list
        }
        ItemPayload::Session { .. } => vec![
            ActionEntry::leaf(ActionKind::AttachSession, "Attach", "Enter", "", true),
            ActionEntry::leaf(ActionKind::StopSession, "Stop", "", "", false),
            ActionEntry::leaf(ActionKind::DeleteSession, "Delete", "Ctrl+X", "", false),
        ],
        ItemPayload::GitHubPr { .. } => vec![
            ActionEntry::leaf(
                ActionKind::OpenGitHubWeb,
                "Open in browser",
                "Enter",
                "",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::CheckoutPrWorktree,
                "Checkout worktree",
                "Ctrl+W",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::SpawnAgentForGitHubItem,
                "Checkout + spawn agent",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::CompareWithHunkIn(cfg.launch.diff.default_target()),
                diff_action_label("Diff branch", ext_diff),
                "",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::PasteGitValue, "Paste summary", "", "", false),
        ],
        ItemPayload::GitHubIssue { .. } => vec![
            ActionEntry::leaf(
                ActionKind::OpenGitHubWeb,
                "Open in browser",
                "Enter",
                "",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::SpawnAgentForGitHubItem,
                "Worktree + spawn agent",
                "Ctrl+W",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::PasteGitValue, "Paste summary", "", "", false),
        ],
        ItemPayload::CustomSourceItem { source_idx, .. } => {
            let target = cfg
                .custom_sources
                .get(*source_idx)
                .map_or(LaunchTarget::Popup, |s| s.target);
            let mut list = Vec::new();
            let targets = TargetList::new(vec![target, LaunchTarget::Pane, LaunchTarget::Tab]);
            push_target_actions(
                &mut list,
                cfg,
                &targets,
                "Run action".into(),
                "Enter",
                "⚡",
                true,
                ActionKind::RunCustomSourceAction,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyCommand,
                "Copy line",
                "Ctrl+Y",
                "",
                false,
            ));
            list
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
            actions.push(ActionEntry::leaf(
                ActionKind::CustomAction(idx),
                ca.label.clone(),
                if ca.shortcut.is_empty() { "" } else { "custom" },
                "",
                false,
            ));
        }
    }

    actions
}

fn diff_action_label(base: &str, ext_diff: Option<&str>) -> String {
    match ext_diff {
        Some(tool) => format!("{base} ({tool})"),
        None => base.to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn push_target_actions<F>(
    list: &mut Vec<ActionEntry>,
    cfg: &LauncherConfig,
    targets: &TargetList,
    group_label: String,
    shortcut: &'static str,
    icon: &'static str,
    is_default: bool,
    make_kind: F,
) where
    F: Fn(LaunchTarget) -> ActionKind,
{
    let slice = targets.as_slice();
    if slice.len() <= 1 {
        let t = targets.default_target();
        list.push(ActionEntry::leaf(
            make_kind(t),
            format!("{group_label} ({})", target_label(t)),
            shortcut,
            icon,
            is_default,
        ));
        return;
    }

    match cfg.launch.menu {
        ActionMenuStyle::Flat => {
            for (i, &t) in slice.iter().enumerate() {
                list.push(ActionEntry::leaf(
                    make_kind(t),
                    format!("{group_label} ({})", target_label(t)),
                    if i == 0 { shortcut } else { "" },
                    icon,
                    is_default && i == 0,
                ));
            }
        }
        ActionMenuStyle::Submenu => {
            let children: Vec<ActionEntry> = slice
                .iter()
                .enumerate()
                .map(|(i, &t)| {
                    ActionEntry::leaf(
                        make_kind(t),
                        target_submenu_label(t),
                        if i == 0 { "default" } else { "" },
                        target_icon(t),
                        i == 0,
                    )
                })
                .collect();
            list.push(ActionEntry {
                kind: make_kind(targets.default_target()),
                label: group_label,
                shortcut,
                icon,
                is_default,
                children,
            });
        }
    }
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

fn target_submenu_label(target: LaunchTarget) -> &'static str {
    match target {
        LaunchTarget::Pane => "New pane",
        LaunchTarget::Tab => "New tab",
        LaunchTarget::Popup => "Popup",
    }
}

fn target_icon(target: LaunchTarget) -> &'static str {
    match target {
        LaunchTarget::Pane | LaunchTarget::Popup => "◫",
        LaunchTarget::Tab => "🗂",
    }
}

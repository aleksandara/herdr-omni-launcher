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
    let diff = tools.diff_label();
    let git_ui = tools.git_ui.as_deref();
    let browser = tools.file_browser.as_deref();
    let tilish = cfg.uses_tilish();

    let mut actions = match &item.payload {
        ItemPayload::File { .. } | ItemPayload::SearchMatch { .. } => {
            let mut list = vec![ActionEntry::leaf(
                ActionKind::PasteToPane,
                "Paste path into pane",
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
                "Copy full path",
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
                    "Open project workspace (focus or create + run recipe)",
                    "Enter",
                    "🚀",
                    true,
                ),
                ActionEntry::leaf(
                    ActionKind::PivotCwd,
                    "Browse project in launcher",
                    "Ctrl+Enter",
                    "📂",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateTabInDir,
                    "Open project in new tab",
                    "Ctrl+T",
                    "🗂",
                    false,
                ),
            ];
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.agent,
                "Spawn AI agent in project".into(),
                "",
                "",
                false,
                ActionKind::SpawnAgent,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyPath,
                "Copy project path",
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
                    "Paste directory into pane",
                    "Enter",
                    "📋",
                    true,
                ),
                ActionEntry::leaf(
                    ActionKind::PivotCwd,
                    "Browse directory in launcher",
                    "Ctrl+Enter",
                    "📂",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateTabInDir,
                    "Create new tab in directory",
                    "Ctrl+T",
                    "🗂",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateWorkspaceInDir,
                    "Create new workspace in directory",
                    "Ctrl+W",
                    "▣",
                    false,
                ),
            ];
            if tilish {
                list.push(ActionEntry::leaf(
                    ActionKind::NewPaneInDir,
                    "New pane in directory (tilish)",
                    "Ctrl+V",
                    "◫",
                    false,
                ));
            } else {
                list.push(ActionEntry::leaf(
                    ActionKind::SplitPaneRightInDir,
                    "Split pane right in directory",
                    "Ctrl+V",
                    "◫",
                    false,
                ));
                list.push(ActionEntry::leaf(
                    ActionKind::SplitPaneDownInDir,
                    "Split pane down in directory",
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
                "Spawn AI agent".into(),
                "",
                "",
                false,
                ActionKind::SpawnAgent,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyPath,
                "Copy full path",
                "Ctrl+Y",
                "📎",
                false,
            ));
            list
        }
        ItemPayload::Workspace { .. } => {
            let mut list = vec![
                ActionEntry::leaf(ActionKind::FocusTarget, "Focus workspace", "Enter", "🎯", true),
                ActionEntry::leaf(
                    ActionKind::ToggleCollapse,
                    "Expand / Collapse",
                    "Space",
                    "▾",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateTabInDir,
                    "Create new tab in workspace",
                    "Ctrl+T",
                    "🗂",
                    false,
                ),
            ];
            push_target_actions(
                &mut list,
                cfg,
                &cfg.launch.agent,
                "Spawn AI agent".into(),
                "",
                "",
                false,
                ActionKind::SpawnAgent,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyCwd,
                "Copy workspace directory",
                "Ctrl+Y",
                "📎",
                false,
            ));
            list
        }
        ItemPayload::Tab { .. } => vec![
            ActionEntry::leaf(ActionKind::FocusTarget, "Focus tab", "Enter", "🎯", true),
            ActionEntry::leaf(
                ActionKind::ToggleCollapse,
                "Expand / Collapse",
                "Space",
                "▾",
                false,
            ),
            ActionEntry::leaf(ActionKind::CloseTarget, "Close tab", "Ctrl+X", "✕", false),
            ActionEntry::leaf(ActionKind::CopyId, "Copy tab ID", "Ctrl+Y", "📎", false),
        ],
        ItemPayload::Pane { .. } => vec![
            ActionEntry::leaf(
                ActionKind::FocusTarget,
                "Focus pane / agent",
                "Enter",
                "🎯",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::ApproveAgent,
                "Approve / send Enter to agent",
                "",
                "✓",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::SendYesToAgent,
                "Send 'y' + Enter to agent",
                "",
                "💬",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::InterruptAgent,
                "Send Ctrl+C (interrupt)",
                "",
                "⏹",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::PromptAgent,
                "Send prompt / broadcast to agent(s)",
                "Ctrl+M",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::DenyAgent,
                "Deny / send 'n' + Enter",
                "Alt+D",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::SendPaneOutputToAgent,
                "Send pane output snippet to AI agent",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::CreateTabInDir,
                "New tab in pane directory",
                "Ctrl+T",
                "🗂",
                false,
            ),
            ActionEntry::leaf(ActionKind::ZoomPane, "Toggle pane zoom", "", "", false),
            ActionEntry::leaf(
                ActionKind::MovePaneToNewTab,
                "Move pane to new tab",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::MovePaneToNewWorkspace,
                "Move pane to new workspace",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::SwapPane("left"), "Swap pane left", "", "", false),
            ActionEntry::leaf(
                ActionKind::SwapPane("right"),
                "Swap pane right",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::CloseTarget, "Close pane", "Ctrl+X", "✕", false),
            ActionEntry::leaf(
                ActionKind::CopyCwd,
                "Copy pane directory",
                "Ctrl+Y",
                "📎",
                false,
            ),
            ActionEntry::leaf(ActionKind::CopyId, "Copy pane ID", "", "📎", false),
        ],
        ItemPayload::Host { .. } => vec![
            ActionEntry::leaf(
                ActionKind::OpenHostInNewTab,
                "Attach remote Herdr in new tab",
                "Enter",
                "🌐",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::ReconnectHost,
                "Reconnect / authenticate machine",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::ListRemoteAgents,
                "List remote agents",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::CopyId, "Copy host target", "Ctrl+Y", "📎", false),
        ],
        ItemPayload::Command { command_type, .. } => {
            let mut list = Vec::new();
            if command_type == "popup" {
                push_target_actions(
                    &mut list,
                    cfg,
                    &cfg.launch.popup_commands,
                    "Run command".into(),
                    "Enter",
                    "▶",
                    true,
                    ActionKind::RunPopupCommandIn,
                );
            } else {
                list.push(ActionEntry::leaf(
                    ActionKind::RunCommand,
                    "Run command (default)",
                    "Enter",
                    "▶",
                    true,
                ));
                list.push(ActionEntry::leaf(
                    ActionKind::RunCommandInNewPane,
                    "Run in new pane",
                    "Ctrl+E",
                    "◫",
                    false,
                ));
            }
            list.push(ActionEntry::leaf(
                ActionKind::CopyCommand,
                "Copy command",
                "Ctrl+Y",
                "📎",
                false,
            ));
            list
        }
        ItemPayload::Snippet { auto_submit, .. } => vec![
            ActionEntry::leaf(
                ActionKind::PasteSnippet {
                    submit: *auto_submit,
                },
                if *auto_submit {
                    "Send snippet to pane (submit)"
                } else {
                    "Paste snippet into pane"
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
                    "Paste snippet without submitting"
                } else {
                    "Send snippet + press Enter"
                },
                "Ctrl+E",
                "",
                false,
            ),
            ActionEntry::leaf(ActionKind::CopyCommand, "Copy snippet", "Ctrl+Y", "", false),
        ],
        ItemPayload::HistoryCmd { .. } => vec![
            ActionEntry::leaf(
                ActionKind::PasteToPane,
                "Paste command into pane",
                "Enter",
                "📋",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::RunCommandInPane,
                "Run command in pane",
                "",
                "▶",
                false,
            ),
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
                format!("Diff file in {diff}"),
                "Enter",
                "±",
                true,
                ActionKind::OpenHunkFileDiffIn,
            );
            list.push(ActionEntry::leaf(
                ActionKind::OpenHunkStagedDiffIn(cfg.launch.diff.default_target()),
                format!("Review all staged in {diff}"),
                "",
                "🟢",
                false,
            ));
            list.push(ActionEntry::leaf(
                ActionKind::OpenHunkWorkingDiffIn(cfg.launch.diff.default_target()),
                format!("Review all unstaged in {diff}"),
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
                "Paste path into pane",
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
                "Copy full path",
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
                format!("Compare vs branch in {diff}"),
                "Enter",
                "±",
                true,
                ActionKind::CompareWithHunkIn,
            );
            list.extend([
                ActionEntry::leaf(
                    ActionKind::CheckoutBranch,
                    "Checkout branch",
                    "",
                    "🌿",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateHerdrWorktree,
                    "Create Herdr worktree from branch",
                    "",
                    "",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::PasteGitValue,
                    "Paste branch name into pane",
                    "",
                    "📋",
                    false,
                ),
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
                format!("Show commit in {diff}"),
                "Enter",
                "±",
                true,
                ActionKind::OpenHunkCommitShowIn,
            );
            list.extend([
                ActionEntry::leaf(
                    ActionKind::CompareWithHunkIn(cfg.launch.diff.default_target()),
                    format!("Compare all changes vs commit in {diff}"),
                    "",
                    "±",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::PasteGitValue,
                    "Paste commit hash into pane",
                    "",
                    "📋",
                    false,
                ),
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
                format!("Run {diff}"),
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
                    "Open worktree in Herdr",
                    "Enter",
                    "",
                    true,
                ),
                ActionEntry::leaf(
                    ActionKind::PivotCwd,
                    "Browse worktree in launcher",
                    "Ctrl+Enter",
                    "",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateTabInDir,
                    "Open worktree in new tab",
                    "Ctrl+T",
                    "🗂",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CreateWorkspaceInDir,
                    "Open worktree in new workspace",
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
                "Spawn AI agent".into(),
                "",
                "",
                false,
                ActionKind::SpawnAgent,
            );
            list.extend([
                ActionEntry::leaf(
                    ActionKind::PasteToPane,
                    "Paste worktree path into pane",
                    "",
                    "📋",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CopyPath,
                    "Copy worktree path",
                    "Ctrl+Y",
                    "📎",
                    false,
                ),
            ]);
            list
        }
        ItemPayload::GitStash { .. } => vec![
            ActionEntry::leaf(ActionKind::ApplyStash, "Apply stash", "Enter", "", true),
            ActionEntry::leaf(ActionKind::PopStash, "Pop stash", "", "", false),
            ActionEntry::leaf(ActionKind::DropStash, "Drop stash", "Ctrl+X", "", false),
            ActionEntry::leaf(
                ActionKind::PasteGitValue,
                "Paste stash ref into pane",
                "",
                "",
                false,
            ),
        ],
        ItemPayload::Port { .. } => vec![
            ActionEntry::leaf(
                ActionKind::OpenPortUrl,
                "Open http://localhost:<port> in browser",
                "Enter",
                "",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::CopyPortOrUrl,
                "Copy localhost URL",
                "Ctrl+Y",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::KillPortProcess { force: false },
                "Kill process (SIGTERM)",
                "Ctrl+X",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::KillPortProcess { force: true },
                "Force kill process (SIGKILL)",
                "",
                "",
                false,
            ),
        ],
        ItemPayload::Process { .. } => vec![
            ActionEntry::leaf(ActionKind::CopyPid, "Copy PID", "Enter", "", true),
            ActionEntry::leaf(
                ActionKind::KillProcess { force: false },
                "Terminate process (SIGTERM)",
                "Ctrl+X",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::KillProcess { force: true },
                "Force kill process (SIGKILL)",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::CopyCommand,
                "Copy command line",
                "Ctrl+Y",
                "",
                false,
            ),
        ],
        ItemPayload::Container { state, .. } => {
            let running = state.eq_ignore_ascii_case("running");
            let mut list = Vec::new();
            let shell_targets = TargetList::new(vec![LaunchTarget::Pane, LaunchTarget::Tab]);
            push_target_actions(
                &mut list,
                cfg,
                &shell_targets,
                "Shell into container".into(),
                "Enter",
                "",
                true,
                ActionKind::DockerExecIn,
            );
            list.extend([
                ActionEntry::leaf(
                    ActionKind::DockerLogsIn(LaunchTarget::Pane),
                    "Tail container logs (new pane)",
                    "Ctrl+L",
                    "",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::DockerToggle { restart: true },
                    "Restart container",
                    "Ctrl+R",
                    "",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::DockerToggle { restart: false },
                    if running {
                        "Stop container"
                    } else {
                        "Start container"
                    },
                    "Ctrl+X",
                    "",
                    false,
                ),
                ActionEntry::leaf(
                    ActionKind::CopyId,
                    "Copy container ID",
                    "Ctrl+Y",
                    "",
                    false,
                ),
            ]);
            list
        }
        ItemPayload::Session { .. } => vec![
            ActionEntry::leaf(
                ActionKind::AttachSession,
                "Attach session in new tab",
                "Enter",
                "",
                true,
            ),
            ActionEntry::leaf(ActionKind::StopSession, "Stop session", "", "", false),
            ActionEntry::leaf(
                ActionKind::DeleteSession,
                "Delete session",
                "Ctrl+X",
                "",
                false,
            ),
        ],
        ItemPayload::GitHubPr { .. } => vec![
            ActionEntry::leaf(
                ActionKind::OpenGitHubWeb,
                "Open PR in browser",
                "Enter",
                "",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::CheckoutPrWorktree,
                "Checkout PR in Herdr worktree",
                "Ctrl+W",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::SpawnAgentForGitHubItem,
                "Checkout PR in worktree + spawn AI agent",
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::CompareWithHunkIn(cfg.launch.diff.default_target()),
                format!("Compare PR branch in {diff}"),
                "",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::PasteGitValue,
                "Paste PR summary into pane",
                "",
                "",
                false,
            ),
        ],
        ItemPayload::GitHubIssue { .. } => vec![
            ActionEntry::leaf(
                ActionKind::OpenGitHubWeb,
                "Open issue in browser",
                "Enter",
                "",
                true,
            ),
            ActionEntry::leaf(
                ActionKind::SpawnAgentForGitHubItem,
                "Create worktree + spawn AI agent for issue",
                "Ctrl+W",
                "",
                false,
            ),
            ActionEntry::leaf(
                ActionKind::PasteGitValue,
                "Paste issue summary into pane",
                "",
                "",
                false,
            ),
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
                "Run source action".into(),
                "Enter",
                "⚡",
                true,
                ActionKind::RunCustomSourceAction,
            );
            list.push(ActionEntry::leaf(
                ActionKind::CopyCommand,
                "Copy raw line",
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
        LaunchTarget::Pane => "In new pane",
        LaunchTarget::Tab => "In new tab",
        LaunchTarget::Popup => "In popup",
    }
}

fn target_icon(target: LaunchTarget) -> &'static str {
    match target {
        LaunchTarget::Pane | LaunchTarget::Popup => "◫",
        LaunchTarget::Tab => "🗂",
    }
}

//! Action execution, batch dispatch, and pane/tab/popup launch routing.

use super::shell::{
    batch_paste_string, copy_to_clipboard, dir_path, editor_open_command, expand_env_vars,
    file_or_dir_path, git_root_of, parse_spawn_agent_input, paste_string_for_item,
    render_custom_command, shell_escape,
};
use crate::config::{LaunchTarget, PaneStrategy};
use crate::model::{ActionKind, AppContext, ItemPayload, LauncherItem};
use anyhow::{Result, anyhow};
use std::collections::HashSet;
use std::path::Path;
use std::process::{Command, Stdio};

/// Outcome of executing an action: whether the launcher should exit, stay open, or hand off the popup TTY.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecOutcome {
    CloseLauncher,
    StayOpen,
    RunInCurrentTerminal(String),
    PivotCwd(std::path::PathBuf),
}

/// Execute `action` on `item`.
pub fn execute_action(
    ctx: &AppContext,
    item: &LauncherItem,
    action: ActionKind,
) -> Result<ExecOutcome> {
    let editor = ctx.tools.editor.as_str();
    let diff = ctx.tools.diff_tool.as_deref();
    let git_ui = ctx.tools.git_ui.as_deref();
    let browser = ctx.tools.file_browser.as_deref();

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
            let Some(browser) = browser else {
                return Err(anyhow!(
                    "No file browser installed (configure [tools] file_browser in config.toml)"
                ));
            };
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
                    ctx.client.pane_run(
                        &new_pane,
                        &format!("cd {}", shell_escape(&dir.to_string_lossy())),
                    )?;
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
        ActionKind::PivotCwd => {
            if let Some(dir) = dir_path(item, &ctx.cwd)
                && dir.is_dir()
            {
                return Ok(ExecOutcome::PivotCwd(dir));
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::OpenProject => {
            if let ItemPayload::Project {
                path,
                startup_command,
                spawn_agent,
                ..
            } = &item.payload
            {
                let existing_ws = ctx.client.session_snapshot().ok().and_then(|snap| {
                    snap.workspaces.into_iter().find_map(|ws| {
                        (Path::new(&ws.cwd) == path.as_path()).then_some(ws.workspace_id)
                    })
                });
                if let Some(ws_id) = existing_ws {
                    ctx.client.workspace_focus(&ws_id)?;
                } else {
                    let root_pane = ctx.client.workspace_create(path)?;
                    if let Some(cmd) = startup_command
                        && !cmd.trim().is_empty()
                    {
                        let _ = ctx.client.pane_run(&root_pane, &expand_env_vars(cmd));
                    }
                    if let Some(ag) = spawn_agent
                        && !ag.trim().is_empty()
                    {
                        let (kind, name) = parse_spawn_agent_input(ag);
                        let target_pane = if startup_command
                            .as_deref()
                            .is_some_and(|c| !c.trim().is_empty())
                        {
                            ctx.client
                                .pane_split(Some(&root_pane), "right", path)
                                .unwrap_or(root_pane)
                        } else {
                            root_pane
                        };
                        let _ = ctx.client.agent_start(name, kind, &target_pane);
                    }
                }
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
        ActionKind::ToggleCollapse
        | ActionKind::PromptAgent
        | ActionKind::SendPaneOutputToAgent
        | ActionKind::SpawnAgent(_) => Ok(ExecOutcome::StayOpen),
        ActionKind::ApproveAgent => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.pane_send_keys(pane_id, "enter")?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::DenyAgent => {
            if let ItemPayload::Pane { pane_id, .. } = &item.payload {
                ctx.client.send_prompt_to_pane(pane_id, "n")?;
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
                ctx.client.pane_run(
                    &new_pane,
                    &format!("herdr --remote {}", shell_escape(target)),
                )?;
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
                ItemPayload::Container { id, .. } => id.as_str(),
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
                            ctx.config.launch.popup_commands.default_target(),
                            &ctx.cwd,
                            &expanded,
                        );
                    } else if command_type == "pane" {
                        let new_pane = create_pane_for_launch(ctx, &ctx.cwd)?;
                        ctx.client
                            .pane_run(&new_pane, &format!("{expanded}; exit"))?;
                    } else {
                        let _ = Command::new("sh")
                            .args(["-c", &expanded])
                            .current_dir(&ctx.cwd)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn();
                    }
                } else if command_type == "herdr" {
                    let msg = match item.shortcut.as_deref() {
                        Some(sc) => format!("Keybind-only Herdr action — press {sc}"),
                        None => "Keybind-only Herdr action (not runnable via CLI)".to_string(),
                    };
                    anyhow::bail!("{msg}");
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
        ActionKind::PasteSnippet { submit } => {
            if let ItemPayload::Snippet { body, .. } = &item.payload {
                let cwd_s = ctx.cwd.to_string_lossy();
                let git_s = ctx
                    .git_root
                    .as_deref()
                    .unwrap_or(&ctx.cwd)
                    .to_string_lossy();
                let expanded = body
                    .replace("{cwd}", &cwd_s)
                    .replace("{dir}", &cwd_s)
                    .replace("{git_root}", &git_s);
                if let Some(pane_id) = &ctx.caller_pane_id {
                    if submit {
                        ctx.client.send_prompt_to_pane(pane_id, &expanded)?;
                    } else {
                        ctx.client.pane_send_text(pane_id, &expanded)?;
                    }
                } else {
                    copy_to_clipboard(&expanded);
                }
            }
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
                ItemPayload::Snippet { body, .. } => body.clone(),
                ItemPayload::CustomSourceItem { raw_line, .. } => raw_line.clone(),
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
        ActionKind::OpenGitHubWeb => {
            let url = match &item.payload {
                ItemPayload::GitHubPr { url, .. } | ItemPayload::GitHubIssue { url, .. } => {
                    Some(url.as_str())
                }
                _ => None,
            };
            if let Some(u) = url
                && !u.is_empty()
            {
                if !(u.starts_with("https://") || u.starts_with("http://")) {
                    return Err(anyhow!("Refusing to open non-HTTP URL: {u}"));
                }
                let opener = if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                let _ = Command::new(opener).arg(u).spawn();
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::CheckoutPrWorktree => {
            if let ItemPayload::GitHubPr {
                branch, git_root, ..
            } = &item.payload
            {
                validate_git_branch(branch)?;
                run_checked(
                    Command::new("git")
                        .args(["fetch", "origin", "--", branch])
                        .current_dir(git_root),
                    "git fetch",
                )?;
                ctx.client.worktree_create(git_root, branch)?;
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::SpawnAgentForGitHubItem => {
            match &item.payload {
                ItemPayload::GitHubPr {
                    number,
                    title,
                    branch,
                    url,
                    git_root,
                    ..
                } => {
                    validate_git_branch(branch)?;
                    run_checked(
                        Command::new("git")
                            .args(["fetch", "origin", "--", branch])
                            .current_dir(git_root),
                        "git fetch",
                    )?;
                    ctx.client.worktree_create(git_root, branch)?;
                    if let Ok(snap) = ctx.client.session_snapshot()
                        && let Some(pid) = snap.focused_pane_id
                    {
                        ctx.client.agent_start(
                            &format!("pr-{number}"),
                            &ctx.tools.default_agent,
                            &pid,
                        )?;
                        let clean_title = sanitize_remote_text(title);
                        let clean_url = sanitize_remote_text(url);
                        let clean_branch = sanitize_remote_text(branch);
                        let _ = ctx.client.send_prompt_to_pane(
                            &pid,
                            &format!(
                                "Review PR #{number}: {clean_title} ({clean_url}) on branch {clean_branch}"
                            ),
                        );
                    }
                }
                ItemPayload::GitHubIssue {
                    number,
                    title,
                    url,
                    git_root,
                    ..
                } => {
                    let branch = format!("issue-{number}");
                    ctx.client.worktree_create(git_root, &branch)?;
                    if let Ok(snap) = ctx.client.session_snapshot()
                        && let Some(pid) = snap.focused_pane_id
                    {
                        ctx.client.agent_start(
                            &format!("issue-{number}"),
                            &ctx.tools.default_agent,
                            &pid,
                        )?;
                        let clean_title = sanitize_remote_text(title);
                        let clean_url = sanitize_remote_text(url);
                        let _ = ctx.client.send_prompt_to_pane(
                            &pid,
                            &format!("Work on issue #{number}: {clean_title} ({clean_url})"),
                        );
                    }
                }
                _ => {}
            }
            Ok(ExecOutcome::CloseLauncher)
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
                validate_pid(pid)?;
                let sig = if force { "-KILL" } else { "-TERM" };
                run_checked(Command::new("kill").args([sig, pid]), "kill")?;
            }
            Ok(ExecOutcome::StayOpen)
        }
        ActionKind::KillProcess { force } => {
            if let ItemPayload::Process { pid, .. } = &item.payload {
                validate_pid(pid)?;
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
        ActionKind::DockerExecIn(target) => {
            if let ItemPayload::Container { id, .. } = &item.payload {
                let esc = shell_escape(id);
                let cmd = format!(
                    "docker exec -it {esc} sh -c 'command -v bash >/dev/null && exec bash || exec sh'"
                );
                return launch_command_at(ctx, target, &ctx.cwd, &cmd);
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::DockerLogsIn(target) => {
            if let ItemPayload::Container { id, .. } = &item.payload {
                let cmd = format!("docker logs -f --tail 100 {}", shell_escape(id));
                return launch_command_at(ctx, target, &ctx.cwd, &cmd);
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::DockerToggle { restart } => {
            if let ItemPayload::Container { id, state, .. } = &item.payload {
                let sub = if restart {
                    "restart"
                } else if state.eq_ignore_ascii_case("running") {
                    "stop"
                } else {
                    "start"
                };
                run_checked(
                    Command::new("docker").args([sub, id]),
                    &format!("docker {sub}"),
                )?;
            }
            Ok(ExecOutcome::StayOpen)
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
            let Some(git_ui) = git_ui else {
                return Err(anyhow!(
                    "No git TUI installed (configure [tools] git_ui in config.toml)"
                ));
            };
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
                if let Some(diff) = diff {
                    if *staged {
                        format!("{diff} diff --staged -- {escaped_file}")
                    } else if status_code == "??" {
                        format!("{diff} open {escaped_file}")
                    } else {
                        format!("{diff} diff -- {escaped_file}")
                    }
                } else if *staged {
                    format!("git diff --color=always --staged -- {escaped_file} | less -R")
                } else if status_code == "??" {
                    format!("less -R -- {escaped_file}")
                } else {
                    format!("git diff --color=always -- {escaped_file} | less -R")
                }
            } else if let Some(diff) = diff {
                format!("{diff} diff")
            } else {
                "git diff --color=always | less -R".to_string()
            };
            launch_command_at(ctx, target, &dir, &cmd)
        }
        ActionKind::OpenHunkStagedDiffIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            let cmd = diff.map_or_else(
                || "git diff --color=always --staged | less -R".to_string(),
                |d| format!("{d} diff --staged"),
            );
            launch_command_at(ctx, target, &dir, &cmd)
        }
        ActionKind::OpenHunkWorkingDiffIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            let cmd = diff.map_or_else(
                || "git diff --color=always | less -R".to_string(),
                |d| format!("{d} diff"),
            );
            launch_command_at(ctx, target, &dir, &cmd)
        }
        ActionKind::CompareWithHunkIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            let args = match &item.payload {
                ItemPayload::GitBranch { name, .. } => Some(shell_escape(name)),
                ItemPayload::GitCommit { hash, .. } => Some(shell_escape(hash)),
                ItemPayload::GitDiffExpr { expr, .. } => {
                    let escaped: Vec<String> = expr.split_whitespace().map(shell_escape).collect();
                    Some(escaped.join(" "))
                }
                ItemPayload::GitHubPr { branch, .. } => Some(shell_escape(branch)),
                _ => None,
            };
            let cmd = match (diff, args) {
                (Some(d), Some(a)) => format!("{d} diff {a}"),
                (Some(d), None) => format!("{d} diff"),
                (None, Some(a)) => format!("git diff --color=always {a} | less -R"),
                (None, None) => "git diff --color=always | less -R".to_string(),
            };
            launch_command_at(ctx, target, &dir, &cmd)
        }
        ActionKind::OpenHunkCommitShowIn(target) => {
            let dir = git_root_of(item, &ctx.cwd);
            let hash = if let ItemPayload::GitCommit { hash, .. } = &item.payload {
                Some(shell_escape(hash))
            } else {
                None
            };
            let cmd = match (diff, hash) {
                (Some(d), Some(h)) => format!("{d} show {h}"),
                (Some(d), None) => format!("{d} show"),
                (None, Some(h)) => format!("git show --color=always {h} | less -R"),
                (None, None) => "git show --color=always | less -R".to_string(),
            };
            launch_command_at(ctx, target, &dir, &cmd)
        }
        ActionKind::PasteGitValue => {
            if let Some(pane_id) = &ctx.caller_pane_id {
                let val = match &item.payload {
                    ItemPayload::GitBranch { name, .. } => format!("{name} "),
                    ItemPayload::GitCommit { hash, .. } => format!("{hash} "),
                    ItemPayload::GitStash { reference, .. } => format!("{reference} "),
                    ItemPayload::GitHubPr {
                        number, title, url, ..
                    } => format!("PR #{number}: {title} ({url}) "),
                    ItemPayload::GitHubIssue {
                        number, title, url, ..
                    } => format!("Issue #{number}: {title} ({url}) "),
                    _ => String::new(),
                };
                if !val.is_empty() {
                    ctx.client.pane_send_text(pane_id, &val)?;
                }
            }
            Ok(ExecOutcome::CloseLauncher)
        }
        ActionKind::RunCustomSourceAction(target) => {
            if let ItemPayload::CustomSourceItem {
                source_idx,
                raw_line,
                fields,
            } = &item.payload
                && let Some(src) = ctx.config.custom_sources.get(*source_idx)
            {
                if src.action_command.trim().is_empty() {
                    if let Some(pane_id) = &ctx.caller_pane_id {
                        ctx.client.pane_send_text(pane_id, raw_line)?;
                    } else {
                        copy_to_clipboard(raw_line);
                    }
                    return Ok(ExecOutcome::CloseLauncher);
                }
                let cmd = crate::providers::sources::expand_source_template(
                    &src.action_command,
                    raw_line,
                    fields,
                );
                return launch_command_at(ctx, target, &ctx.cwd, &cmd);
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
            if let Ok(before_snap) = ctx.client.session_snapshot() {
                let before: HashSet<String> =
                    before_snap.all_panes().map(|p| p.pane_id.clone()).collect();

                let mut parts = ctx.config.layout.tilish_action.splitn(2, '.');
                let plugin_id = parts.next().unwrap_or("herdr-tilish");
                let action_id = parts.next().unwrap_or("new-pane");
                if ctx
                    .client
                    .plugin_action_invoke(plugin_id, action_id)
                    .is_ok()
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
    let root_esc = shell_escape(&root.to_string_lossy());
    let file_args = files.join(" ");
    if let Some(diff) = ctx.tools.diff_tool.as_deref() {
        Some(format!("cd {root_esc} && {diff} diff -- {file_args}"))
    } else {
        Some(format!(
            "cd {root_esc} && git diff --color=always -- {file_args} | less -R"
        ))
    }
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

fn validate_git_branch(branch: &str) -> Result<()> {
    if branch.is_empty()
        || branch.starts_with('-')
        || branch.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(anyhow!("Invalid git branch name: {branch:?}"));
    }
    Ok(())
}

fn sanitize_remote_text(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

fn validate_pid(pid: &str) -> Result<()> {
    match pid.parse::<u32>() {
        Ok(p) if p > 1 => Ok(()),
        _ => Err(anyhow!("Invalid target PID: {pid:?}")),
    }
}

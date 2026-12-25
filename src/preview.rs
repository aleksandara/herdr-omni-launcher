//! Live ANSI-styled preview content generator for the right-hand preview pane.

use crate::ansi;
use crate::model::{AppContext, ItemPayload, LauncherItem};
use ratatui::text::Line;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const MAX_PREVIEW_LINES: usize = 120;
const MAX_PREVIEW_BYTES: usize = 32 * 1024;
const MAX_PREVIEW_LINE_BYTES: usize = 4 * 1024;
const MAX_SKIP_BYTES: usize = 2 * 1024 * 1024;
const SUBPROCESS_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_CONCURRENT_PREVIEWS: usize = 4;

static PREVIEW_GATE: OnceLock<(Mutex<usize>, Condvar)> = OnceLock::new();

struct PreviewPermit;

impl PreviewPermit {
    fn acquire() -> Self {
        let (lock, cvar) = PREVIEW_GATE.get_or_init(|| (Mutex::new(0), Condvar::new()));
        let mut active = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *active >= MAX_CONCURRENT_PREVIEWS {
            active = cvar
                .wait(active)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        *active += 1;
        Self
    }
}

impl Drop for PreviewPermit {
    fn drop(&mut self) {
        if let Some((lock, cvar)) = PREVIEW_GATE.get() {
            let mut active = lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *active = active.saturating_sub(1);
            cvar.notify_one();
        }
    }
}

struct CommandOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn read_pipe_bounded<R: Read>(mut reader: R, max_bytes: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = reader.by_ref().take(max_bytes as u64).read_to_end(&mut out);
    out
}

fn wait_with_timeout(child: &mut Child, timeout: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + timeout;
    let mut sleep_ms = 5_u64;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {
                let now = Instant::now();
                if now >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                let remaining = deadline.saturating_duration_since(now);
                std::thread::sleep(remaining.min(Duration::from_millis(sleep_ms)));
                sleep_ms = (sleep_ms * 2).min(25);
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn run_command_with_timeout(
    cmd: &mut Command,
    timeout: Duration,
    max_bytes: usize,
) -> Option<CommandOutput> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout_handle = child
        .stdout
        .take()
        .map(|s| std::thread::spawn(move || read_pipe_bounded(s, max_bytes)));
    let stderr_handle = child
        .stderr
        .take()
        .map(|s| std::thread::spawn(move || read_pipe_bounded(s, max_bytes)));
    let status = wait_with_timeout(&mut child, timeout)?;
    let stdout = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    Some(CommandOutput {
        status,
        stdout,
        stderr,
    })
}

/// Rendered preview data for the currently selected item.
#[derive(Clone, Debug, Default)]
pub struct PreviewContent {
    pub title: String,
    pub lines: Vec<Line<'static>>,
    pub tail_to_bottom: bool,
    pub highlight_line: Option<usize>,
}

/// Generate styled preview content for `item`.
#[must_use]
pub fn load_preview(ctx: &AppContext, item: &LauncherItem) -> PreviewContent {
    let _permit = PreviewPermit::acquire();
    match &item.payload {
        ItemPayload::File { path, display_path } => PreviewContent {
            title: display_path.clone(),
            lines: preview_file(path, None, ctx.config.features.bat_preview),
            tail_to_bottom: false,
            highlight_line: None,
        },
        ItemPayload::SearchMatch {
            path,
            rel_path,
            line_num,
        } => {
            let start = line_num.saturating_sub(25).max(1);
            let highlight_idx = line_num.saturating_sub(start);
            PreviewContent {
                title: format!("{rel_path}:{line_num}"),
                lines: preview_file(path, Some(*line_num), ctx.config.features.bat_preview),
                tail_to_bottom: false,
                highlight_line: Some(highlight_idx),
            }
        }
        ItemPayload::HistoryCmd { command } => PreviewContent {
            title: "Shell History".to_string(),
            lines: command.lines().map(|l| Line::from(l.to_string())).collect(),
            tail_to_bottom: false,
            highlight_line: None,
        },
        ItemPayload::Snippet {
            title,
            body,
            auto_submit,
        } => {
            let mut lines = vec![
                Line::from(format!("Snippet:  {title}")),
                Line::from(format!(
                    "Submit:   {}",
                    if *auto_submit {
                        "paste + Enter"
                    } else {
                        "paste only"
                    }
                )),
                Line::default(),
            ];
            for l in body.lines() {
                lines.push(Line::from(l.to_string()));
            }
            PreviewContent {
                title: format!("✂ {title}"),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::Host { id, label, target } => PreviewContent {
            title: format!("Host: {label}"),
            lines: vec![
                Line::from(format!("ID:      {id}")),
                Line::from(format!("Label:   {label}")),
                Line::from(format!("Target:  {target}")),
                Line::from(format!("Status:  {}", item.meta)),
                Line::default(),
                Line::from("Enter: attach in new tab"),
            ],
            tail_to_bottom: false,
            highlight_line: None,
        },
        ItemPayload::Port {
            port,
            pid,
            process,
            address,
        } => {
            let mut lines = vec![
                Line::from(format!("Port:     {port}")),
                Line::from(format!("Process:  {process} (pid {pid})")),
                Line::from(format!("Address:  {address}")),
                Line::from(format!("URL:      http://localhost:{port}")),
                Line::default(),
            ];
            if let Some(out) = run_command_with_timeout(
                Command::new("ps").args(["-p", pid, "-o", "pid,ppid,user,%cpu,%mem,etime,command"]),
                SUBPROCESS_TIMEOUT,
                MAX_PREVIEW_BYTES,
            ) && out.status.success()
            {
                for l in String::from_utf8_lossy(&out.stdout).lines() {
                    lines.push(Line::from(l.to_string()));
                }
            }
            PreviewContent {
                title: format!(":{port} ({process})"),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::Process {
            pid,
            ppid,
            cpu,
            mem,
            user,
            name,
            command,
        } => {
            let mut lines = vec![
                Line::from(format!("Process:  {name}")),
                Line::from(format!("PID:      {pid}  (PPID {ppid})")),
                Line::from(format!("User:     {user}")),
                Line::from(format!("Usage:    {cpu}% CPU · {mem}% MEM")),
                Line::from(format!("Command:  {command}")),
                Line::default(),
            ];
            if let Some(out) = run_command_with_timeout(
                Command::new("ps").args([
                    "-p",
                    pid,
                    "-o",
                    "pid,ppid,user,%cpu,%mem,etime,stat,command",
                ]),
                SUBPROCESS_TIMEOUT,
                MAX_PREVIEW_BYTES,
            ) && out.status.success()
            {
                for l in String::from_utf8_lossy(&out.stdout).lines() {
                    lines.push(Line::from(l.to_string()));
                }
            }
            if let Some(out) = run_command_with_timeout(
                Command::new("lsof").args(["-Pan", "-p", pid, "-iTCP", "-sTCP:LISTEN"]),
                SUBPROCESS_TIMEOUT,
                MAX_PREVIEW_BYTES,
            ) && !out.stdout.is_empty()
            {
                let text = String::from_utf8_lossy(&out.stdout);
                let port_lines: Vec<&str> = text.lines().collect();
                if port_lines.len() > 1 {
                    lines.push(Line::default());
                    lines.push(Line::from("Listening Ports:"));
                    for l in port_lines.into_iter().take(12) {
                        lines.push(Line::from(l.to_string()));
                    }
                }
            }
            PreviewContent {
                title: format!("{name} (pid {pid})"),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::Container {
            id,
            name,
            image,
            status,
            state,
            ports,
        } => {
            let mut lines = vec![
                Line::from(format!("Container: {name} ({id})")),
                Line::from(format!("Image:     {image}")),
                Line::from(format!("State:     {state} ({status})")),
            ];
            if !ports.is_empty() {
                lines.push(Line::from(format!("Ports:     {ports}")));
            }
            lines.push(Line::default());
            if let Some(out) = run_command_with_timeout(
                Command::new("docker").args(["logs", "--tail", "80", id]),
                SUBPROCESS_TIMEOUT,
                MAX_PREVIEW_BYTES,
            ) {
                let combined = if out.stdout.is_empty() {
                    String::from_utf8_lossy(&out.stderr)
                } else {
                    String::from_utf8_lossy(&out.stdout)
                };
                lines.extend(
                    ansi::parse_ansi_lines(&combined)
                        .into_iter()
                        .take(MAX_PREVIEW_LINES),
                );
            }
            PreviewContent {
                title: format!("🐳 {name}"),
                lines,
                tail_to_bottom: true,
                highlight_line: None,
            }
        }
        ItemPayload::Session {
            name,
            running,
            is_default,
        } => PreviewContent {
            title: format!("Session: {name}"),
            lines: vec![
                Line::from(format!("Name:     {name}")),
                Line::from(format!(
                    "State:    {}",
                    if *running { "running" } else { "stopped" }
                )),
                Line::from(format!("Default:  {is_default}")),
                Line::default(),
                Line::from("Enter: attach in new tab"),
            ],
            tail_to_bottom: false,
            highlight_line: None,
        },
        ItemPayload::Dir { path, display_path }
        | ItemPayload::GitWorktree {
            path,
            branch: display_path,
        } => PreviewContent {
            title: display_path.clone(),
            lines: preview_dir(path),
            tail_to_bottom: false,
            highlight_line: None,
        },
        ItemPayload::Project {
            name,
            path,
            startup_command,
            spawn_agent,
        } => {
            let mut lines = vec![
                Line::from(format!("Project:  {name}")),
                Line::from(format!("Path:     {}", path.display())),
            ];
            if let Some(cmd) = startup_command
                && !cmd.trim().is_empty()
            {
                lines.push(Line::from(format!("Startup:  {cmd}")));
            }
            if let Some(ag) = spawn_agent
                && !ag.trim().is_empty()
            {
                lines.push(Line::from(format!("Agent:    {ag}")));
            }
            lines.push(Line::default());
            lines.extend(preview_dir(path));
            PreviewContent {
                title: format!("🚀 {name}"),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::Pane { pane_id, cwd, .. } => {
            let mut lines = ctx
                .client
                .pane_read(pane_id, 80)
                .ok()
                .map(|text| {
                    let mut parsed = ansi::parse_ansi_lines(&text);
                    while parsed
                        .last()
                        .is_some_and(|l| l.to_string().trim().is_empty())
                    {
                        parsed.pop();
                    }
                    parsed
                })
                .filter(|parsed| !parsed.is_empty())
                .unwrap_or_else(|| {
                    vec![
                        Line::from(format!("Pane: {pane_id}")),
                        Line::from(format!("CWD:  {}", cwd.display())),
                        Line::default(),
                        Line::from("(No live output captured)"),
                    ]
                });
            if lines.len() > MAX_PREVIEW_LINES {
                let start = lines.len() - MAX_PREVIEW_LINES;
                lines = lines.split_off(start);
            }
            PreviewContent {
                title: format!("{} ({pane_id})", item.title),
                lines,
                tail_to_bottom: true,
                highlight_line: None,
            }
        }
        ItemPayload::Workspace { workspace_id, cwd } => {
            let mut lines = vec![
                Line::from(format!("Workspace: {} ({workspace_id})", item.title)),
                Line::from(format!("Directory: {}", cwd.display())),
            ];
            if !item.meta.is_empty() {
                lines.push(Line::from(format!("Branch:    {}", item.meta)));
            }
            lines.push(Line::default());
            lines.extend(preview_dir(cwd));
            PreviewContent {
                title: item.title.clone(),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::Tab {
            tab_id,
            workspace_id,
            cwd,
        } => {
            let mut lines = vec![
                Line::from(format!("Tab:       {} ({tab_id})", item.title)),
                Line::from(format!("Workspace: {workspace_id}")),
            ];
            if let Some(dir) = cwd {
                lines.push(Line::from(format!("Directory: {}", dir.display())));
            }
            PreviewContent {
                title: item.title.clone(),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::Command {
            action_name,
            shell_command,
            plugin_action,
            herdr_subcommand,
            description,
            ..
        } => {
            let mut lines = vec![
                Line::from(format!("Command:  {action_name}")),
                Line::from(format!("Type:     {}", item.meta)),
            ];
            if let Some(sc) = &item.shortcut {
                lines.push(Line::from(format!("Keybind:  {sc}")));
            }
            if let Some(cmd) = shell_command {
                lines.push(Line::from(format!("Shell:    {cmd}")));
            }
            if let Some((p, a)) = plugin_action {
                lines.push(Line::from(format!("Plugin:   {p}.{a}")));
            }
            if let Some(args) = herdr_subcommand {
                lines.push(Line::from(format!("Herdr:    herdr {}", args.join(" "))));
            }
            if !description.is_empty() {
                lines.push(Line::default());
                lines.push(Line::from(description.clone()));
            }
            PreviewContent {
                title: action_name.clone(),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::GitFile {
            path,
            rel_path,
            status_code,
            staged,
            git_root,
        } => {
            let lines = if *staged {
                run_git_preview(
                    git_root,
                    &["diff", "--cached", "--color=always", "--", rel_path],
                )
            } else if status_code == "??" {
                preview_file(path, None, ctx.config.features.bat_preview)
            } else {
                run_git_preview(git_root, &["diff", "--color=always", "--", rel_path])
            };
            let label = if *staged { "staged" } else { "unstaged" };
            PreviewContent {
                title: format!("{rel_path} [{label}:{status_code}]"),
                lines: if lines.is_empty() {
                    preview_file(path, None, ctx.config.features.bat_preview)
                } else {
                    lines
                },
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::GitBranch { name, git_root } => {
            let mut lines =
                run_git_preview(git_root, &["diff", "--stat", "--color=always", name, "--"]);
            if !lines.is_empty() {
                lines.push(Line::default());
            }
            lines.extend(run_git_preview(
                git_root,
                &["log", "-n", "15", "--oneline", "--color=always", name],
            ));
            PreviewContent {
                title: format!("Branch: {name}"),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::GitCommit {
            hash,
            summary,
            git_root,
        } => PreviewContent {
            title: format!("{hash} · {summary}"),
            lines: run_git_preview(git_root, &["show", "--stat", "--color=always", hash]),
            tail_to_bottom: false,
            highlight_line: None,
        },
        ItemPayload::GitStash {
            reference,
            summary,
            git_root,
        } => PreviewContent {
            title: format!("{reference} · {summary}"),
            lines: run_git_preview(
                git_root,
                &["stash", "show", "-p", "--color=always", reference],
            ),
            tail_to_bottom: false,
            highlight_line: None,
        },
        ItemPayload::GitDiffExpr { expr, git_root } => {
            let expr_args: Vec<&str> = expr.split_whitespace().collect();
            let forbidden_flag = expr_args.iter().any(|tok| {
                tok.starts_with("--output")
                    || *tok == "--ext-diff"
                    || *tok == "--no-index"
                    || *tok == "--textconv"
                    || tok.starts_with("--exec")
            });
            let lines = if forbidden_flag {
                vec![Line::from(format!(
                    "Disallowed flag in live diff preview: {expr}"
                ))]
            } else {
                let mut stat_args = vec![
                    "-c",
                    "diff.external=",
                    "diff",
                    "--no-ext-diff",
                    "--stat",
                    "--color=always",
                ];
                stat_args.extend(expr_args.iter().copied());

                let mut git_cmd = Command::new("git");
                git_cmd.args(&stat_args).current_dir(git_root);
                let out = run_command_with_timeout(&mut git_cmd, SUBPROCESS_TIMEOUT, MAX_PREVIEW_BYTES);

                match out {
                    Some(o) if !o.status.success() => {
                        let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                        if err.is_empty() {
                            vec![Line::from(format!("git diff failed for: {expr}"))]
                        } else {
                            err.lines().map(|l| Line::from(l.to_string())).collect()
                        }
                    }
                    Some(o) => {
                        let mut out_lines: Vec<Line<'static>> =
                            ansi::parse_ansi_lines(&String::from_utf8_lossy(&o.stdout))
                                .into_iter()
                                .take(MAX_PREVIEW_LINES / 2)
                                .collect();
                        if !out_lines.is_empty() {
                            out_lines.push(Line::default());
                        }
                        let mut diff_args = vec![
                            "-c",
                            "diff.external=",
                            "diff",
                            "--no-ext-diff",
                            "--color=always",
                        ];
                        diff_args.extend(expr_args);
                        out_lines.extend(run_git_preview(git_root, &diff_args));
                        out_lines.truncate(MAX_PREVIEW_LINES);
                        if out_lines.is_empty() {
                            vec![Line::from(format!("No differences for: {expr}"))]
                        } else {
                            out_lines
                        }
                    }
                    None => vec![Line::from(format!("Failed or timed out running git: {expr}"))],
                }
            };

            PreviewContent {
                title: format!("{} {expr}", ctx.tools.diff_label()),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::GitHubPr {
            number,
            title,
            branch,
            author,
            url,
            is_draft,
            body,
            git_root,
        } => {
            let mut lines = vec![
                Line::from(format!(
                    "PR #{number}: {title}{}",
                    if *is_draft { " (draft)" } else { "" }
                )),
                Line::from(format!("Author:  {author}")),
                Line::from(format!("Branch:  {branch}")),
                Line::from(format!("URL:     {url}")),
                Line::default(),
            ];
            if !body.trim().is_empty() {
                for l in body.lines().take(30) {
                    lines.push(Line::from(l.to_string()));
                }
                lines.push(Line::default());
            }
            let num_s = number.to_string();
            if let Some(out) = run_command_with_timeout(
                Command::new("gh")
                    .args(["pr", "diff", "--name-only", &num_s])
                    .current_dir(git_root),
                SUBPROCESS_TIMEOUT,
                MAX_PREVIEW_BYTES,
            ) && out.status.success()
            {
                let files: Vec<&str> = std::str::from_utf8(&out.stdout)
                    .unwrap_or("")
                    .lines()
                    .take(30)
                    .collect();
                if !files.is_empty() {
                    lines.push(Line::from("Changed files:"));
                    for f in files {
                        lines.push(Line::from(format!("  {f}")));
                    }
                }
            }
            PreviewContent {
                title: format!("PR #{number}"),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::GitHubIssue {
            number,
            title,
            author,
            url,
            labels,
            body,
            ..
        } => {
            let mut lines = vec![
                Line::from(format!("Issue #{number}: {title}")),
                Line::from(format!("Author:  {author}")),
            ];
            if !labels.is_empty() {
                lines.push(Line::from(format!("Labels:  {}", labels.join(", "))));
            }
            lines.push(Line::from(format!("URL:     {url}")));
            lines.push(Line::default());
            for l in body.lines().take(60) {
                lines.push(Line::from(l.to_string()));
            }
            PreviewContent {
                title: format!("Issue #{number}"),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
        ItemPayload::CustomSourceItem {
            source_idx,
            raw_line,
            fields,
        } => {
            let mut lines = Vec::new();
            if let Some(src) = ctx.config.custom_sources.get(*source_idx)
                && let Some(prev_tpl) = &src.preview_command
                && !prev_tpl.trim().is_empty()
            {
                let cmd =
                    crate::providers::sources::expand_source_template(prev_tpl, raw_line, fields);
                if let Some(out) = run_command_with_timeout(
                    Command::new("sh")
                        .args(["-c", &cmd])
                        .current_dir(&ctx.cwd),
                    SUBPROCESS_TIMEOUT,
                    MAX_PREVIEW_BYTES,
                ) {
                    let text = String::from_utf8_lossy(&out.stdout);
                    lines.extend(
                        ansi::parse_ansi_lines(&text)
                            .into_iter()
                            .take(MAX_PREVIEW_LINES),
                    );
                }
            }
            if lines.is_empty() {
                lines.push(Line::from(raw_line.clone()));
                if fields.len() > 1 {
                    lines.push(Line::default());
                    for (i, f) in fields.iter().enumerate() {
                        lines.push(Line::from(format!("{{{i}}} = {f}")));
                    }
                }
            }
            PreviewContent {
                title: item.title.clone(),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
    }
}

fn preview_file(path: &Path, highlight_line: Option<usize>, use_bat: bool) -> Vec<Line<'static>> {
    let Ok(meta) = std::fs::metadata(path) else {
        return vec![Line::from(format!("Cannot open {}", path.display()))];
    };
    if meta.is_dir() {
        return preview_dir(path);
    }
    if !meta.is_file() {
        return vec![Line::from(format!(
            "Not a regular file ({})",
            path.display()
        ))];
    }
    let Ok(mut file) = File::open(path) else {
        return vec![Line::from(format!("Cannot open {}", path.display()))];
    };
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return vec![Line::from(format!(
            "Not a regular file ({})",
            path.display()
        ))];
    }
    let mut probe = vec![0_u8; 512];
    let Ok(n) = file.read(&mut probe) else {
        return vec![Line::from("Cannot read file")];
    };
    if probe[..n].contains(&0) {
        return vec![Line::from(format!("Binary file ({})", path.display()))];
    }

    let (start_line, end_line) = match highlight_line {
        Some(ln) => (ln.saturating_sub(25).max(1), ln + 60),
        None => (1, MAX_PREVIEW_LINES),
    };
    let range = match highlight_line {
        Some(_) => format!("{start_line}:{end_line}"),
        None => format!(":{MAX_PREVIEW_LINES}"),
    };
    let bat_args = vec![
        "--style=numbers".to_string(),
        "--color=always".to_string(),
        "--paging=never".to_string(),
        "--line-range".to_string(),
        range,
    ];

    if use_bat
        && let Some(out) = run_command_with_timeout(
            Command::new("bat")
                .args(&bat_args)
                .arg("--")
                .arg(path)
                .env(
                    "BAT_THEME",
                    std::env::var("BAT_THEME").unwrap_or_else(|_| "base16-256".to_string()),
                ),
            SUBPROCESS_TIMEOUT,
            MAX_PREVIEW_BYTES,
        )
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        let parsed = ansi::parse_ansi_lines(&text);
        if !parsed.is_empty() {
            return parsed;
        }
    }

    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let mut reader = BufReader::new(file);
    let mut lines = Vec::new();
    let mut buf = Vec::new();
    let mut line_no = 0usize;
    let mut collected_bytes = 0usize;
    let mut skipped_bytes = 0usize;

    while line_no < end_line && lines.len() < MAX_PREVIEW_LINES {
        buf.clear();
        let limit = if line_no + 1 < start_line {
            MAX_SKIP_BYTES.saturating_sub(skipped_bytes)
        } else {
            MAX_PREVIEW_BYTES
                .saturating_sub(collected_bytes)
                .min(MAX_PREVIEW_LINE_BYTES)
        };
        if limit == 0 {
            break;
        }
        match reader.by_ref().take(limit as u64).read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                let truncated = read == limit && !buf.ends_with(b"\n");
                line_no += 1;
                if line_no < start_line {
                    skipped_bytes += read;
                    if skipped_bytes >= MAX_SKIP_BYTES || truncated {
                        break;
                    }
                    continue;
                }
                collected_bytes += read;
                let text = String::from_utf8_lossy(&buf);
                let clean = text.trim_end_matches(['\r', '\n']);
                let suffix = if truncated { "…" } else { "" };
                lines.push(Line::from(format!("{line_no:>4} │ {clean}{suffix}")));
                if collected_bytes >= MAX_PREVIEW_BYTES || truncated {
                    break;
                }
            }
        }
    }
    lines
}

fn preview_dir(path: &Path) -> Vec<Line<'static>> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return vec![Line::from(format!(
            "Cannot read directory {}",
            path.display()
        ))];
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut total = 0usize;
    for entry in entries.flatten() {
        total += 1;
        if total > 1000 {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            dirs.push(format!("📁 {name}/"));
        } else {
            files.push(format!("📄 {name}"));
        }
    }
    dirs.sort();
    files.sort();
    dirs.extend(files);
    if dirs.is_empty() {
        return vec![Line::from("(empty directory)")];
    }
    let truncated = total.saturating_sub(MAX_PREVIEW_LINES);
    let mut out: Vec<Line<'static>> = dirs
        .into_iter()
        .take(MAX_PREVIEW_LINES)
        .map(Line::from)
        .collect();
    if truncated > 0 {
        out.push(Line::from(format!("… ({truncated} more)")));
    }
    out
}

fn run_git_preview(git_root: &Path, args: &[&str]) -> Vec<Line<'static>> {
    let Some(out) = run_command_with_timeout(
        Command::new("git").args(args).current_dir(git_root),
        SUBPROCESS_TIMEOUT,
        MAX_PREVIEW_BYTES,
    ) else {
        return Vec::new();
    };
    if out.stdout.is_empty() && !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    ansi::parse_ansi_lines(&text)
        .into_iter()
        .take(MAX_PREVIEW_LINES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_file_fallback_centers_on_highlight_line_and_handles_dirs() {
        let dir = std::env::temp_dir().join(format!("herdr-preview-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join("sample.txt");
        let mut content = String::new();
        for i in 1..=200 {
            use std::fmt::Write;
            let _ = writeln!(content, "row {i}");
        }
        std::fs::write(&file_path, content).unwrap();

        // Pure-Rust fallback (`use_bat = false`) must jump to start = 150 - 25 = 125.
        let lines = preview_file(&file_path, Some(150), false);
        assert_ne!(lines.as_slice(), []);
        assert_eq!(lines[0].to_string(), " 125 │ row 125");
        assert_eq!(lines[25].to_string(), " 150 │ row 150");

        // Passing a directory to preview_file falls back to preview_dir instead of EISDIR error.
        let dir_lines = preview_file(&dir, None, false);
        assert!(
            dir_lines
                .iter()
                .any(|l| l.to_string().contains("sample.txt"))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn preview_file_rejects_fifo_without_blocking() {
        let dir =
            std::env::temp_dir().join(format!("herdr-preview-fifo-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("test.pipe");
        let status = Command::new("mkfifo").arg(&fifo).status().unwrap();
        assert!(status.success());

        let lines = preview_file(&fifo, None, true);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].to_string().contains("Not a regular file"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_file_bounds_huge_single_line() {
        let dir =
            std::env::temp_dir().join(format!("herdr-preview-huge-line-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("huge.txt");
        let content = "x".repeat(MAX_PREVIEW_LINE_BYTES * 3);
        std::fs::write(&file_path, content).unwrap();

        let lines = preview_file(&file_path, None, false);
        assert_eq!(lines.len(), 1);
        let rendered = lines[0].to_string();
        assert!(rendered.ends_with('…'));
        assert!(rendered.len() <= MAX_PREVIEW_LINE_BYTES + 32);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_command_with_timeout_kills_slow_process() {
        let start = Instant::now();
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 5"]);
        let out = run_command_with_timeout(&mut cmd, Duration::from_millis(120), 1024);
        assert!(out.is_none());
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}

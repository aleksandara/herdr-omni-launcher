//! Live ANSI-styled preview content generator for the right-hand preview pane.

use crate::ansi;
use crate::model::{AppContext, ItemPayload, LauncherItem};
use ratatui::text::Line;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::Command;

const MAX_PREVIEW_LINES: usize = 120;
const MAX_PREVIEW_BYTES: usize = 32 * 1024;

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
            lines: command
                .lines()
                .map(|l| Line::from(l.to_string()))
                .collect(),
            tail_to_bottom: false,
            highlight_line: None,
        },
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
            if let Ok(out) = Command::new("ps").args(["-p", pid, "-o", "pid,ppid,user,%cpu,%mem,etime,command"]).output()
                && out.status.success()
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
        ItemPayload::Pane { pane_id, cwd, .. } => {
            let mut lines = match ctx.client.pane_read(pane_id, 80) {
                Ok(text) if !text.trim().is_empty() => {
                    let mut parsed = ansi::parse_ansi_lines(&text);
                    while parsed
                        .last()
                        .is_some_and(|l| l.to_string().trim().is_empty())
                    {
                        parsed.pop();
                    }
                    parsed
                }
                _ => vec![
                    Line::from(format!("Pane: {pane_id}")),
                    Line::from(format!("CWD:  {}", cwd.display())),
                    Line::default(),
                    Line::from("(No live output captured)"),
                ],
            };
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
            let mut lines = run_git_preview(
                git_root,
                &["diff", "--stat", "--color=always", name, "--"],
            );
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
            let mut stat_args = vec!["diff", "--stat", "--color=always"];
            stat_args.extend(expr_args.iter().copied());

            let out = Command::new("git")
                .args(&stat_args)
                .current_dir(git_root)
                .output();

            let lines = match out {
                Ok(o) if !o.status.success() => {
                    let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    if err.is_empty() {
                        vec![Line::from(format!("git diff failed for: {expr}"))]
                    } else {
                        err.lines().map(|l| Line::from(l.to_string())).collect()
                    }
                }
                Ok(o) => {
                    let mut out_lines =
                        ansi::parse_ansi_lines(&String::from_utf8_lossy(&o.stdout));
                    if !out_lines.is_empty() {
                        out_lines.push(Line::default());
                    }
                    let mut diff_args = vec!["diff", "--color=always"];
                    diff_args.extend(expr_args);
                    out_lines.extend(run_git_preview(git_root, &diff_args));
                    if out_lines.is_empty() {
                        vec![Line::from(format!("No differences for: {expr}"))]
                    } else {
                        out_lines
                    }
                }
                Err(e) => vec![Line::from(format!("Failed to run git: {e}"))],
            };

            PreviewContent {
                title: format!("hunk diff {expr}"),
                lines,
                tail_to_bottom: false,
                highlight_line: None,
            }
        }
    }
}

fn preview_file(
    path: &Path,
    highlight_line: Option<usize>,
    use_bat: bool,
) -> Vec<Line<'static>> {
    let Ok(mut file) = File::open(path) else {
        return vec![Line::from(format!("Cannot open {}", path.display()))];
    };
    let mut probe = vec![0_u8; 512];
    let Ok(n) = file.read(&mut probe) else {
        return vec![Line::from("Cannot read file")];
    };
    if probe[..n].contains(&0) {
        return vec![Line::from(format!("Binary file ({})", path.display()))];
    }

    let range = match highlight_line {
        Some(ln) => {
            let start = ln.saturating_sub(25).max(1);
            let end = ln + 60;
            format!("{start}:{end}")
        }
        None => ":120".to_string(),
    };
    let bat_args = vec![
        "--style=numbers".to_string(),
        "--color=always".to_string(),
        "--paging=never".to_string(),
        "--line-range".to_string(),
        range,
    ];

    if use_bat
        && let Ok(out) = Command::new("bat")
        .args(&bat_args)
        .arg(path)
        .env(
            "BAT_THEME",
            std::env::var("BAT_THEME").unwrap_or_else(|_| "base16-256".to_string()),
        )
        .output()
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
    let reader = BufReader::new(file.take(MAX_PREVIEW_BYTES as u64));
    reader
        .lines()
        .take(MAX_PREVIEW_LINES)
        .enumerate()
        .filter_map(|(idx, res)| {
            res.ok()
                .map(|line| Line::from(format!("{:>4} │ {line}", idx + 1)))
        })
        .collect()
}

fn preview_dir(path: &Path) -> Vec<Line<'static>> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return vec![Line::from(format!("Cannot read directory {}", path.display()))];
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in entries.flatten().take(120) {
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            dirs.push(Line::from(format!("📁 {name}/")));
        } else {
            files.push(Line::from(format!("📄 {name}")));
        }
    }
    dirs.sort_by_key(std::string::ToString::to_string);
    files.sort_by_key(std::string::ToString::to_string);
    dirs.extend(files);
    if dirs.is_empty() {
        vec![Line::from("(empty directory)")]
    } else {
        dirs
    }
}

fn run_git_preview(git_root: &Path, args: &[&str]) -> Vec<Line<'static>> {
    let Ok(out) = Command::new("git")
        .args(args)
        .current_dir(git_root)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    ansi::parse_ansi_lines(&text)
        .into_iter()
        .take(MAX_PREVIEW_LINES)
        .collect()
}

//! Live preview content generator for the right-hand preview pane.

use crate::model::{AppContext, ItemPayload, LauncherItem};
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
    pub lines: Vec<String>,
}

/// Generate preview content for `item`.
#[must_use]
pub fn load_preview(ctx: &AppContext, item: &LauncherItem) -> PreviewContent {
    match &item.payload {
        ItemPayload::File { path, display_path } => PreviewContent {
            title: display_path.clone(),
            lines: preview_file(path),
        },
        ItemPayload::Dir { path, display_path } | ItemPayload::GitWorktree { path, branch: display_path } => {
            PreviewContent {
                title: display_path.clone(),
                lines: preview_dir(path),
            }
        }
        ItemPayload::Pane { pane_id, cwd, .. } => {
            let mut lines = match ctx.client.pane_read(pane_id, 60) {
                Ok(text) if !text.trim().is_empty() => {
                    text.lines().map(strip_ansi).collect::<Vec<_>>()
                }
                _ => vec![
                    format!("Pane: {pane_id}"),
                    format!("CWD:  {}", cwd.display()),
                    String::new(),
                    "(No live output captured)".to_string(),
                ],
            };
            if lines.len() > MAX_PREVIEW_LINES {
                let start = lines.len() - MAX_PREVIEW_LINES;
                lines = lines.split_off(start);
            }
            PreviewContent {
                title: format!("{} ({pane_id})", item.title),
                lines,
            }
        }
        ItemPayload::Workspace { workspace_id, cwd } => {
            let mut lines = vec![
                format!("Workspace: {} ({workspace_id})", item.title),
                format!("Directory: {}", cwd.display()),
            ];
            if !item.meta.is_empty() {
                lines.push(format!("Branch:    {}", item.meta));
            }
            lines.push(String::new());
            lines.extend(preview_dir(cwd));
            PreviewContent {
                title: item.title.clone(),
                lines,
            }
        }
        ItemPayload::Tab {
            tab_id,
            workspace_id,
            cwd,
        } => {
            let mut lines = vec![
                format!("Tab:       {} ({tab_id})", item.title),
                format!("Workspace: {workspace_id}"),
            ];
            if let Some(dir) = cwd {
                lines.push(format!("Directory: {}", dir.display()));
            }
            PreviewContent {
                title: item.title.clone(),
                lines,
            }
        }
        ItemPayload::Command {
            action_name,
            shell_command,
            plugin_action,
            herdr_subcommand,
            description,
        } => {
            let mut lines = vec![
                format!("Command:  {action_name}"),
                format!("Type:     {}", item.meta),
            ];
            if let Some(sc) = &item.shortcut {
                lines.push(format!("Keybind:  {sc}"));
            }
            if let Some(cmd) = shell_command {
                lines.push(format!("Shell:    {cmd}"));
            }
            if let Some((p, a)) = plugin_action {
                lines.push(format!("Plugin:   {p}.{a}"));
            }
            if let Some(args) = herdr_subcommand {
                lines.push(format!("Herdr:    herdr {}", args.join(" ")));
            }
            if !description.is_empty() {
                lines.push(String::new());
                lines.push(description.clone());
            }
            PreviewContent {
                title: action_name.clone(),
                lines,
            }
        }
        ItemPayload::GitFile {
            path,
            rel_path,
            status_code,
            git_root,
        } => {
            let diff = run_git_preview(git_root, &["diff", "--", rel_path]);
            let lines = if !diff.is_empty() {
                diff
            } else if status_code == "??" {
                preview_file(path)
            } else {
                run_git_preview(git_root, &["diff", "--cached", "--", rel_path])
            };
            PreviewContent {
                title: format!("{rel_path} [{status_code}]"),
                lines: if lines.is_empty() {
                    preview_file(path)
                } else {
                    lines
                },
            }
        }
        ItemPayload::GitBranch { name, git_root, .. } => PreviewContent {
            title: format!("Branch: {name}"),
            lines: run_git_preview(git_root, &["log", "-n", "20", "--oneline", name]),
        },
        ItemPayload::GitCommit {
            hash,
            summary,
            git_root,
        } => PreviewContent {
            title: format!("{hash} · {summary}"),
            lines: run_git_preview(git_root, &["show", "--stat", hash]),
        },
    }
}

fn preview_file(path: &Path) -> Vec<String> {
    let Ok(mut file) = File::open(path) else {
        return vec![format!("Cannot open {}", path.display())];
    };
    let mut probe = vec![0_u8; 512];
    let Ok(n) = file.read(&mut probe) else {
        return vec!["Cannot read file".to_string()];
    };
    if probe[..n].contains(&0) {
        return vec![format!("Binary file ({})", path.display())];
    }

    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let reader = BufReader::new(file.take(MAX_PREVIEW_BYTES as u64));
    reader
        .lines()
        .take(MAX_PREVIEW_LINES)
        .enumerate()
        .filter_map(|(idx, res)| res.ok().map(|line| format!("{:>4} │ {line}", idx + 1)))
        .collect()
}

fn preview_dir(path: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return vec![format!("Cannot read directory {}", path.display())];
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in entries.flatten().take(120) {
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
        vec!["(empty directory)".to_string()]
    } else {
        dirs
    }
}

fn run_git_preview(git_root: &Path, args: &[&str]) -> Vec<String> {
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
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .take(MAX_PREVIEW_LINES)
        .map(str::to_string)
        .collect()
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                let _ = chars.next();
                for nc in chars.by_ref() {
                    if ('@'..='~').contains(&nc) {
                        break;
                    }
                }
            }
            continue;
        }
        if c >= ' ' || c == '\t' {
            out.push(c);
        }
    }
    out
}

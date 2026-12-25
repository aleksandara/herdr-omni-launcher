//! Shell escaping, custom placeholder expansion, editor command formatting, and clipboard helpers.

use crate::model::{AppContext, ItemPayload, LauncherItem};
use std::path::Path;
use std::process::{Command, Stdio};

pub(super) fn render_custom_command(
    ctx: &AppContext,
    item: &LauncherItem,
    template: &str,
    dir: &Path,
) -> String {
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

pub(super) fn paste_string_for_item(ctx: &AppContext, item: &LauncherItem) -> Option<String> {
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

pub(super) fn file_or_dir_path(item: &LauncherItem) -> Option<std::path::PathBuf> {
    match &item.payload {
        ItemPayload::File { path, .. }
        | ItemPayload::Dir { path, .. }
        | ItemPayload::Project { path, .. }
        | ItemPayload::GitFile { path, .. }
        | ItemPayload::GitWorktree { path, .. }
        | ItemPayload::SearchMatch { path, .. } => Some(path.clone()),
        _ => None,
    }
}

pub(super) fn dir_path(item: &LauncherItem, fallback: &Path) -> Option<std::path::PathBuf> {
    match &item.payload {
        ItemPayload::Dir { path, .. }
        | ItemPayload::Project { path, .. }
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

pub(super) fn git_root_of(item: &LauncherItem, fallback: &Path) -> std::path::PathBuf {
    match &item.payload {
        ItemPayload::GitFile { git_root, .. }
        | ItemPayload::GitBranch { git_root, .. }
        | ItemPayload::GitCommit { git_root, .. }
        | ItemPayload::GitStash { git_root, .. }
        | ItemPayload::GitDiffExpr { git_root, .. }
        | ItemPayload::GitHubPr { git_root, .. }
        | ItemPayload::GitHubIssue { git_root, .. } => git_root.clone(),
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

pub(crate) fn shell_escape(s: &str) -> String {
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

pub(super) fn expand_env_vars(s: &str) -> String {
    let Some(home) = std::env::var_os("HOME") else {
        return s.to_string();
    };
    expand_home_var(s, &home.to_string_lossy())
}

pub(super) fn expand_home_var(s: &str, home: &str) -> String {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum QuoteState {
        None,
        Single,
        Double,
    }

    let mut out = String::with_capacity(s.len());
    let mut quote = QuoteState::None;
    let mut i = 0;

    while i < s.len() {
        let rest = &s[i..];
        let ch = rest.chars().next().unwrap_or_default();

        match quote {
            QuoteState::Single => {
                out.push(ch);
                i += ch.len_utf8();
                if ch == '\'' {
                    quote = QuoteState::None;
                }
            }
            QuoteState::Double => {
                if ch == '\\' {
                    out.push(ch);
                    i += 1;
                    if let Some(next) = s[i..].chars().next() {
                        out.push(next);
                        i += next.len_utf8();
                    }
                    continue;
                }
                if ch == '"' {
                    out.push(ch);
                    i += 1;
                    quote = QuoteState::None;
                    continue;
                }
                if ch == '$'
                    && let Some(consumed) = match_home_var(rest)
                {
                    out.push_str(&escape_double_quoted(home));
                    i += consumed;
                    continue;
                }
                out.push(ch);
                i += ch.len_utf8();
            }
            QuoteState::None => {
                if ch == '\\' {
                    out.push(ch);
                    i += 1;
                    if let Some(next) = s[i..].chars().next() {
                        out.push(next);
                        i += next.len_utf8();
                    }
                    continue;
                }
                if ch == '\'' {
                    out.push(ch);
                    i += 1;
                    quote = QuoteState::Single;
                    continue;
                }
                if ch == '"' {
                    out.push(ch);
                    i += 1;
                    quote = QuoteState::Double;
                    continue;
                }
                if ch == '$'
                    && let Some(consumed) = match_home_var(rest)
                {
                    out.push_str(&shell_escape(home));
                    i += consumed;
                    continue;
                }
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

fn match_home_var(s: &str) -> Option<usize> {
    if s.starts_with("${HOME}") {
        return Some(7);
    }
    if s.starts_with("$HOME") {
        let next = s.as_bytes().get(5).copied();
        let is_ident = next.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !is_ident {
            return Some(5);
        }
    }
    None
}

fn escape_double_quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '\\' | '"' | '$' | '`') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub(crate) fn copy_to_clipboard(text: &str) {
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

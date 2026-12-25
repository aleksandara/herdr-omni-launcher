//! Live full-text code search provider using ripgrep (`rg --vimgrep`).

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

const MAX_MATCHES: usize = 300;
const MAX_NATIVE_GREP_FILE_BYTES: u64 = 256 * 1024;

/// Parse optional `-- <glob>` or `-g <glob>` file filter from a search query.
#[must_use]
pub fn parse_search_query(raw: &str) -> (&str, Option<&str>) {
    if let Some((pattern, glob)) = raw.split_once(" -- ") {
        let g = glob.trim();
        return (pattern.trim(), (!g.is_empty()).then_some(g));
    }
    if let Some((pattern, glob)) = raw.split_once(" -g ") {
        let g = glob.trim();
        return (pattern.trim(), (!g.is_empty()).then_some(g));
    }
    (raw.trim(), None)
}

/// Run `rg --vimgrep --smart-case` (or pure-Rust fallback) for `query` in `ctx.cwd` (or `ctx.git_root`).
/// When `query` begins with `%`, searches live Herdr pane scrollback outputs instead.
#[must_use]
pub fn load_search(ctx: &AppContext, query: &str) -> Vec<LauncherItem> {
    let trimmed = query.trim_start();
    if let Some(pane_query) = trimmed.strip_prefix('%') {
        return search_pane_outputs(ctx, pane_query.trim());
    }
    if !ctx.config.features.ripgrep_search {
        return Vec::new();
    }
    let (pattern, glob_opt) = parse_search_query(query);
    if pattern.len() < 2 {
        return Vec::new();
    }
    let root = ctx.git_root.as_deref().unwrap_or(&ctx.cwd);
    let grep = ctx.tools.grep.as_str();
    if grep != "native" {
        let mut args = vec![
            "--no-heading",
            "--line-number",
            "--with-filename",
            "--null",
            "--smart-case",
            "--max-count",
            "8",
        ];
        if let Some(g) = glob_opt {
            args.push("-g");
            args.push(g);
        }
        args.push("--");
        args.push(pattern);
        if let Ok(mut child) = Command::new(grep)
            .args(&args)
            .current_dir(root)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            let mut items = Vec::new();
            let mut seen: HashSet<(String, usize)> = HashSet::new();
            if let Some(stdout) = child.stdout.take() {
                let mut reader = BufReader::new(stdout);
                let mut line_buf = Vec::new();
                while items.len() < MAX_MATCHES {
                    line_buf.clear();
                    match reader.read_until(b'\n', &mut line_buf) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            let line = String::from_utf8_lossy(&line_buf);
                            let line = line.trim_end_matches(['\r', '\n']);
                            if let Some(item) = parse_match_line(root, line, &mut seen) {
                                items.push(item);
                            }
                        }
                    }
                }
            }
            if items.len() >= MAX_MATCHES {
                let _ = child.kill();
                let _ = child.wait();
                return items;
            }
            let status = child.wait().ok();
            // Exit code 0 (matches) and 1 (no matches) are authoritative; do not fall back.
            if !items.is_empty() || status.is_some_and(|s| matches!(s.code(), Some(0 | 1))) {
                return items;
            }
        }
    }
    native_grep(root, pattern, glob_opt)
}

/// Pure-Rust recursive case-insensitive search fallback when `rg` is disabled or unavailable.
#[must_use]
pub fn native_grep(base_dir: &Path, query: &str, glob_opt: Option<&str>) -> Vec<LauncherItem> {
    use std::io::Read;
    let needle = query.to_ascii_lowercase();
    let mut items = Vec::new();
    let mut stack = vec![base_dir.to_path_buf()];
    let mut buf = Vec::with_capacity(64 * 1024);

    while let Some(dir) = stack.pop() {
        if items.len() >= MAX_MATCHES {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if items.len() >= MAX_MATCHES {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(name.as_str(), ".git" | "target" | "node_modules") {
                continue;
            }
            let path = entry.path();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() {
                stack.push(path);
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            if let Some(g) = glob_opt {
                let pat = g.trim_start_matches('*');
                if !pat.is_empty() && !name.ends_with(pat) {
                    continue;
                }
            }
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() > MAX_NATIVE_GREP_FILE_BYTES {
                continue;
            }
            let Ok(mut file) = std::fs::File::open(&path) else {
                continue;
            };
            if !file.metadata().is_ok_and(|m| m.is_file()) {
                continue;
            }
            buf.clear();
            if file
                .by_ref()
                .take(MAX_NATIVE_GREP_FILE_BYTES + 1)
                .read_to_end(&mut buf)
                .is_err()
                || buf.len() as u64 > MAX_NATIVE_GREP_FILE_BYTES
                || buf[..buf.len().min(512)].contains(&0)
            {
                continue;
            }
            let text = String::from_utf8_lossy(&buf);
            let rel = path
                .strip_prefix(base_dir)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or(name);
            for (idx, line) in text.lines().enumerate() {
                if line.to_ascii_lowercase().contains(&needle) {
                    let line_num = idx + 1;
                    let snippet = line.trim();
                    items.push(LauncherItem {
                        id: format!("rg:{rel}:{line_num}"),
                        kind: ItemKind::SearchMatch,
                        title: format!("{rel}:{line_num}"),
                        subtitle: snippet.to_string(),
                        meta: format!("L{line_num}"),
                        shortcut: None,
                        indent: 0,
                        tree_key: None,
                        parent_keys: Vec::new(),
                        has_children: false,
                        is_focused: false,
                        status_glyph: None,
                        status_tone: StatusTone::Normal,
                        icon: "🔎".to_string(),
                        icon_color: None,
                        search_extra: snippet.to_string(),
                        score_boost: 0,
                        payload: ItemPayload::SearchMatch {
                            path: path.clone(),
                            rel_path: rel.clone(),
                            line_num,
                        },
                    });
                    if items.len() >= MAX_MATCHES {
                        break;
                    }
                }
            }
        }
    }
    items
}

fn parse_match_line(
    base_dir: &Path,
    line: &str,
    seen: &mut HashSet<(String, usize)>,
) -> Option<LauncherItem> {
    let (rel_path, line_str, snippet) = if let Some((path, rest)) = line.split_once('\0') {
        let (ln, text) = rest.split_once(':')?;
        (path, ln, text)
    } else {
        let mut parts = line.splitn(4, ':');
        let path = parts.next()?;
        let ln = parts.next()?;
        let _col = parts.next()?;
        let text = parts.next()?;
        (path, ln, text)
    };
    let line_num = line_str.parse::<usize>().ok()?;
    if !seen.insert((rel_path.to_string(), line_num)) {
        return None;
    }
    let trimmed_snippet = snippet.trim();
    let full_path = base_dir.join(rel_path);

    Some(LauncherItem {
        id: format!("rg:{rel_path}:{line_num}"),
        kind: ItemKind::SearchMatch,
        title: format!("{rel_path}:{line_num}"),
        subtitle: trimmed_snippet.to_string(),
        meta: format!("L{line_num}"),
        shortcut: None,
        indent: 0,
        tree_key: None,
        parent_keys: Vec::new(),
        has_children: false,
        is_focused: false,
        status_glyph: None,
        status_tone: StatusTone::Normal,
        icon: "🔎".to_string(),
        icon_color: None,
        search_extra: trimmed_snippet.to_string(),
        score_boost: 0,
        payload: ItemPayload::SearchMatch {
            path: full_path,
            rel_path: rel_path.to_string(),
            line_num,
        },
    })
}

/// Parse `rg --null` (`file\0line:text`) or `rg --vimgrep` (`file:line:col:text`) lines into [`LauncherItem`]s.
#[cfg(test)]
#[must_use]
pub fn parse_vimgrep_output(base_dir: &Path, text: &str) -> Vec<LauncherItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for line in text.lines() {
        if items.len() >= MAX_MATCHES {
            break;
        }
        if let Some(item) = parse_match_line(base_dir, line, &mut seen) {
            items.push(item);
        }
    }
    items
}

fn search_pane_outputs(ctx: &AppContext, pattern: &str) -> Vec<LauncherItem> {
    let Ok(snap) = ctx.client.session_snapshot() else {
        return Vec::new();
    };
    let extract_only = pattern.is_empty()
        || pattern.eq_ignore_ascii_case("refs")
        || pattern.eq_ignore_ascii_case("urls");
    if !extract_only && pattern.len() < 2 {
        return Vec::new();
    }
    let needle = pattern.to_ascii_lowercase();
    let mut items = Vec::new();
    let mut seen_panes: HashSet<String> = HashSet::new();
    let all_panes = snap
        .panes
        .iter()
        .chain(snap.agents.iter())
        .chain(snap.tabs.iter().flat_map(|t| t.panes.iter()))
        .chain(
            snap.workspaces
                .iter()
                .flat_map(|w| w.tabs.iter().flat_map(|t| t.panes.iter())),
        );
    for agent in all_panes {
        if items.len() >= MAX_MATCHES {
            break;
        }
        if agent.pane_id.is_empty() || !seen_panes.insert(agent.pane_id.clone()) {
            continue;
        }
        let Ok(raw) = ctx.client.pane_read(&agent.pane_id, 400) else {
            continue;
        };
        let label = if !agent.title.is_empty() {
            agent.title.clone()
        } else if !agent.name.is_empty() {
            agent.name.clone()
        } else if !agent.label.is_empty() {
            agent.label.clone()
        } else {
            agent.pane_id.clone()
        };
        let cwd = if agent.cwd.is_empty() {
            ctx.cwd.clone()
        } else {
            std::path::PathBuf::from(&agent.cwd)
        };
        if extract_only {
            extract_pane_references(&agent.pane_id, &cwd, &raw, &mut items);
        } else {
            parse_pane_output_matches(
                &agent.pane_id,
                &agent.workspace_id,
                &cwd,
                &label,
                &raw,
                &needle,
                &mut items,
            );
        }
    }
    items
}

/// Extract clickable `file:line` references (compiler errors, stack traces) and URLs from pane scrollback.
pub fn extract_pane_references(
    pane_id: &str,
    base_dir: &Path,
    output: &str,
    out: &mut Vec<LauncherItem>,
) {
    let mut seen: HashSet<String> = HashSet::new();
    let clean_lines = crate::ansi::parse_ansi_lines(output);
    for line in &clean_lines {
        if out.len() >= MAX_MATCHES {
            break;
        }
        let text = line.to_string();
        for tok in text.split_whitespace() {
            let clean_tok = tok.trim_matches(|c: char| {
                matches!(
                    c,
                    '(' | ')' | '[' | ']' | '<' | '>' | '\'' | '"' | ',' | ';'
                )
            });
            if clean_tok.starts_with("https://") || clean_tok.starts_with("http://") {
                if seen.insert(clean_tok.to_string()) {
                    out.push(LauncherItem {
                        id: format!("pane_url:{pane_id}:{clean_tok}"),
                        kind: ItemKind::Command,
                        title: clean_tok.to_string(),
                        subtitle: format!("URL from {pane_id}"),
                        meta: "url".to_string(),
                        shortcut: None,
                        indent: 0,
                        tree_key: None,
                        parent_keys: Vec::new(),
                        has_children: false,
                        is_focused: false,
                        status_glyph: None,
                        status_tone: StatusTone::Accent,
                        icon: "🔗".to_string(),
                        icon_color: None,
                        search_extra: format!("url {pane_id} {clean_tok}"),
                        score_boost: 10,
                        payload: ItemPayload::Command {
                            action_name: format!("open-url:{clean_tok}"),
                            command_type: "shell".to_string(),
                            shell_command: Some(format!(
                                "{} '{}'",
                                if cfg!(target_os = "macos") {
                                    "open"
                                } else {
                                    "xdg-open"
                                },
                                clean_tok.replace('\'', "'\\''")
                            )),
                            plugin_action: None,
                            herdr_subcommand: None,
                            description: format!("Open {clean_tok} extracted from {pane_id}"),
                        },
                    });
                }
                continue;
            }
            // Match `path/file.ext:line` or `path/file.ext:line:col`
            let mut parts = clean_tok.split(':');
            let Some(path_part) = parts.next() else {
                continue;
            };
            let Some(line_part) = parts.next() else {
                continue;
            };
            if path_part.contains('.')
                && !path_part.starts_with('.')
                && let Ok(line_num) = line_part.parse::<usize>()
                && line_num > 0
            {
                let key = format!("{path_part}:{line_num}");
                if seen.insert(key.clone()) {
                    let full = if Path::new(path_part).is_absolute() {
                        std::path::PathBuf::from(path_part)
                    } else {
                        base_dir.join(path_part)
                    };
                    out.push(LauncherItem {
                        id: format!("pane_ref:{pane_id}:{key}"),
                        kind: ItemKind::SearchMatch,
                        title: key.clone(),
                        subtitle: format!("ref from {pane_id} · {}", text.trim()),
                        meta: format!("L{line_num}"),
                        shortcut: None,
                        indent: 0,
                        tree_key: None,
                        parent_keys: Vec::new(),
                        has_children: false,
                        is_focused: false,
                        status_glyph: None,
                        status_tone: StatusTone::Working,
                        icon: "📍".to_string(),
                        icon_color: None,
                        search_extra: format!("ref {pane_id} {key} {}", text.trim()),
                        score_boost: 15,
                        payload: ItemPayload::SearchMatch {
                            path: full,
                            rel_path: path_part.to_string(),
                            line_num,
                        },
                    });
                }
            }
        }
    }
}

pub fn parse_pane_output_matches(
    pane_id: &str,
    workspace_id: &str,
    cwd: &Path,
    label: &str,
    output: &str,
    needle: &str,
    out: &mut Vec<LauncherItem>,
) {
    let clean_lines = crate::ansi::parse_ansi_lines(output);
    for (idx, line) in clean_lines.iter().enumerate() {
        if out.len() >= MAX_MATCHES {
            break;
        }
        let line_str = line.to_string();
        let trimmed = line_str.trim();
        if trimmed.is_empty() || !trimmed.to_ascii_lowercase().contains(needle) {
            continue;
        }
        let line_num = idx + 1;
        out.push(LauncherItem {
            id: format!("pane_grep:{pane_id}:{line_num}"),
            kind: ItemKind::Pane,
            title: format!("[{pane_id}] {trimmed}"),
            subtitle: format!("{label} · L{line_num}"),
            meta: pane_id.to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Accent,
            icon: "◫".to_string(),
            icon_color: None,
            search_extra: format!("{pane_id} {label} {trimmed}"),
            score_boost: 0,
            payload: ItemPayload::Pane {
                pane_id: pane_id.to_string(),
                workspace_id: workspace_id.to_string(),
                cwd: cwd.to_path_buf(),
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vimgrep_output_lines() {
        let sample = "src/main.rs:12:5:fn main() -> Result<()> {\nsrc/main.rs:12:20:fn main() -> Result<()> {\nsrc/ui.rs:42:10:    let theme = state.theme;\n";
        let items = parse_vimgrep_output(Path::new("/repo"), sample);
        // Duplicate matches on line 12 are deduplicated.
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "src/main.rs:12");
        assert_eq!(items[0].subtitle, "fn main() -> Result<()> {");
        assert_eq!(items[1].meta, "L42");
    }

    #[test]
    fn parses_null_delimited_filenames_containing_colons() {
        let sample = "logs/2026-01-01T12:00:00.log\x0017:ERROR: something failed\n";
        let items = parse_vimgrep_output(Path::new("/repo"), sample);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "logs/2026-01-01T12:00:00.log:17");
        assert_eq!(items[0].subtitle, "ERROR: something failed");
        assert_eq!(items[0].meta, "L17");
    }

    #[test]
    fn native_grep_finds_matches_without_rg() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let items = native_grep(&root, "LauncherConfig", Some("*.rs"));
        assert!(!items.is_empty());
        assert_eq!(
            parse_search_query("Theme::load -- *.rs"),
            ("Theme::load", Some("*.rs"))
        );
    }

    #[test]
    fn searches_pane_scrollback_matches() {
        let mut out = Vec::new();
        parse_pane_output_matches(
            "w1:p2",
            "w1",
            Path::new("/repo"),
            "claude",
            "ok\n\x1b[31merror[E0308]: mismatched types\x1b[0m\ndone\n",
            "error",
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].title, "[w1:p2] error[E0308]: mismatched types");
        assert_eq!(out[0].subtitle, "claude · L2");
    }

    #[test]
    fn extracts_urls_and_file_line_refs_from_pane_output() {
        let mut out = Vec::new();
        let output = "error at src/main.rs:42:5\nSee https://herdr.dev/docs for details\n";
        extract_pane_references("w1:p1", Path::new("/repo"), output, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].title, "src/main.rs:42");
        assert_eq!(out[0].kind, ItemKind::SearchMatch);
        assert_eq!(out[1].title, "https://herdr.dev/docs");
    }

    #[cfg(unix)]
    #[test]
    fn native_grep_skips_symlinks_and_fifos() {
        let root =
            std::env::temp_dir().join(format!("herdr-native-grep-safety-{}", std::process::id()));
        let outside = std::env::temp_dir().join(format!(
            "herdr-native-grep-outside-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();

        let regular = root.join("regular.txt");
        std::fs::write(&regular, "find_me regular\n").unwrap();

        let outside_file = outside.join("target.txt");
        std::fs::write(&outside_file, "find_me symlink\n").unwrap();
        std::os::unix::fs::symlink(&outside_file, root.join("link.txt")).unwrap();

        let fifo = root.join("pipe.txt");
        let status = Command::new("mkfifo").arg(&fifo).status().unwrap();
        assert!(status.success());

        let items = native_grep(&root, "find_me", None);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "regular.txt:1");

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }
}

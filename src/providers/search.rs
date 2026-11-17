//! Live full-text code search provider using ripgrep (`rg --vimgrep`).

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::path::Path;
use std::process::Command;

const MAX_MATCHES: usize = 300;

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
    let grep = ctx.config.tools.grep.as_str();
    if grep != "native" {
        let mut args = vec!["--vimgrep", "--smart-case", "--max-count", "8"];
        if let Some(g) = glob_opt {
            args.push("-g");
            args.push(g);
        }
        args.push("--");
        args.push(pattern);
        if let Ok(out) = Command::new(grep).args(&args).current_dir(root).output()
            && (out.status.success() || !out.stdout.is_empty())
        {
            return parse_vimgrep_output(root, &String::from_utf8_lossy(&out.stdout));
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
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                stack.push(path);
                continue;
            }
            if let Some(g) = glob_opt {
                let pat = g.trim_start_matches('*');
                if !pat.is_empty() && !name.ends_with(pat) {
                    continue;
                }
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() > 256 * 1024 {
                continue;
            }
            let Ok(mut file) = std::fs::File::open(&path) else {
                continue;
            };
            buf.clear();
            if file.read_to_end(&mut buf).is_err() || buf[..buf.len().min(512)].contains(&0) {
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

/// Parse `rg --vimgrep` lines (`file:line:col:text`) into [`LauncherItem`]s.
#[must_use]
pub fn parse_vimgrep_output(base_dir: &Path, text: &str) -> Vec<LauncherItem> {
    let mut items = Vec::new();
    for line in text.lines() {
        if items.len() >= MAX_MATCHES {
            break;
        }
        let mut parts = line.splitn(4, ':');
        let Some(rel_path) = parts.next() else {
            continue;
        };
        let Some(line_str) = parts.next() else {
            continue;
        };
        let Some(_col_str) = parts.next() else {
            continue;
        };
        let Some(snippet) = parts.next() else {
            continue;
        };
        let Ok(line_num) = line_str.parse::<usize>() else {
            continue;
        };
        let trimmed_snippet = snippet.trim();
        let full_path = base_dir.join(rel_path);

        items.push(LauncherItem {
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
        });
    }
    items
}

fn search_pane_outputs(ctx: &AppContext, pattern: &str) -> Vec<LauncherItem> {
    if pattern.len() < 2 {
        return Vec::new();
    }
    let Ok(snap) = ctx.client.session_snapshot() else {
        return Vec::new();
    };
    let needle = pattern.to_ascii_lowercase();
    let mut items = Vec::new();
    for agent in snap.panes.iter().chain(snap.agents.iter()) {
        if items.len() >= MAX_MATCHES {
            break;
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
    items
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
        let sample = "src/main.rs:12:5:fn main() -> Result<()> {\nsrc/ui.rs:42:10:    let theme = state.theme;\n";
        let items = parse_vimgrep_output(Path::new("/repo"), sample);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "src/main.rs:12");
        assert_eq!(items[0].subtitle, "fn main() -> Result<()> {");
        assert_eq!(items[1].meta, "L42");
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
}

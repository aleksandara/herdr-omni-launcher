//! Live full-text code search provider using ripgrep (`rg --vimgrep`).

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::path::Path;
use std::process::Command;

const MAX_MATCHES: usize = 300;

/// Run `rg --vimgrep --smart-case` for `query` in `ctx.cwd` (or `ctx.git_root`).
#[must_use]
pub fn load_search(ctx: &AppContext, query: &str) -> Vec<LauncherItem> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Vec::new();
    }
    let root = ctx.git_root.as_deref().unwrap_or(&ctx.cwd);
    let Ok(out) = Command::new("rg")
        .args(["--vimgrep", "--smart-case", "--max-count", "8", "--", trimmed])
        .current_dir(root)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() && out.stdout.is_empty() {
        return Vec::new();
    }
    parse_vimgrep_output(root, &String::from_utf8_lossy(&out.stdout))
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
}

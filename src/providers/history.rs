//! Shell history provider (`~/.zsh_history`, `$HISTFILE`, `~/.bash_history`).

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::collections::HashSet;
use std::path::PathBuf;

const MAX_HISTORY_ITEMS: usize = 5_000;

/// Load deduplicated shell history in reverse-chronological order (most recent first).
#[must_use]
pub fn load_history(ctx: &AppContext) -> Vec<LauncherItem> {
    let candidates = [
        std::env::var_os("HISTFILE").map(PathBuf::from),
        Some(ctx.home_dir.join(".zsh_history")),
        Some(ctx.home_dir.join(".bash_history")),
    ];

    for path in candidates.into_iter().flatten() {
        if let Ok(bytes) = std::fs::read(&path) {
            return parse_shell_history(&bytes);
        }
    }
    Vec::new()
}

/// Parse zsh/bash history bytes into deduplicated [`LauncherItem`]s (most recent first).
#[must_use]
pub fn parse_shell_history(bytes: &[u8]) -> Vec<LauncherItem> {
    // zsh history can contain metafied/non-UTF-8 bytes; lossy conversion is safe.
    let text = String::from_utf8_lossy(bytes);
    let mut raw_cmds = Vec::new();
    let mut current = String::new();

    for line in text.lines() {
        let stripped = if let Some(rest) = line.strip_prefix(": ")
            && let Some((_, cmd)) = rest.split_once(';')
        {
            cmd
        } else {
            line
        };

        if let Some(cont) = stripped.strip_suffix('\\') {
            current.push_str(cont);
            current.push('\n');
        } else if !current.is_empty() {
            current.push_str(stripped);
            raw_cmds.push(std::mem::take(&mut current));
        } else {
            let trimmed = stripped.trim();
            if !trimmed.is_empty() {
                raw_cmds.push(trimmed.to_string());
            }
        }
    }
    if !current.trim().is_empty() {
        raw_cmds.push(current.trim().to_string());
    }

    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for cmd in raw_cmds.into_iter().rev() {
        let trimmed = cmd.trim();
        if trimmed.is_empty() || !seen.insert(trimmed.to_string()) {
            continue;
        }
        let first_line = trimmed.lines().next().unwrap_or(trimmed);
        items.push(LauncherItem {
            id: format!("hist:{trimmed}"),
            kind: ItemKind::HistoryCmd,
            title: first_line.to_string(),
            subtitle: if trimmed.contains('\n') {
                "multi-line".to_string()
            } else {
                String::new()
            },
            meta: "hist".to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Normal,
            icon: "🕘".to_string(),
            icon_color: None,
            search_extra: trimmed.to_string(),
            score_boost: 0,
            payload: ItemPayload::HistoryCmd {
                command: trimmed.to_string(),
            },
        });
        if items.len() >= MAX_HISTORY_ITEMS {
            break;
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_deduplicates_zsh_extended_history_newest_first() {
        let raw = b": 1700000001:0;git status\n: 1700000002:0;cargo test\n: 1700000003:0;git status\n";
        let items = parse_shell_history(raw);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "git status");
        assert_eq!(items[1].title, "cargo test");
    }
}

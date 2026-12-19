//! Shell history provider (`~/.zsh_history`, `$HISTFILE`, `~/.bash_history`).

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::collections::HashSet;
use std::path::PathBuf;

const MAX_HISTORY_ITEMS: usize = 5_000;

/// Load deduplicated shell history in reverse-chronological order (most recent first).
#[must_use]
pub fn load_history(ctx: &AppContext) -> Vec<LauncherItem> {
    let candidates = [
        std::env::var_os("HISTFILE")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from),
        Some(ctx.home_dir.join(".zsh_history")),
        Some(ctx.home_dir.join(".bash_history")),
    ];

    for path in candidates.into_iter().flatten() {
        if let Ok(bytes) = std::fs::read(&path)
            && !bytes.is_empty()
        {
            let is_zsh = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.contains("zsh"));
            return parse_shell_history_with_mode(&bytes, is_zsh);
        }
    }
    Vec::new()
}

/// Decode zsh metafication (`0x83` followed by `byte ^ 0x20`).
fn unmetafy_zsh(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x83 && i + 1 < bytes.len() {
            out.push(bytes[i + 1] ^ 0x20);
            i += 2;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

fn strip_zsh_timestamp(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(": ")?;
    let (meta, cmd) = rest.split_once(';')?;
    let (ts, dur) = meta.split_once(':')?;
    if !ts.is_empty()
        && ts.bytes().all(|b| b.is_ascii_digit())
        && !dur.is_empty()
        && dur.bytes().all(|b| b.is_ascii_digit())
    {
        Some(cmd)
    } else {
        None
    }
}

fn has_odd_trailing_backslashes(s: &str) -> bool {
    let count = s.bytes().rev().take_while(|&b| b == b'\\').count();
    count % 2 == 1
}

/// Parse zsh/bash history bytes into deduplicated [`LauncherItem`]s (most recent first).
#[cfg(test)]
#[must_use]
pub fn parse_shell_history(bytes: &[u8]) -> Vec<LauncherItem> {
    parse_shell_history_with_mode(bytes, true)
}

fn parse_shell_history_with_mode(bytes: &[u8], is_zsh: bool) -> Vec<LauncherItem> {
    let decoded_owned;
    let decoded = if is_zsh {
        decoded_owned = unmetafy_zsh(bytes);
        decoded_owned.as_slice()
    } else {
        bytes
    };
    let text = String::from_utf8_lossy(decoded);
    let mut raw_cmds = Vec::new();
    let mut current = String::new();

    for line in text.lines() {
        let stripped = if current.is_empty() {
            strip_zsh_timestamp(line).unwrap_or(line)
        } else {
            line
        };

        if has_odd_trailing_backslashes(stripped) {
            current.push_str(&stripped[..stripped.len() - 1]);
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
        let raw =
            b": 1700000001:0;git status\n: 1700000002:0;cargo test\n: 1700000003:0;git status\n";
        let items = parse_shell_history(raw);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "git status");
        assert_eq!(items[1].title, "cargo test");
    }

    #[test]
    fn unmetafies_zsh_and_handles_plain_colon_and_even_backslashes() {
        // Metafied UTF-8 for "é" (0xC3 0xA9; 0x83 escapes bytes in 0x80..=0x9F, e.g. 0x83 0xA0 -> 0x80).
        // "echo \u{0080}" metafied is b"echo \x83\xa0"
        let mut raw = Vec::new();
        raw.extend_from_slice(b": 1700000001:0;echo \\\\\n");
        raw.extend_from_slice(b": foo; echo bar\n");
        raw.extend_from_slice(b": 1700000002:0;echo caf\xc3\xa9 \x83\xa3\n");
        let items = parse_shell_history(&raw);
        assert_eq!(items.len(), 3);
        // Even trailing backslashes do not merge the next command.
        assert_eq!(items[2].title, "echo \\\\");
        // Plain POSIX `: foo; echo bar` is not stripped as a zsh timestamp.
        assert_eq!(items[1].title, ": foo; echo bar");
        // Metafied 0x83 0xA3 decodes to 0x83 (not dropped/corrupted as raw 0x83 + '£').
        assert!(items[0].title.starts_with("echo café "));
    }
}

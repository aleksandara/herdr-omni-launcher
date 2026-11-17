//! Agents & Workspaces indented tree provider (replicates `C-b g` layout).

use crate::herdr::{PaneInfo, Snapshot};
use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const AGENT_VENDORS: &[&str] = &[
    "claude",
    "codex",
    "opencode",
    "omp",
    "cline",
    "mastracode",
    "kimi",
    "kilo",
    "maki",
    "pi",
    "hermes",
    "cursor",
    "copilot",
    "deepseek",
    "gemini",
    "gpt",
    "qwen",
    "grok",
    "agy",
    "kiro",
    "amp",
    "devin",
    "qodercli",
    "glm",
];

/// Load the indented Workspace -> Tab -> Pane/Agent hierarchy from Herdr's live snapshot.
pub fn load_agents(ctx: &AppContext) -> Vec<LauncherItem> {
    let Ok(snap) = ctx.client.session_snapshot() else {
        return Vec::new();
    };
    build_tree(&snap)
}

#[must_use]
pub fn build_tree(snap: &Snapshot) -> Vec<LauncherItem> {
    let mut items = Vec::new();
    let has_icon_font = has_herdr_agent_font();

    for ws in &snap.workspaces {
        let ws_key = format!("ws:{}", ws.workspace_id);
        let ws_focused = ws.focused
            || snap
                .focused_workspace_id
                .as_deref()
                .is_some_and(|id| id == ws.workspace_id);
        let ws_branch = ws.branch_name().unwrap_or("").to_string();
        let ws_cwd = PathBuf::from(&ws.cwd);

        items.push(LauncherItem {
            id: ws_key.clone(),
            kind: ItemKind::Workspace,
            title: ws.display_name().to_string(),
            subtitle: shorten_home(&ws.cwd),
            meta: ws_branch.clone(),
            shortcut: None,
            indent: 0,
            tree_key: Some(ws_key.clone()),
            parent_keys: Vec::new(),
            has_children: !ws.tabs.is_empty(),
            is_focused: ws_focused,
            status_glyph: None,
            status_tone: if ws_focused {
                StatusTone::Accent
            } else {
                StatusTone::Normal
            },
            icon: "▣".to_string(),
            search_extra: format!("workspace {} {} {}", ws.workspace_id, ws.cwd, ws_branch),
            score_boost: if ws_focused { 10 } else { 0 },
            payload: ItemPayload::Workspace {
                workspace_id: ws.workspace_id.clone(),
                cwd: ws_cwd.clone(),
            },
        });

        for tab in &ws.tabs {
            let tab_key = format!("tab:{}", tab.tab_id);
            let tab_focused = tab.focused
                || snap
                    .focused_tab_id
                    .as_deref()
                    .is_some_and(|id| id == tab.tab_id);
            let tab_num = tab
                .number
                .or(tab.tab_number)
                .map(|n| format!("#{n}"))
                .unwrap_or_default();

            items.push(LauncherItem {
                id: tab_key.clone(),
                kind: ItemKind::Tab,
                title: tab.display_name(),
                subtitle: String::new(),
                meta: tab_num.clone(),
                shortcut: None,
                indent: 1,
                tree_key: Some(tab_key.clone()),
                parent_keys: vec![ws_key.clone()],
                has_children: !tab.panes.is_empty(),
                is_focused: tab_focused,
                status_glyph: None,
                status_tone: if tab_focused {
                    StatusTone::Accent
                } else {
                    StatusTone::Muted
                },
                icon: "▤".to_string(),
                search_extra: format!(
                    "tab {} {} {} {}",
                    tab.tab_id,
                    tab_num,
                    ws.display_name(),
                    ws_branch
                ),
                score_boost: 0,
                payload: ItemPayload::Tab {
                    tab_id: tab.tab_id.clone(),
                    workspace_id: ws.workspace_id.clone(),
                    cwd: Some(ws_cwd.clone()),
                },
            });

            for pane in &tab.panes {
                let pane_focused = pane.focused
                    || snap
                        .focused_pane_id
                        .as_deref()
                        .is_some_and(|id| id == pane.pane_id);
                let is_agent = pane.is_agent();
                let status = pane.agent_status.as_deref().unwrap_or("none");
                let (glyph, tone, status_word) = status_presentation(status);
                let icon = agent_icon(pane, has_icon_font);
                let age = format_pane_age(pane);
                let branch = pane
                    .branch_name()
                    .map_or_else(|| ws_branch.clone(), str::to_string);

                let mut meta_parts = Vec::new();
                if let Some(kind) = pane.agent_kind_str() {
                    meta_parts.push(kind.to_string());
                }
                if !status_word.is_empty() {
                    meta_parts.push(status_word.to_string());
                }
                if !age.is_empty() {
                    meta_parts.push(age);
                }

                let subtitle = if pane.cwd.is_empty() {
                    ws.display_name().to_string()
                } else {
                    shorten_home(&pane.cwd)
                };

                let status_boost = match status {
                    "blocked" => 80,
                    "done" => 60,
                    "working" => 40,
                    "idle" => 20,
                    _ => 0,
                };

                items.push(LauncherItem {
                    id: format!("pane:{}", pane.pane_id),
                    kind: if is_agent {
                        ItemKind::Agent
                    } else {
                        ItemKind::Pane
                    },
                    title: pane.display_title(),
                    subtitle,
                    meta: meta_parts.join(" · "),
                    shortcut: None,
                    indent: 2,
                    tree_key: None,
                    parent_keys: vec![ws_key.clone(), tab_key.clone()],
                    has_children: false,
                    is_focused: pane_focused,
                    status_glyph: glyph,
                    status_tone: tone,
                    icon,
                    search_extra: format!(
                        "{} {} {} {} {} {} {}",
                        pane.pane_id,
                        pane.agent_kind_str().unwrap_or(""),
                        pane.agent_name.as_deref().unwrap_or(""),
                        ws.display_name(),
                        tab.display_name(),
                        branch,
                        pane.cwd
                    ),
                    score_boost: status_boost,
                    payload: ItemPayload::Pane {
                        pane_id: pane.pane_id.clone(),
                        workspace_id: ws.workspace_id.clone(),
                        cwd: if pane.cwd.is_empty() {
                            ws_cwd.clone()
                        } else {
                            PathBuf::from(&pane.cwd)
                        },
                    },
                });
            }
        }
    }

    items
}

fn status_presentation(status: &str) -> (Option<&'static str>, StatusTone, &'static str) {
    match status {
        "blocked" => (Some("◉"), StatusTone::Blocked, "needs you"),
        "working" => (Some("◐"), StatusTone::Working, "working"),
        "done" => (Some("●"), StatusTone::Done, "done"),
        "idle" => (Some("✓"), StatusTone::Idle, "idle"),
        _ => (Some("·"), StatusTone::Muted, ""),
    }
}

fn agent_icon(pane: &PaneInfo, has_font: bool) -> String {
    if let Some(kind) = pane.agent_kind_str() {
        let lower = kind.to_ascii_lowercase();
        if has_font
            && let Some(idx) = AGENT_VENDORS.iter().position(|v| lower.contains(v))
            && let Some(ch) = char::from_u32(0xE1A0 + idx as u32)
        {
            return ch.to_string();
        }
        return match lower.as_str() {
            s if s.contains("claude") => "◆".to_string(),
            s if s.contains("codex") || s.contains("gpt") => "◈".to_string(),
            s if s.contains("gemini") || s.contains("agy") => "✦".to_string(),
            s if s.contains("opencode") => "◎".to_string(),
            _ => "◈".to_string(),
        };
    }
    "▸".to_string()
}

fn has_herdr_agent_font() -> bool {
    let Some(home) = std::env::var_os("HOME") else {
        return false;
    };
    let dirs = [
        PathBuf::from(&home).join("Library/Fonts"),
        PathBuf::from("/Library/Fonts"),
        PathBuf::from(&home).join(".local/share/fonts"),
    ];
    dirs.iter().any(|dir| {
        std::fs::read_dir(dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with("HerdrAgentIconsMax")
                    && std::path::Path::new(&name)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("ttf"))
            })
    })
}

fn format_pane_age(pane: &PaneInfo) -> String {
    let secs = if let Some(s) = pane.elapsed_secs {
        s
    } else if let Some(ms) = pane.started_at_unix_ms {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        now_ms.saturating_sub(ms) / 1000
    } else {
        return String::new();
    };

    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else if secs < 86400 {
        format!("{}h{:02}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}d{}h", secs / 86400, (secs % 86400) / 3600)
    }
}

fn shorten_home(path: &str) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home_s = home.to_string_lossy();
        if let Some(rest) = path.strip_prefix(home_s.as_ref()) {
            return if rest.is_empty() {
                "~".to_string()
            } else {
                format!("~{rest}")
            };
        }
    }
    path.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::herdr::{TabInfo, WorkspaceInfo};

    #[test]
    fn builds_indented_workspace_tab_pane_tree() {
        let snap = Snapshot {
            focused_workspace_id: Some("w1".into()),
            focused_tab_id: Some("w1:t1".into()),
            focused_pane_id: Some("w1:p1".into()),
            workspaces: vec![WorkspaceInfo {
                workspace_id: "w1".into(),
                label: "omni".into(),
                cwd: "/tmp/omni".into(),
                focused: true,
                tabs: vec![TabInfo {
                    tab_id: "w1:t1".into(),
                    workspace_id: "w1".into(),
                    label: "main".into(),
                    number: Some(1),
                    focused: true,
                    panes: vec![PaneInfo {
                        pane_id: "w1:p1".into(),
                        tab_id: "w1:t1".into(),
                        workspace_id: "w1".into(),
                        agent_kind: Some("claude".into()),
                        agent_status: Some("working".into()),
                        title: "Fixing tests".into(),
                        focused: true,
                        ..PaneInfo::default()
                    }],
                    ..TabInfo::default()
                }],
                ..WorkspaceInfo::default()
            }],
        };

        let items = build_tree(&snap);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].indent, 0);
        assert_eq!(items[0].kind, ItemKind::Workspace);
        assert_eq!(items[1].indent, 1);
        assert_eq!(items[1].kind, ItemKind::Tab);
        assert_eq!(items[2].indent, 2);
        assert_eq!(items[2].kind, ItemKind::Agent);
        assert_eq!(items[2].status_glyph, Some("◐"));
    }
}

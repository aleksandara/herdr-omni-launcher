//! Agents & Workspaces indented tree provider (replicates `C-b g` layout).

use crate::herdr::{PaneInfo, Snapshot, TabInfo};
use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::collections::HashMap;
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

/// Load the indented Workspace -> Tab -> Pane/Agent hierarchy from Herdr's live snapshot,
/// plus named Herdr sessions.
pub fn load_agents(ctx: &AppContext) -> Vec<LauncherItem> {
    std::thread::scope(|s| {
        let h_snap = s.spawn(|| match ctx.client.session_snapshot() {
            Ok(snap) => build_tree(&snap),
            Err(_) => Vec::new(),
        });
        let h_sess = s.spawn(|| {
            let mut v = Vec::new();
            load_named_sessions(ctx, &mut v);
            v
        });
        let mut items = h_snap.join().unwrap_or_default();
        items.extend(h_sess.join().unwrap_or_default());
        items
    })
}

fn load_named_sessions(ctx: &AppContext, items: &mut Vec<LauncherItem>) {
    let Ok(val) = ctx.client.cli_json(&["session", "list", "--json"]) else {
        return;
    };
    parse_herdr_sessions(&val, items);
}

pub fn parse_herdr_sessions(val: &serde_json::Value, items: &mut Vec<LauncherItem>) {
    let Some(arr) = val.get("sessions").and_then(|s| s.as_array()) else {
        return;
    };
    for s in arr {
        let Some(name) = s.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let running = s
            .get("running")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let is_default = s
            .get("default")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let state = if running { "running" } else { "stopped" };
        let badge = if is_default {
            format!("session · {state} · default")
        } else {
            format!("session · {state}")
        };
        items.push(LauncherItem {
            id: format!("session:{name}"),
            kind: ItemKind::Session,
            title: format!("Session: {name}"),
            subtitle: badge.clone(),
            meta: state.to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: Some(if running { "●" } else { "○" }),
            status_tone: if running {
                StatusTone::Done
            } else {
                StatusTone::Muted
            },
            icon: "▣".to_string(),
            icon_color: None,
            search_extra: format!("session {name} {state}"),
            score_boost: 0,
            payload: ItemPayload::Session {
                name: name.to_string(),
                running,
                is_default,
            },
        });
    }
}

#[must_use]
pub fn build_tree(snap: &Snapshot) -> Vec<LauncherItem> {
    let mut items = Vec::new();
    let has_icon_font = has_herdr_agent_font();

    // Index flat panes & agents by tab_id (deduped by pane_id, preferring `agents` metadata).
    let mut panes_by_tab: HashMap<String, Vec<PaneInfo>> = HashMap::new();
    let mut seen_panes: HashMap<(String, String), usize> = HashMap::new();
    for pane in snap.panes.iter().chain(snap.agents.iter()) {
        let key = (pane.tab_id.clone(), pane.pane_id.clone());
        let list = panes_by_tab.entry(pane.tab_id.clone()).or_default();
        if let Some(&idx) = seen_panes.get(&key) {
            list[idx] = pane.clone();
        } else {
            seen_panes.insert(key, list.len());
            list.push(pane.clone());
        }
    }

    // Index flat tabs by workspace_id.
    let mut tabs_by_ws: HashMap<String, Vec<TabInfo>> = HashMap::new();
    for tab in &snap.tabs {
        tabs_by_ws
            .entry(tab.workspace_id.clone())
            .or_default()
            .push(tab.clone());
    }

    for ws in &snap.workspaces {
        let ws_tabs: Vec<TabInfo> = if ws.tabs.is_empty() {
            tabs_by_ws.remove(&ws.workspace_id).unwrap_or_default()
        } else {
            ws.tabs.clone()
        };

        let inferred_cwd = if ws.cwd.is_empty() {
            ws_tabs
                .iter()
                .flat_map(|t| {
                    if t.panes.is_empty() {
                        panes_by_tab.get(&t.tab_id).cloned().unwrap_or_default()
                    } else {
                        t.panes.clone()
                    }
                })
                .find(|p| !p.cwd.is_empty())
                .map(|p| p.cwd)
                .unwrap_or_default()
        } else {
            ws.cwd.clone()
        };

        let ws_key = format!("ws:{}", ws.workspace_id);
        let ws_focused = ws.focused
            || snap
                .focused_workspace_id
                .as_deref()
                .is_some_and(|id| id == ws.workspace_id);
        let ws_branch = ws.branch_name().unwrap_or("").to_string();
        let ws_cwd = PathBuf::from(&inferred_cwd);

        items.push(LauncherItem {
            id: ws_key.clone(),
            kind: ItemKind::Workspace,
            title: ws.display_name().to_string(),
            subtitle: shorten_home(&inferred_cwd),
            meta: ws_branch.clone(),
            shortcut: None,
            indent: 0,
            tree_key: Some(ws_key.clone()),
            parent_keys: Vec::new(),
            has_children: !ws_tabs.is_empty(),
            is_focused: ws_focused,
            status_glyph: None,
            status_tone: if ws_focused {
                StatusTone::Accent
            } else {
                StatusTone::Normal
            },
            icon: "▣".to_string(),
            icon_color: None,
            search_extra: format!(
                "workspace {} {} {}",
                ws.workspace_id, inferred_cwd, ws_branch
            ),
            score_boost: if ws_focused { 10 } else { 0 },
            payload: ItemPayload::Workspace {
                workspace_id: ws.workspace_id.clone(),
                cwd: ws_cwd.clone(),
            },
        });

        for tab in &ws_tabs {
            let tab_panes: Vec<PaneInfo> = if tab.panes.is_empty() {
                panes_by_tab.get(&tab.tab_id).cloned().unwrap_or_default()
            } else {
                tab.panes.clone()
            };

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
                has_children: !tab_panes.is_empty(),
                is_focused: tab_focused,
                status_glyph: None,
                status_tone: if tab_focused {
                    StatusTone::Accent
                } else {
                    StatusTone::Muted
                },
                icon: "▤".to_string(),
                icon_color: None,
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

            for pane in &tab_panes {
                let pane_focused = pane.focused
                    || snap
                        .focused_pane_id
                        .as_deref()
                        .is_some_and(|id| id == pane.pane_id);
                let is_agent = pane.is_agent();
                let status = pane.agent_status.as_deref().unwrap_or("none");
                let (glyph, tone, status_word) = status_presentation(status);
                let icon = agent_icon(pane, has_icon_font);
                let icon_color = pane.agent_kind_str().and_then(vendor_rgb);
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
                let folder_name = std::path::Path::new(&pane.cwd)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let clean_title = clean_agent_title(&pane.display_title(), folder_name);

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
                    title: clean_title,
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
                    icon_color,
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
        if has_font {
            // Prefer exact match first, then longest substring match so "copilot" doesn't match "pi".
            let vendor_idx = AGENT_VENDORS.iter().position(|&v| lower == v).or_else(|| {
                AGENT_VENDORS
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| lower.contains(**v))
                    .max_by_key(|(_, v)| v.len())
                    .map(|(i, _)| i)
            });
            if let Some(idx) = vendor_idx
                && let Some(ch) = char::from_u32(0xE1A0 + idx as u32)
            {
                return ch.to_string();
            }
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

/// Vendor brand RGB colors matching `herdr-bar` + Antigravity.
#[must_use]
pub fn vendor_rgb(kind: &str) -> Option<(u8, u8, u8)> {
    let lower = kind.to_ascii_lowercase();
    if lower.contains("claude") {
        Some((217, 119, 87))
    } else if lower.contains("codex") || lower.contains("gpt") {
        Some((16, 163, 127))
    } else if lower.contains("agy") || lower.contains("antigravity") {
        Some((99, 102, 241))
    } else if lower.contains("gemini") {
        Some((66, 133, 244))
    } else if lower.contains("opencode") {
        Some((56, 189, 248))
    } else if lower.contains("cursor") {
        Some((167, 139, 250))
    } else {
        None
    }
}

/// Strip noisy agent terminal title prefixes/suffixes (`✳ `, `π - `, `OC | `, ` | folder`).
#[must_use]
pub fn clean_agent_title(raw: &str, folder: &str) -> String {
    let mut s = raw.trim();
    for prefix in ["✳ ", "π - ", "OC | ", "OmO - "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim();
        }
    }
    if let Some(rest) = s.strip_suffix(" - GitHub Copilot") {
        s = rest.trim();
    }
    if !folder.is_empty() {
        let pipe_suffix = format!(" | {folder}");
        if let Some(rest) = s.strip_suffix(&pipe_suffix) {
            s = rest.trim();
        }
        let dash_suffix = format!(" - {folder}");
        if let Some(rest) = s.strip_suffix(&dash_suffix) {
            s = rest.trim();
        }
    }
    if s.is_empty() {
        raw.trim().to_string()
    } else {
        s.to_string()
    }
}

fn has_herdr_agent_font() -> bool {
    static CACHED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHED.get_or_init(|| {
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

fn shorten_home_with(path: &str, home: &str) -> String {
    let home = home.trim_end_matches('/');
    if !home.is_empty()
        && let Some(rest) = path.strip_prefix(home)
        && (rest.is_empty() || rest.starts_with('/'))
    {
        return if rest.is_empty() {
            "~".to_string()
        } else {
            format!("~{rest}")
        };
    }
    path.to_string()
}

fn shorten_home(path: &str) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home_s = home.to_string_lossy();
        return shorten_home_with(path, home_s.as_ref());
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
            ..Snapshot::default()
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

    #[test]
    fn builds_tree_from_flat_herdr_snapshot() {
        let snap = Snapshot {
            workspaces: vec![WorkspaceInfo {
                workspace_id: "w1".into(),
                label: "herdr-omni".into(),
                ..WorkspaceInfo::default()
            }],
            tabs: vec![TabInfo {
                tab_id: "w1:t1".into(),
                workspace_id: "w1".into(),
                label: "1 · main".into(),
                number: Some(1),
                ..TabInfo::default()
            }],
            agents: vec![PaneInfo {
                pane_id: "w1:p1".into(),
                tab_id: "w1:t1".into(),
                workspace_id: "w1".into(),
                agent: Some("agy".into()),
                agent_status: Some("working".into()),
                cwd: "/tmp/herdr-omni".into(),
                label: "Launcher".into(),
                ..PaneInfo::default()
            }],
            ..Snapshot::default()
        };

        let items = build_tree(&snap);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].title, "herdr-omni");
        assert_eq!(items[1].title, "1 · main");
        assert_eq!(items[2].title, "Launcher");
        assert_eq!(items[2].status_glyph, Some("◐"));
    }

    #[test]
    fn cleans_agent_titles_and_assigns_vendor_colors() {
        assert_eq!(
            clean_agent_title("✳ Fixing bug | my-repo", "my-repo"),
            "Fixing bug"
        );
        assert_eq!(
            clean_agent_title("π - Refactor auth", "app"),
            "Refactor auth"
        );
        assert_eq!(
            clean_agent_title("Fix login - GitHub Copilot", "app"),
            "Fix login"
        );
        assert_eq!(vendor_rgb("claude"), Some((217, 119, 87)));
        assert_eq!(vendor_rgb("codex"), Some((16, 163, 127)));
        assert_eq!(vendor_rgb("agy"), Some((99, 102, 241)));
        assert_eq!(vendor_rgb("kimi"), None);
        assert_eq!(vendor_rgb("unknown-tool"), None);
    }

    #[test]
    fn plain_shell_with_unknown_status_is_pane_not_agent() {
        let snap = Snapshot {
            workspaces: vec![WorkspaceInfo {
                workspace_id: "w1".into(),
                label: "work".into(),
                ..WorkspaceInfo::default()
            }],
            tabs: vec![TabInfo {
                tab_id: "w1:t1".into(),
                workspace_id: "w1".into(),
                label: "shell".into(),
                ..TabInfo::default()
            }],
            panes: vec![PaneInfo {
                pane_id: "w1:p1".into(),
                tab_id: "w1:t1".into(),
                workspace_id: "w1".into(),
                agent_status: Some("unknown".into()),
                label: "zsh".into(),
                ..PaneInfo::default()
            }],
            ..Snapshot::default()
        };
        let items = build_tree(&snap);
        assert_eq!(items.len(), 3);
        assert_eq!(items[2].kind, ItemKind::Pane);
    }

    #[test]
    fn parses_herdr_sessions_json() {
        let val = serde_json::json!({
            "sessions": [
                {"name": "default", "running": true, "default": true},
                {"name": "work", "running": false, "default": false}
            ]
        });
        let mut items = Vec::new();
        parse_herdr_sessions(&val, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].kind, ItemKind::Session);
        assert_eq!(items[0].title, "Session: default");
        assert_eq!(items[1].meta, "stopped");
    }

    #[test]
    fn copilot_icon_does_not_match_pi_and_shorten_home_checks_boundary() {
        let copilot = PaneInfo {
            agent_kind: Some("copilot".into()),
            ..PaneInfo::default()
        };
        let pi = PaneInfo {
            agent_kind: Some("pi".into()),
            ..PaneInfo::default()
        };
        assert_ne!(agent_icon(&copilot, true), agent_icon(&pi, true));
        assert_eq!(
            shorten_home_with("/Users/alex/repo", "/Users/alex"),
            "~/repo"
        );
        assert_eq!(shorten_home_with("/Users/alex", "/Users/alex"), "~");
        assert_eq!(
            shorten_home_with("/Users/alexander/repo", "/Users/alex"),
            "/Users/alexander/repo"
        );
    }
}

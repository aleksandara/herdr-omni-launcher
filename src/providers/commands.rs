//! Commands & Actions provider.
//!
//! Replicates `pretty-which` discovery:
//! 1. Discovers all Herdr internal keybinding actions via `herdr --default-config`
//!    merged with user `[keys]` overrides from `~/.config/herdr/config.toml`
//! 2. User `[[keys.command]]` entries from `config.toml`
//! 3. Installed plugin actions (`herdr plugin action list --json`)
//! 4. Additional direct Herdr CLI helpers

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::process::Command;

const NON_ACTION_KEYS: &[&str] = &[
    "prefix",
    "key",
    "type",
    "command",
    "name",
    "args",
    "directory",
    "tabs",
    "workspaces",
    "agents",
    "description",
    "width",
    "height",
];

#[derive(Default, Deserialize)]
struct PartialConfig {
    #[serde(default)]
    keys: HashMap<String, toml::Value>,
}

#[derive(Default, Deserialize)]
struct UserCommand {
    key: Option<KeyValue>,
    r#type: Option<String>,
    command: Option<String>,
    description: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum KeyValue {
    One(String),
    Many(Vec<String>),
}

impl KeyValue {
    fn display(&self) -> String {
        match self {
            KeyValue::One(s) => s.clone(),
            KeyValue::Many(v) => v.join(", "),
        }
    }
}

/// Load all Herdr internal actions, user commands, and plugin actions in parallel.
#[must_use]
pub fn load_commands(ctx: &AppContext) -> Vec<LauncherItem> {
    std::thread::scope(|s| {
        let h_user = s.spawn(|| {
            let mut v = Vec::new();
            load_user_commands(&mut v);
            v
        });
        let h_plugin = s.spawn(|| {
            let mut v = Vec::new();
            load_plugin_actions(ctx, &mut v);
            v
        });
        let h_internal = s.spawn(|| {
            let mut v = Vec::new();
            load_herdr_internal_actions(&mut v);
            v
        });
        let h_ports = s.spawn(|| {
            let mut v = Vec::new();
            load_listening_ports(&mut v);
            v
        });

        let mut items = h_user.join().unwrap_or_default();
        items.extend(h_plugin.join().unwrap_or_default());
        items.extend(h_internal.join().unwrap_or_default());
        items.extend(h_ports.join().unwrap_or_default());
        items
    })
}

#[derive(Default, Deserialize)]
struct CmdSection {
    #[serde(default)]
    keys: CmdKeys,
}

#[derive(Default, Deserialize)]
struct CmdKeys {
    #[serde(default)]
    command: Vec<UserCommand>,
}

fn load_user_commands(items: &mut Vec<LauncherItem>) {
    let Some(raw) = read_user_config() else {
        return;
    };
    let Ok(cfg) = toml::from_str::<CmdSection>(&raw) else {
        return;
    };

    for (idx, cmd) in cfg.keys.command.into_iter().enumerate() {
        let Some(command_str) = cmd.command.filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let title = cmd
            .description
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| command_str.clone());
        let kind_str = cmd.r#type.unwrap_or_else(|| "shell".to_string());
        let shortcut = cmd.key.map(|k| k.display()).filter(|s| !s.is_empty());

        let (plugin_action, shell_command) = if kind_str == "plugin_action" {
            let mut parts = command_str.rsplitn(2, '.');
            let action = parts.next().unwrap_or("").to_string();
            let plugin = parts.next().unwrap_or("").to_string();
            if !plugin.is_empty() && !action.is_empty() {
                (Some((plugin, action)), None)
            } else {
                (None, Some(command_str.clone()))
            }
        } else {
            (None, Some(command_str.clone()))
        };

        items.push(LauncherItem {
            id: format!("user_cmd:{idx}:{title}"),
            kind: ItemKind::Command,
            title: title.clone(),
            subtitle: command_str.clone(),
            meta: kind_str.clone(),
            shortcut,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Accent,
            icon: "⌘".to_string(),
            icon_color: None,
            search_extra: format!("{title} {command_str}"),
            score_boost: 30,
            payload: ItemPayload::Command {
                action_name: title,
                command_type: kind_str,
                shell_command,
                plugin_action,
                herdr_subcommand: None,
                description: format!("User config command ({command_str})"),
            },
        });
    }
}

fn load_plugin_actions(ctx: &AppContext, items: &mut Vec<LauncherItem>) {
    let Ok(val) = ctx
        .client
        .cli_json(&["plugin", "action", "list", "--json"])
    else {
        return;
    };

    let arr = val
        .as_array()
        .or_else(|| val.get("actions").and_then(Value::as_array));
    let Some(actions) = arr else {
        return;
    };

    for entry in actions {
        let plugin_id = entry
            .get("plugin_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let action_id = entry
            .get("action_id")
            .or_else(|| entry.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if plugin_id.is_empty() || action_id.is_empty() {
            continue;
        }
        if plugin_id == "herdr-omni-launcher" && action_id == "open" {
            continue;
        }
        let title = entry
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or(&action_id)
            .to_string();
        let desc = entry
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        items.push(LauncherItem {
            id: format!("plugin:{plugin_id}.{action_id}"),
            kind: ItemKind::PluginAction,
            title: title.clone(),
            subtitle: format!("{plugin_id}.{action_id}"),
            meta: "plugin".to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Normal,
            icon: "⚡".to_string(),
            icon_color: None,
            search_extra: format!("{plugin_id} {action_id} {desc}"),
            score_boost: 15,
            payload: ItemPayload::Command {
                action_name: title,
                command_type: "plugin".to_string(),
                shell_command: None,
                plugin_action: Some((plugin_id, action_id)),
                herdr_subcommand: None,
                description: desc,
            },
        });
    }
}

fn load_herdr_internal_actions(items: &mut Vec<LauncherItem>) {
    let mut actions = discover_default_config_actions();

    // Merge user [keys] overrides from config.toml
    if let Some(raw) = read_user_config()
        && let Ok(parsed) = toml::from_str::<PartialConfig>(&raw)
    {
        for (k, v) in parsed.keys {
            if NON_ACTION_KEYS.contains(&k.as_str()) {
                continue;
            }
            if let Some(keys) = toml_value_to_keys(&v) {
                actions.insert(k, keys);
            }
        }
    }

    let mut seen = HashSet::new();
    for (action, keys) in actions {
        seen.insert(action.clone());
        let shortcut = if keys.is_empty() {
            None
        } else {
            Some(keys.join(", "))
        };
        let title = humanize_action(&action);
        let cli_args = dispatch_for_action(&action);
        let subtitle = cli_args.as_ref().map_or_else(
            || format!("herdr action: {action} (keybind only)"),
            |args| format!("herdr {}", args.join(" ")),
        );
        let desc = if cli_args.is_some() {
            format!("Herdr internal action `{action}` (runnable via CLI)")
        } else {
            format!("Herdr TUI keybind `{action}`")
        };

        items.push(LauncherItem {
            id: format!("herdr_action:{action}"),
            kind: ItemKind::Command,
            title: title.clone(),
            subtitle,
            meta: "herdr".to_string(),
            shortcut,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: if cli_args.is_some() {
                StatusTone::Normal
            } else {
                StatusTone::Muted
            },
            icon: "⚙".to_string(),
            icon_color: None,
            search_extra: format!("{action} {title}"),
            score_boost: if cli_args.is_some() { 5 } else { 0 },
            payload: ItemPayload::Command {
                action_name: title,
                command_type: "herdr".to_string(),
                shell_command: None,
                plugin_action: None,
                herdr_subcommand: cli_args,
                description: desc,
            },
        });
    }

    // Ensure core CLI actions are present even if `herdr --default-config` was unavailable.
    let fallbacks: &[(&str, &[&str], &str)] = &[
        (
            "split_vertical",
            &["pane", "split", "--current", "--direction", "right", "--focus"],
            "prefix+v",
        ),
        (
            "split_horizontal",
            &["pane", "split", "--current", "--direction", "down", "--focus"],
            "prefix+-",
        ),
        ("new_tab", &["tab", "create", "--focus"], "prefix+c"),
        (
            "new_workspace",
            &["workspace", "create", "--focus"],
            "prefix+N",
        ),
        ("reload_config", &["server", "reload-config"], "prefix+R"),
    ];
    for (action, args, sc) in fallbacks {
        if !seen.contains(*action) {
            let title = humanize_action(action);
            items.push(LauncherItem {
                id: format!("herdr_action:{action}"),
                kind: ItemKind::Command,
                title: title.clone(),
                subtitle: format!("herdr {}", args.join(" ")),
                meta: "herdr".to_string(),
                shortcut: Some((*sc).to_string()),
                indent: 0,
                tree_key: None,
                parent_keys: Vec::new(),
                has_children: false,
                is_focused: false,
                status_glyph: None,
                status_tone: StatusTone::Normal,
                icon: "⚙".to_string(),
                icon_color: None,
                search_extra: (*action).to_string(),
                score_boost: 5,
                payload: ItemPayload::Command {
                    action_name: title,
                    command_type: "herdr".to_string(),
                    shell_command: None,
                    plugin_action: None,
                    herdr_subcommand: Some(args.iter().map(|s| (*s).to_string()).collect()),
                    description: format!("Herdr internal action `{action}`"),
                },
            });
        }
    }
}

fn discover_default_config_actions() -> BTreeMap<String, Vec<String>> {
    let bin = std::env::var("HERDR_BIN_PATH")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if std::path::Path::new("/opt/homebrew/bin/herdr").exists() {
                "/opt/homebrew/bin/herdr".to_string()
            } else {
                "herdr".to_string()
            }
        });
    let Ok(out) = Command::new(bin).arg("--default-config").output() else {
        return BTreeMap::new();
    };
    if !out.status.success() {
        return BTreeMap::new();
    }
    parse_default_config_keys(&String::from_utf8_lossy(&out.stdout))
}

#[must_use]
pub fn parse_default_config_keys(text: &str) -> BTreeMap<String, Vec<String>> {
    let mut actions = BTreeMap::new();
    let mut in_keys = false;
    for raw in text.lines() {
        let line = raw.trim_start();
        if let Some(header) = line.strip_prefix('[') {
            let clean_header = header.split('#').next().unwrap_or("").trim();
            in_keys = clean_header.trim_start_matches('[').trim() == "keys]";
            continue;
        }
        if !in_keys {
            continue;
        }
        let body = line.strip_prefix('#').map_or(line, str::trim);
        let Some((lhs, rhs)) = body.split_once('=') else {
            continue;
        };
        let action = lhs.trim();
        if action.is_empty()
            || action.contains(' ')
            || NON_ACTION_KEYS.contains(&action)
        {
            continue;
        }
        if let Some(keys) = parse_binding_value(rhs.trim()) {
            actions.insert(action.to_string(), keys);
        }
    }
    actions
}

fn parse_binding_value(raw: &str) -> Option<Vec<String>> {
    let wrapped = format!("v = {raw}");
    let table: toml::Table = toml::from_str(&wrapped).ok()?;
    table.get("v").and_then(toml_value_to_keys)
}

fn toml_value_to_keys(val: &toml::Value) -> Option<Vec<String>> {
    match val {
        toml::Value::String(s) => Some(if s.is_empty() {
            Vec::new()
        } else {
            vec![s.clone()]
        }),
        toml::Value::Array(arr) => Some(
            arr.iter()
                .filter_map(toml::Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect(),
        ),
        _ => None,
    }
}

fn dispatch_for_action(action: &str) -> Option<Vec<String>> {
    let slice: &[&str] = match action {
        "reload_config" => &["server", "reload-config"],
        "new_workspace" => &["workspace", "create", "--focus"],
        "new_worktree" => &["worktree", "create", "--focus"],
        "close_workspace" => &["workspace", "close", "--current"],
        "new_tab" => &["tab", "create", "--focus"],
        "close_tab" => &["tab", "close", "--current"],
        "split_vertical" => &["pane", "split", "--current", "--direction", "right", "--focus"],
        "split_horizontal" => &["pane", "split", "--current", "--direction", "down", "--focus"],
        "close_pane" => &["pane", "close", "--current"],
        "zoom" | "fullscreen" => &["pane", "zoom", "--current", "--toggle"],
        "clear_pane" => &["pane", "clear", "--current"],
        "focus_pane_left" => &["pane", "focus", "--direction", "left"],
        "focus_pane_down" => &["pane", "focus", "--direction", "down"],
        "focus_pane_up" => &["pane", "focus", "--direction", "up"],
        "focus_pane_right" => &["pane", "focus", "--direction", "right"],
        _ => return None,
    };
    Some(slice.iter().map(|s| (*s).to_string()).collect())
}

fn humanize_action(action: &str) -> String {
    action
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(chars.as_str());
                    out
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn read_user_config() -> Option<String> {
    let path = if let Some(p) = std::env::var_os("HERDR_CONFIG_PATH")
        && !p.is_empty()
    {
        PathBuf::from(p)
    } else {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/herdr/config.toml"))?
    };
    std::fs::read_to_string(path).ok()
}

fn load_listening_ports(items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("lsof")
        .args(["-iTCP", "-sTCP:LISTEN", "-nP"])
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    parse_lsof_ports(&String::from_utf8_lossy(&out.stdout), items);
}

pub fn parse_lsof_ports(text: &str, items: &mut Vec<LauncherItem>) {
    let mut seen: HashSet<(u16, String)> = HashSet::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }
        let process = cols[0];
        let pid = cols[1];
        // Find the TCP address column (usually the token before "(LISTEN)")
        let addr = cols
            .iter()
            .rev()
            .find(|c| c.contains(':') && !c.starts_with('('))
            .copied()
            .unwrap_or("");
        let Some((_, port_str)) = addr.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        if !seen.insert((port, pid.to_string())) {
            continue;
        }
        items.push(LauncherItem {
            id: format!("port:{port}:{pid}"),
            kind: ItemKind::Port,
            title: format!(":{port}  {process}"),
            subtitle: format!("pid {pid} · {addr}"),
            meta: "port".to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: Some("●"),
            status_tone: StatusTone::Done,
            icon: "🔌".to_string(),
            icon_color: None,
            search_extra: format!("port {port} {process} {pid} {addr} localhost:{port}"),
            score_boost: 5,
            payload: ItemPayload::Port {
                port,
                pid: pid.to_string(),
                process: process.to_string(),
                address: addr.to_string(),
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_config_keys_section() {
        let sample = r#"
[keys]
# prefix = "ctrl+b"
# goto = "prefix+g"
# split_vertical = "prefix+v"
# previous_tab = ["prefix+p", "shift+left"]
# new_worktree = ""

[keys.indexed]
# tabs = ""

[[keys.command]]
key = "prefix+h"
"#;
        let map = parse_default_config_keys(sample);
        assert!(!map.contains_key("prefix"));
        assert!(!map.contains_key("tabs"));
        assert!(!map.contains_key("key"));
        assert_eq!(map.get("goto").unwrap(), &vec!["prefix+g".to_string()]);
        assert_eq!(
            map.get("previous_tab").unwrap(),
            &vec!["prefix+p".to_string(), "shift+left".to_string()]
        );
        assert!(map.get("new_worktree").unwrap().is_empty());
    }

    #[test]
    fn parses_keybindings_with_hash_comma_and_header_comment() {
        let sample = r#"
[keys] # keybindings
# rename_tab = ["prefix+,", "F2"]
# hash_cmd = "prefix+#"
"#;
        let map = parse_default_config_keys(sample);
        assert_eq!(
            map.get("rename_tab").unwrap(),
            &vec!["prefix+,".to_string(), "F2".to_string()]
        );
        assert_eq!(map.get("hash_cmd").unwrap(), &vec!["prefix+#".to_string()]);
    }

    #[test]
    fn parses_lsof_listening_ports() {
        let sample = "\
COMMAND     PID        USER   FD   TYPE DEVICE SIZE/OFF NODE NAME
node      12345 user   22u  IPv4 0x1    0t0  TCP *:3000 (LISTEN)
node      12345 user   23u  IPv6 0x2    0t0  TCP [::1]:3000 (LISTEN)
postgres   9999 user   10u  IPv4 0x3    0t0  TCP 127.0.0.1:5432 (LISTEN)
";
        let mut items = Vec::new();
        parse_lsof_ports(sample, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, ":3000  node");
        assert_eq!(items[1].title, ":5432  postgres");
    }
}

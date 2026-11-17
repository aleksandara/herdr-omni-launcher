//! Commands & Actions provider.
//!
//! Aggregates:
//! 1. User `[[keys.command]]` entries from Herdr's `config.toml`
//! 2. Installed plugin actions (`herdr plugin action list --json`)
//! 3. Built-in Herdr workspace/tab/pane actions

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Default, Deserialize)]
struct PartialConfig {
    #[serde(default)]
    keys: PartialKeys,
}

#[derive(Default, Deserialize)]
struct PartialKeys {
    #[serde(default)]
    command: Vec<UserCommand>,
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
            KeyValue::Many(v) => v.first().cloned().unwrap_or_default(),
        }
    }
}

/// Load all commands, keybindings, and plugin actions.
#[must_use]
pub fn load_commands(ctx: &AppContext) -> Vec<LauncherItem> {
    let mut items = Vec::new();
    load_user_commands(&mut items);
    load_plugin_actions(ctx, &mut items);
    load_builtin_herdr_commands(&mut items);
    items
}

fn load_user_commands(items: &mut Vec<LauncherItem>) {
    let Some(path) = config_path() else {
        return;
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(cfg) = toml::from_str::<PartialConfig>(&raw) else {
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
            meta: kind_str,
            shortcut,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Accent,
            icon: "⌘".to_string(),
            search_extra: format!("{title} {command_str}"),
            score_boost: 20,
            payload: ItemPayload::Command {
                action_name: title.clone(),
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
        // Skip self-invocation to avoid noise.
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
            search_extra: format!("{plugin_id} {action_id} {desc}"),
            score_boost: 5,
            payload: ItemPayload::Command {
                action_name: title,
                shell_command: None,
                plugin_action: Some((plugin_id, action_id)),
                herdr_subcommand: None,
                description: desc,
            },
        });
    }
}

fn load_builtin_herdr_commands(items: &mut Vec<LauncherItem>) {
    let builtins: &[(&str, &str, &[&str], Option<&str>)] = &[
        (
            "Split Pane Right",
            "Split current pane vertically (right)",
            &["pane", "split", "--current", "--direction", "right", "--focus"],
            Some("prefix+v"),
        ),
        (
            "Split Pane Down",
            "Split current pane horizontally (down)",
            &["pane", "split", "--current", "--direction", "down", "--focus"],
            Some("prefix+-"),
        ),
        (
            "New Tab",
            "Create a new tab in current workspace",
            &["tab", "create", "--focus"],
            Some("prefix+c"),
        ),
        (
            "New Workspace",
            "Create a new Herdr workspace",
            &["workspace", "create", "--focus"],
            Some("prefix+N"),
        ),
        (
            "Reload Herdr Config",
            "Reload ~/.config/herdr/config.toml in running server",
            &["server", "reload-config"],
            Some("prefix+R"),
        ),
        (
            "Close Current Pane",
            "Close the focused pane",
            &["pane", "close", "--current"],
            Some("prefix+x"),
        ),
    ];

    for (title, desc, args, shortcut) in builtins {
        let cmd_vec: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
        items.push(LauncherItem {
            id: format!("builtin:{title}"),
            kind: ItemKind::Command,
            title: (*title).to_string(),
            subtitle: format!("herdr {}", args.join(" ")),
            meta: "herdr".to_string(),
            shortcut: shortcut.map(str::to_string),
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Normal,
            icon: "⚙".to_string(),
            search_extra: (*desc).to_string(),
            score_boost: 0,
            payload: ItemPayload::Command {
                action_name: (*title).to_string(),
                shell_command: None,
                plugin_action: None,
                herdr_subcommand: Some(cmd_vec),
                description: (*desc).to_string(),
            },
        });
    }
}

fn config_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("HERDR_CONFIG_PATH")
        && !p.is_empty()
    {
        return Some(PathBuf::from(p));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/herdr/config.toml"))
}

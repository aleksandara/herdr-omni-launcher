//! Remote Herdr SSH hosts provider (`herdr machine list --json`).

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use serde_json::Value;

/// Load saved SSH machine profiles from Herdr.
#[must_use]
pub fn load_hosts(ctx: &AppContext) -> Vec<LauncherItem> {
    let Ok(val) = ctx.client.cli_json(&["machine", "list", "--json"]) else {
        return Vec::new();
    };
    parse_machines_json(&val)
}

/// Parse `herdr machine list --json` output into [`LauncherItem`]s.
#[must_use]
pub fn parse_machines_json(val: &Value) -> Vec<LauncherItem> {
    let arr = val
        .as_array()
        .or_else(|| val.get("machines").and_then(Value::as_array));
    let Some(machines) = arr else {
        return Vec::new();
    };

    machines
        .iter()
        .filter_map(|m| {
            let id = m
                .get("id")
                .or_else(|| m.get("machine_id"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let label = m
                .get("label")
                .or_else(|| m.get("name"))
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_string();
            let target = m
                .get("target")
                .or_else(|| m.get("host"))
                .and_then(Value::as_str)
                .unwrap_or(&label)
                .to_string();
            if id.is_empty() && label.is_empty() {
                return None;
            }
            let enabled = m
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let status = m
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or(if enabled { "ready" } else { "disabled" })
                .to_string();

            Some(LauncherItem {
                id: format!("host:{id}"),
                kind: ItemKind::Host,
                title: label.clone(),
                subtitle: target.clone(),
                meta: status.clone(),
                shortcut: None,
                indent: 0,
                tree_key: None,
                parent_keys: Vec::new(),
                has_children: false,
                is_focused: false,
                status_glyph: Some(if enabled { "●" } else { "○" }),
                status_tone: if enabled {
                    StatusTone::Done
                } else {
                    StatusTone::Muted
                },
                icon: "🌐".to_string(),
                icon_color: None,
                search_extra: format!("{id} {label} {target} {status}"),
                score_boost: 0,
                payload: ItemPayload::Host { id, label, target },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_herdr_machines_json() {
        let val = json!({
            "machines": [
                { "id": "m1", "label": "devbox", "target": "user@devbox.lan", "enabled": true },
                { "id": "m2", "label": "gpu", "target": "gpu.internal", "enabled": false }
            ]
        });
        let items = parse_machines_json(&val);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "devbox");
        assert_eq!(items[0].subtitle, "user@devbox.lan");
        assert_eq!(items[1].meta, "disabled");
    }
}

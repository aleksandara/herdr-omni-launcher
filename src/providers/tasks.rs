//! Project task runner auto-discovery (`package.json`, `Makefile`, `justfile`, `Cargo.toml`).

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::path::Path;

/// Discover runnable project tasks in `ctx.git_root` (falling back to `ctx.cwd`).
#[must_use]
pub fn load_project_tasks(ctx: &AppContext) -> Vec<LauncherItem> {
    let root = ctx.git_root.as_deref().unwrap_or(&ctx.cwd);
    let mut items = Vec::new();
    load_package_json_tasks(root, &mut items);
    load_makefile_tasks(root, &mut items);
    load_justfile_tasks(root, &mut items);
    load_cargo_tasks(root, &mut items);
    items
}

fn make_task_item(
    source: &str,
    name: &str,
    command: String,
    body: String,
    icon: &str,
) -> LauncherItem {
    let summary = body
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or(&command)
        .to_string();
    LauncherItem {
        id: format!("task:{source}:{name}"),
        kind: ItemKind::Command,
        title: format!("{source}: {name}"),
        subtitle: summary,
        meta: source.to_string(),
        shortcut: None,
        indent: 0,
        tree_key: None,
        parent_keys: Vec::new(),
        has_children: false,
        is_focused: false,
        status_glyph: None,
        status_tone: StatusTone::Accent,
        icon: icon.to_string(),
        icon_color: None,
        search_extra: format!("task {source} {name} {command} {body}"),
        score_boost: 20,
        payload: ItemPayload::Command {
            action_name: format!("{source}:{name}"),
            command_type: "shell".to_string(),
            shell_command: Some(command),
            plugin_action: None,
            herdr_subcommand: None,
            description: body,
        },
    }
}

fn detect_js_runner(root: &Path) -> &'static str {
    if root.join("bun.lock").exists() || root.join("bun.lockb").exists() {
        "bun run"
    } else if root.join("pnpm-lock.yaml").exists() {
        "pnpm run"
    } else if root.join("yarn.lock").exists() {
        "yarn"
    } else {
        "npm run"
    }
}

fn load_package_json_tasks(root: &Path, items: &mut Vec<LauncherItem>) {
    let path = root.join("package.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return;
    };
    let runner = detect_js_runner(root);
    parse_package_json_scripts(&raw, runner, items);
}

pub fn parse_package_json_scripts(raw: &str, runner: &str, items: &mut Vec<LauncherItem>) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return;
    };
    let Some(scripts) = val.get("scripts").and_then(serde_json::Value::as_object) else {
        return;
    };
    for (name, script_val) in scripts {
        let Some(script) = script_val.as_str() else {
            continue;
        };
        let cmd = format!("{runner} {name}");
        items.push(make_task_item(
            "npm",
            name,
            cmd,
            script.to_string(),
            "📦",
        ));
    }
}

fn load_makefile_tasks(root: &Path, items: &mut Vec<LauncherItem>) {
    for candidate in ["Makefile", "makefile", "GNUmakefile"] {
        let path = root.join(candidate);
        if let Ok(raw) = std::fs::read_to_string(&path) {
            parse_makefile_targets(&raw, items);
            return;
        }
    }
}

pub fn parse_makefile_targets(raw: &str, items: &mut Vec<LauncherItem>) {
    let lines: Vec<&str> = raw.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.is_empty()
            || line.starts_with('\t')
            || line.starts_with(' ')
            || line.starts_with('#')
            || line.starts_with('.')
        {
            i += 1;
            continue;
        }
        if let Some((lhs, rhs)) = line.split_once(':')
            && !rhs.starts_with('=')
            && !lhs.contains('=')
            && !lhs.contains('$')
        {
            let target = lhs.trim();
            if !target.is_empty()
                && !target.contains(' ')
                && !target.starts_with('%')
            {
                let mut body_lines = Vec::new();
                let mut j = i + 1;
                while j < lines.len() && lines[j].starts_with('\t') {
                    body_lines.push(lines[j].trim_start_matches('\t'));
                    j += 1;
                }
                let body = if body_lines.is_empty() {
                    format!("make {target}")
                } else {
                    body_lines.join("\n")
                };
                items.push(make_task_item(
                    "make",
                    target,
                    format!("make {target}"),
                    body,
                    "🛠",
                ));
                i = j;
                continue;
            }
        }
        i += 1;
    }
}

fn load_justfile_tasks(root: &Path, items: &mut Vec<LauncherItem>) {
    for candidate in ["justfile", "Justfile", ".justfile"] {
        let path = root.join(candidate);
        if let Ok(raw) = std::fs::read_to_string(&path) {
            parse_justfile_recipes(&raw, items);
            return;
        }
    }
}

pub fn parse_justfile_recipes(raw: &str, items: &mut Vec<LauncherItem>) {
    let lines: Vec<&str> = raw.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.is_empty()
            || line.starts_with(' ')
            || line.starts_with('\t')
            || line.starts_with('#')
            || line.starts_with('[')
            || line.starts_with("set ")
            || line.starts_with("export ")
            || line.starts_with("alias ")
            || line.starts_with("import ")
        {
            i += 1;
            continue;
        }
        if let Some((lhs, rhs)) = line.split_once(':')
            && !rhs.starts_with('=')
            && !lhs.contains(":=")
        {
            let recipe = lhs
                .trim()
                .trim_start_matches('@')
                .split_whitespace()
                .next()
                .unwrap_or("");
            if !recipe.is_empty()
                && !recipe.starts_with('_')
                && recipe
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                let mut body_lines = Vec::new();
                let mut j = i + 1;
                while j < lines.len() && (lines[j].starts_with(' ') || lines[j].starts_with('\t')) {
                    body_lines.push(lines[j].trim());
                    j += 1;
                }
                let body = if body_lines.is_empty() {
                    format!("just {recipe}")
                } else {
                    body_lines.join("\n")
                };
                items.push(make_task_item(
                    "just",
                    recipe,
                    format!("just {recipe}"),
                    body,
                    "⚡",
                ));
                i = j;
                continue;
            }
        }
        i += 1;
    }
}

fn load_cargo_tasks(root: &Path, items: &mut Vec<LauncherItem>) {
    let cargo_toml = root.join("Cargo.toml");
    let Ok(raw) = std::fs::read_to_string(&cargo_toml) else {
        return;
    };
    parse_cargo_tasks(&raw, items);
}

pub fn parse_cargo_tasks(raw: &str, items: &mut Vec<LauncherItem>) {
    for (name, cmd) in [
        ("test", "cargo test --all-targets"),
        ("check", "cargo check --all-targets"),
        ("clippy", "cargo clippy --all-targets -- -D warnings"),
        ("build", "cargo build --release"),
    ] {
        items.push(make_task_item("cargo", name, cmd.to_string(), cmd.to_string(), "🦀"));
    }
    if let Ok(table) = toml::from_str::<toml::Table>(raw)
        && let Some(bins) = table.get("bin").and_then(toml::Value::as_array)
    {
        for bin in bins {
            if let Some(name) = bin.get("name").and_then(toml::Value::as_str)
                && !name.is_empty()
            {
                let cmd = format!("cargo run --bin {name}");
                items.push(make_task_item("cargo", &format!("run {name}"), cmd.clone(), cmd, "🦀"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_package_json_scripts() {
        let raw = r#"{"scripts":{"dev":"vite","test":"vitest run"}}"#;
        let mut items = Vec::new();
        parse_package_json_scripts(raw, "pnpm run", &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "npm: dev");
        assert_eq!(items[0].subtitle, "vite");
    }

    #[test]
    fn parses_makefile_targets_and_skips_special() {
        let raw = "\
.PHONY: build test
CC := gcc
build:
\tcargo build --release
test: build
\tcargo test
";
        let mut items = Vec::new();
        parse_makefile_targets(raw, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "make: build");
        assert_eq!(items[0].subtitle, "cargo build --release");
        assert_eq!(items[1].title, "make: test");
    }

    #[test]
    fn parses_justfile_recipes_and_skips_private() {
        let raw = "\
set dotenv-load
_helper:
    echo hidden
dev port='3000':
    npm run dev -- --port {{port}}
@lint:
    cargo clippy
";
        let mut items = Vec::new();
        parse_justfile_recipes(raw, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "just: dev");
        assert_eq!(items[1].title, "just: lint");
    }

    #[test]
    fn parses_cargo_tasks_and_bins() {
        let raw = r#"
[package]
name = "demo"
[[bin]]
name = "worker"
"#;
        let mut items = Vec::new();
        parse_cargo_tasks(raw, &mut items);
        assert!(items.iter().any(|i| i.title == "cargo: test"));
        assert!(items.iter().any(|i| i.title == "cargo: run worker"));
    }
}

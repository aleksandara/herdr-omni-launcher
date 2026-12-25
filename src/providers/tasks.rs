//! Project task runner auto-discovery (`package.json`, `Makefile`, `justfile`, `mise.toml` / `mise-tasks/`, `Cargo.toml`).

use crate::actions::shell_escape;
use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::collections::HashSet;
use std::path::Path;

/// Discover runnable project tasks in `ctx.git_root` (falling back to `ctx.cwd`).
#[must_use]
pub fn load_project_tasks(ctx: &AppContext) -> Vec<LauncherItem> {
    let root = ctx.git_root.as_deref().unwrap_or(&ctx.cwd);
    let mut items = Vec::new();
    load_mise_tasks(root, &mut items);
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

fn is_safe_task_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-')
}

pub fn parse_package_json_scripts(raw: &str, runner: &str, items: &mut Vec<LauncherItem>) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return;
    };
    let Some(scripts) = val.get("scripts").and_then(serde_json::Value::as_object) else {
        return;
    };
    for (name, script_val) in scripts {
        if !is_safe_task_name(name) {
            continue;
        }
        let Some(script) = script_val.as_str() else {
            continue;
        };
        let cmd = format!("{runner} {}", shell_escape(name));
        items.push(make_task_item("npm", name, cmd, script.to_string(), "📦"));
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
            if is_safe_task_name(target) && !target.contains(' ') && !target.starts_with('%') {
                let mut body_lines = Vec::new();
                let mut j = i + 1;
                while j < lines.len() && lines[j].starts_with('\t') {
                    body_lines.push(lines[j].trim_start_matches('\t'));
                    j += 1;
                }
                let escaped = shell_escape(target);
                let body = if body_lines.is_empty() {
                    format!("make {escaped}")
                } else {
                    body_lines.join("\n")
                };
                items.push(make_task_item(
                    "make",
                    target,
                    format!("make {escaped}"),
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
            if is_safe_task_name(recipe)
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
                let escaped = shell_escape(recipe);
                let body = if body_lines.is_empty() {
                    format!("just {escaped}")
                } else {
                    body_lines.join("\n")
                };
                items.push(make_task_item(
                    "just",
                    recipe,
                    format!("just {escaped}"),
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
        items.push(make_task_item(
            "cargo",
            name,
            cmd.to_string(),
            cmd.to_string(),
            "🦀",
        ));
    }
    if let Ok(table) = toml::from_str::<toml::Table>(raw)
        && let Some(bins) = table.get("bin").and_then(toml::Value::as_array)
    {
        for bin in bins {
            if let Some(name) = bin.get("name").and_then(toml::Value::as_str)
                && is_safe_task_name(name)
            {
                let cmd = format!("cargo run --bin {}", shell_escape(name));
                items.push(make_task_item(
                    "cargo",
                    &format!("run {name}"),
                    cmd.clone(),
                    cmd,
                    "🦀",
                ));
            }
        }
    }
}

fn load_mise_tasks(root: &Path, items: &mut Vec<LauncherItem>) {
    let mut seen: HashSet<String> = HashSet::new();

    // 1. TOML config files (most-specific local overrides first)
    for rel in [
        "mise.local.toml",
        ".mise.local.toml",
        "mise.toml",
        ".mise.toml",
        "mise/config.toml",
        ".mise/config.toml",
        ".config/mise.toml",
        ".config/mise/config.toml",
    ] {
        let path = root.join(rel);
        if let Ok(raw) = std::fs::read_to_string(&path) {
            parse_mise_toml_tasks(&raw, &mut seen, items);
        }
    }

    // 2. File tasks in mise-tasks/, .mise/tasks/, mise/tasks/, .config/mise/tasks/
    for dir_rel in [
        "mise-tasks",
        ".mise/tasks",
        "mise/tasks",
        ".config/mise/tasks",
    ] {
        let dir = root.join(dir_rel);
        if dir.is_dir() {
            load_mise_file_tasks(&dir, &dir, &mut seen, items);
        }
    }
}

pub fn parse_mise_toml_tasks(raw: &str, seen: &mut HashSet<String>, items: &mut Vec<LauncherItem>) {
    let Ok(table) = toml::from_str::<toml::Table>(raw) else {
        return;
    };
    let Some(tasks) = table.get("tasks").and_then(toml::Value::as_table) else {
        return;
    };
    for (name, val) in tasks {
        if !is_safe_task_name(name) || name.starts_with('_') || !seen.insert(name.clone()) {
            continue;
        }
        let escaped = shell_escape(name);
        match val {
            toml::Value::String(cmd) => {
                items.push(make_task_item(
                    "mise",
                    name,
                    format!("mise run {escaped}"),
                    cmd.clone(),
                    "🔧",
                ));
            }
            toml::Value::Array(arr) => {
                let cmds: Vec<&str> = arr.iter().filter_map(toml::Value::as_str).collect();
                let body = cmds.join("\n");
                items.push(make_task_item(
                    "mise",
                    name,
                    format!("mise run {escaped}"),
                    if body.is_empty() {
                        format!("mise run {escaped}")
                    } else {
                        body
                    },
                    "🔧",
                ));
            }
            toml::Value::Table(tbl) => {
                if tbl
                    .get("hide")
                    .and_then(toml::Value::as_bool)
                    .unwrap_or(false)
                {
                    continue;
                }
                let desc = tbl
                    .get("description")
                    .and_then(toml::Value::as_str)
                    .unwrap_or("")
                    .trim();
                let run_body = match tbl.get("run") {
                    Some(toml::Value::String(s)) => s.clone(),
                    Some(toml::Value::Array(arr)) => arr
                        .iter()
                        .filter_map(toml::Value::as_str)
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
                let body = match (desc.is_empty(), run_body.is_empty()) {
                    (false, false) => format!("{desc}\n\n{run_body}"),
                    (false, true) => desc.to_string(),
                    (true, false) => run_body,
                    (true, true) => format!("mise run {escaped}"),
                };
                items.push(make_task_item(
                    "mise",
                    name,
                    format!("mise run {escaped}"),
                    body,
                    "🔧",
                ));
            }
            _ => {}
        }
    }
}

fn load_mise_file_tasks(
    base: &Path,
    dir: &Path,
    seen: &mut HashSet<String>,
    items: &mut Vec<LauncherItem>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('_') || name.starts_with('-') {
            continue;
        }
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            load_mise_file_tasks(base, &path, seen, items);
            continue;
        }
        let Ok(rel) = path.strip_prefix(base) else {
            continue;
        };
        let task_name = rel
            .components()
            .filter_map(|c| c.as_os_str().to_str())
            .collect::<Vec<_>>()
            .join(":");
        if !is_safe_task_name(&task_name) || !seen.insert(task_name.clone()) {
            continue;
        }
        let raw = std::fs::read_to_string(&path).unwrap_or_default();
        let desc = extract_mise_header_desc(&raw);
        let escaped = shell_escape(&task_name);
        let body = if let Some(d) = desc {
            format!("{d}\n\n{raw}")
        } else if raw.trim().is_empty() {
            format!("mise run {escaped}")
        } else {
            raw
        };
        items.push(make_task_item(
            "mise",
            &task_name,
            format!("mise run {escaped}"),
            body,
            "🔧",
        ));
    }
}

fn extract_mise_header_desc(raw: &str) -> Option<String> {
    for line in raw.lines().take(20) {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("#MISE")
            .or_else(|| trimmed.strip_prefix("# mise"))
            && let Some((_, val)) = rest.split_once("description")
            && let Some((_, after_eq)) = val.split_once('=')
        {
            let clean = after_eq.trim().trim_matches(['"', '\'']);
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    None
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

    #[test]
    fn parses_mise_toml_and_file_tasks() {
        let raw = r#"
[tasks]
build = "cargo build --release"
ci = ["cargo clippy", "cargo test"]
_private = "echo hidden"

[tasks.dev]
description = "Run dev server"
run = "npm run dev"

[tasks.secret]
run = "echo nope"
hide = true
"#;
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        parse_mise_toml_tasks(raw, &mut seen, &mut items);
        assert_eq!(items.len(), 3);
        assert!(
            items
                .iter()
                .any(|i| i.title == "mise: build" && i.subtitle == "cargo build --release")
        );
        assert!(items.iter().any(|i| i.title == "mise: ci"));
        assert!(
            items
                .iter()
                .any(|i| i.title == "mise: dev" && i.subtitle == "Run dev server")
        );
        assert!(
            !items
                .iter()
                .any(|i| i.title.contains("_private") || i.title.contains("secret"))
        );

        // Verify file tasks in nested mise-tasks/db/migrate -> `db:migrate`
        let tmp = std::env::temp_dir().join(format!("herdr-mise-test-{}", std::process::id()));
        let task_dir = tmp.join("mise-tasks/db");
        let _ = std::fs::create_dir_all(&task_dir);
        std::fs::write(
            task_dir.join("migrate"),
            "#!/usr/bin/env bash\n#MISE description=\"Run DB migrations\"\nsqlx migrate run\n",
        )
        .unwrap();
        let mut file_items = Vec::new();
        load_mise_tasks(&tmp, &mut file_items);
        assert_eq!(file_items.len(), 1);
        assert_eq!(file_items[0].title, "mise: db:migrate");
        assert_eq!(file_items[0].subtitle, "Run DB migrations");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn shell_escapes_untrusted_task_names() {
        let mut items = Vec::new();
        parse_package_json_scripts(
            r#"{"scripts":{"build; id":"echo hi"}}"#,
            "npm run",
            &mut items,
        );
        assert_eq!(items.len(), 1);
        let ItemPayload::Command { shell_command, .. } = &items[0].payload else {
            panic!("expected command payload");
        };
        assert_eq!(shell_command.as_deref(), Some("npm run 'build; id'"));
    }

    #[test]
    fn rejects_leading_dash_task_names_across_parsers() {
        let mut pkg_items = Vec::new();
        parse_package_json_scripts(
            r#"{"scripts":{"--exec=sh":"echo bad","-f":"echo bad","ok":"echo ok"}}"#,
            "npm run",
            &mut pkg_items,
        );
        assert_eq!(pkg_items.len(), 1);
        assert_eq!(pkg_items[0].title, "npm: ok");

        let mut make_items = Vec::new();
        parse_makefile_targets(
            "-f:\n\techo bad\n--eval=x:\n\techo bad\nbuild:\n\techo ok\n",
            &mut make_items,
        );
        assert_eq!(make_items.len(), 1);
        assert_eq!(make_items[0].title, "make: build");

        let mut just_items = Vec::new();
        parse_justfile_recipes(
            "-f:\n    echo bad\n--exec:\n    echo bad\nlint:\n    echo ok\n",
            &mut just_items,
        );
        assert_eq!(just_items.len(), 1);
        assert_eq!(just_items[0].title, "just: lint");

        let mut cargo_items = Vec::new();
        parse_cargo_tasks(
            "[package]\nname = \"demo\"\n[[bin]]\nname = \"--help\"\n[[bin]]\nname = \"-q\"\n[[bin]]\nname = \"app\"\n",
            &mut cargo_items,
        );
        assert!(cargo_items.iter().any(|i| i.title == "cargo: run app"));
        assert!(!cargo_items.iter().any(|i| i.title.contains("--help")));
        assert!(!cargo_items.iter().any(|i| i.title.contains("-q")));

        let mut seen = HashSet::new();
        let mut mise_items = Vec::new();
        parse_mise_toml_tasks(
            "[tasks]\n\"--exec\" = \"echo bad\"\n\"-x\" = \"echo bad\"\nok = \"echo ok\"\n",
            &mut seen,
            &mut mise_items,
        );
        assert_eq!(mise_items.len(), 1);
        assert_eq!(mise_items[0].title, "mise: ok");

        let tmp = std::env::temp_dir().join(format!("herdr-mise-dash-test-{}", std::process::id()));
        let task_dir = tmp.join("mise-tasks");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&task_dir).unwrap();
        std::fs::write(task_dir.join("-bad"), "echo bad\n").unwrap();
        std::fs::write(task_dir.join("good"), "echo ok\n").unwrap();
        let mut file_items = Vec::new();
        load_mise_tasks(&tmp, &mut file_items);
        let _ = std::fs::remove_dir_all(&tmp);
        assert_eq!(file_items.len(), 1);
        assert_eq!(file_items[0].title, "mise: good");
    }
}

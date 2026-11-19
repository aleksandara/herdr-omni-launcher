//! Plugin configuration (`~/.config/herdr/plugins/config/herdr-omni-launcher/config.toml`).

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Target surface where an interactive tool or command is launched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LaunchTarget {
    #[default]
    Popup,
    #[serde(alias = "new_pane")]
    Pane,
    #[serde(alias = "new_tab")]
    Tab,
}

/// Strategy used when creating a new pane for launching a tool or command.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaneStrategy {
    #[default]
    Auto,
    Tilish,
    SplitRight,
    SplitDown,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub features: FeaturesConfig,
    pub tools: ToolsConfig,
    pub launch: LaunchConfig,
    pub layout: LayoutConfig,
    pub custom_actions: Vec<CustomActionConfig>,
    pub projects: Vec<ProjectConfig>,
    pub snippets: Vec<SnippetConfig>,
    pub custom_sources: Vec<CustomSourceConfig>,
}

/// User-defined external data source (`[[custom_sources]]` in `config.toml`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CustomSourceConfig {
    pub name: String,
    pub icon: String,
    /// Shell command producing one item per line on stdout.
    pub list_command: String,
    /// Optional preview command supporting `{line}`, `{raw}`, `{0}`, `{1}`, ...
    pub preview_command: Option<String>,
    /// Action command executed on Enter, supporting `{line}`, `{raw}`, `{0}`, `{1}`, ...
    pub action_command: String,
    /// Launch target (`popup`, `pane`, `tab`).
    pub target: LaunchTarget,
    /// Optional field delimiter (defaults to whitespace).
    pub delimiter: Option<String>,
}

/// Reusable prompt or command snippet (`[[snippets]]` in `config.toml`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SnippetConfig {
    pub title: String,
    pub body: String,
    /// Optional category label (e.g., `"agent"`, `"git"`, `"shell"`).
    pub category: String,
    /// If true, pressing Enter submits with a trailing Enter keystroke.
    pub auto_submit: bool,
}

/// Declarative project entry (`[[projects]]` in `config.toml`) with optional startup recipe.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProjectConfig {
    pub name: String,
    pub path: String,
    pub startup_command: Option<String>,
    pub spawn_agent: Option<String>,
}

/// User-defined action entry added via `[[custom_actions]]` in `config.toml`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CustomActionConfig {
    pub label: String,
    pub command: String,
    /// Contexts where this action appears: `file`, `dir`, `git`, `pane`, `all`.
    pub contexts: Vec<String>,
    /// Launch target: `popup` (default), `pane`, or `tab`.
    pub target: LaunchTarget,
    /// Optional shortcut hint displayed in the Actions popover.
    pub shortcut: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct FeaturesConfig {
    pub zoxide: bool,
    pub home_search: bool,
    pub ripgrep_search: bool,
    pub shell_history: bool,
    pub remote_hosts: bool,
    pub processes: bool,
    pub bat_preview: bool,
    pub mru_ranking: bool,
}

impl Default for FeaturesConfig {
    fn default() -> Self {
        Self {
            zoxide: true,
            home_search: true,
            ripgrep_search: true,
            shell_history: true,
            remote_hosts: true,
            processes: true,
            bat_preview: true,
            mru_ranking: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct ToolsConfig {
    pub editor: String,
    pub diff_tool: String,
    pub git_ui: String,
    pub file_browser: String,
    pub finder: String,
    pub grep: String,
}

impl Default for ToolsConfig {
    fn default() -> Self {
        Self {
            editor: "fresh".to_string(),
            diff_tool: "hunk".to_string(),
            git_ui: "lazygit".to_string(),
            file_browser: "yazi".to_string(),
            finder: "fd".to_string(),
            grep: "rg".to_string(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_field_names)]
pub struct LaunchConfig {
    pub diff_target: LaunchTarget,
    pub git_ui_target: LaunchTarget,
    pub editor_target: LaunchTarget,
    pub browser_target: LaunchTarget,
    pub popup_commands_target: LaunchTarget,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            diff_target: LaunchTarget::Popup,
            git_ui_target: LaunchTarget::Popup,
            editor_target: LaunchTarget::Pane,
            browser_target: LaunchTarget::Pane,
            popup_commands_target: LaunchTarget::Popup,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct LayoutConfig {
    pub pane_strategy: PaneStrategy,
    pub tilish_action: String,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            pane_strategy: PaneStrategy::Auto,
            tilish_action: "herdr-tilish.new-pane".to_string(),
        }
    }
}

impl LauncherConfig {
    #[must_use]
    pub fn load() -> Self {
        let Some(path) = config_file_path() else {
            return Self::default();
        };
        Self::load_from(&path)
    }

    #[must_use]
    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        toml::from_str(&raw).unwrap_or_default()
    }

    /// Resolve `PaneStrategy::Auto` by checking if `herdr-tilish` is enabled in `plugins.json`.
    #[must_use]
    pub fn effective_pane_strategy(&self) -> PaneStrategy {
        match self.layout.pane_strategy {
            PaneStrategy::Auto => {
                if is_tilish_enabled() {
                    PaneStrategy::Tilish
                } else {
                    PaneStrategy::SplitRight
                }
            }
            other => other,
        }
    }

    #[must_use]
    pub fn uses_tilish(&self) -> bool {
        self.effective_pane_strategy() == PaneStrategy::Tilish
    }
}

fn config_file_path() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("HERDR_PLUGIN_CONFIG_DIR")
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir).join("config.toml"));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("herdr/plugins/config/herdr-omni-launcher/config.toml"));
    }
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".config/herdr/plugins/config/herdr-omni-launcher/config.toml"))
}

fn herdr_plugins_json_path() -> Option<PathBuf> {
    if let Some(cfg_path) = std::env::var_os("HERDR_CONFIG_PATH")
        && !cfg_path.is_empty()
        && let Some(parent) = PathBuf::from(cfg_path).parent()
        && !parent.as_os_str().is_empty()
    {
        return Some(parent.join("plugins.json"));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("herdr/plugins.json"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/herdr/plugins.json"))
}

fn is_tilish_enabled() -> bool {
    let Some(path) = herdr_plugins_json_path() else {
        return false;
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return false;
    };
    is_plugin_enabled_in_json(&raw, "herdr-tilish")
}

#[must_use]
pub fn is_plugin_enabled_in_json(raw: &str, plugin_id: &str) -> bool {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return false;
    };
    val.as_array().is_some_and(|arr| {
        arr.iter().any(|entry| {
            entry.get("plugin_id").and_then(serde_json::Value::as_str) == Some(plugin_id)
                && entry
                    .get("enabled")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_toml_overrides_preserve_defaults() {
        let toml_str = r#"
[features]
zoxide = false

[tools]
editor = "nvim"

[launch]
diff_target = "tab"

[layout]
pane_strategy = "tilish"
"#;
        let cfg: LauncherConfig = toml::from_str(toml_str).unwrap();
        assert!(!cfg.features.zoxide);
        assert!(cfg.features.ripgrep_search);
        assert_eq!(cfg.tools.editor, "nvim");
        assert_eq!(cfg.tools.diff_tool, "hunk");
        assert_eq!(cfg.launch.diff_target, LaunchTarget::Tab);
        assert_eq!(cfg.launch.git_ui_target, LaunchTarget::Popup);
        assert_eq!(cfg.layout.pane_strategy, PaneStrategy::Tilish);
        assert!(cfg.uses_tilish());
    }

    #[test]
    fn detects_enabled_tilish_in_plugins_json() {
        let json = r#"[{"plugin_id":"herdr-tilish","enabled":true}]"#;
        assert!(is_plugin_enabled_in_json(json, "herdr-tilish"));
        let disabled = r#"[{"plugin_id":"herdr-tilish","enabled":false}]"#;
        assert!(!is_plugin_enabled_in_json(disabled, "herdr-tilish"));
    }

    #[test]
    fn deserializes_declarative_projects() {
        let toml_str = r#"
[[projects]]
name = "api"
path = "~/Projects/api"
startup_command = "cargo watch -x run"
spawn_agent = "claude api-agent"
"#;
        let cfg: LauncherConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(cfg.projects.len(), 1);
        assert_eq!(cfg.projects[0].name, "api");
        assert_eq!(
            cfg.projects[0].startup_command.as_deref(),
            Some("cargo watch -x run")
        );
        assert_eq!(
            cfg.projects[0].spawn_agent.as_deref(),
            Some("claude api-agent")
        );
    }

    #[test]
    fn deserializes_snippets() {
        let toml_str = r#"
[[snippets]]
title = "Review diff"
body = "Review uncommitted changes in {git_root} for bugs."
category = "agent"
auto_submit = true
"#;
        let cfg: LauncherConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(cfg.snippets.len(), 1);
        assert_eq!(cfg.snippets[0].title, "Review diff");
        assert!(cfg.snippets[0].auto_submit);
    }

    #[test]
    fn deserializes_custom_sources() {
        let toml_str = r#"
[[custom_sources]]
name = "k8s-pods"
icon = "☸"
list_command = "kubectl get pods -A --no-headers"
preview_command = "kubectl describe pod -n {0} {1}"
action_command = "kubectl logs -f -n {0} {1}"
target = "pane"
"#;
        let cfg: LauncherConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(cfg.custom_sources.len(), 1);
        assert_eq!(cfg.custom_sources[0].name, "k8s-pods");
        assert_eq!(cfg.custom_sources[0].target, LaunchTarget::Pane);
    }
}

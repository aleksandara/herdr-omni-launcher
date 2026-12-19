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

/// How multi-target actions are presented in the `Ctrl+K` Actions popover.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionMenuStyle {
    /// Group multi-target actions under a `›` submenu (single-target items stay flat).
    #[default]
    Submenu,
    /// Show every target as a separate row in the Actions popover.
    Flat,
}

/// One or more [`LaunchTarget`] values (first is the default).
///
/// Accepts either a single string (`"pane"`) or a list (`["pane", "tab", "popup"]`) in TOML.
/// A single target automatically collapses to a direct action with no submenu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetList(Vec<LaunchTarget>);

impl TargetList {
    #[must_use]
    pub fn new(targets: Vec<LaunchTarget>) -> Self {
        let mut dedup = Vec::new();
        for t in targets {
            if !dedup.contains(&t) {
                dedup.push(t);
            }
        }
        if dedup.is_empty() {
            dedup.push(LaunchTarget::Popup);
        }
        Self(dedup)
    }

    #[must_use]
    pub fn default_target(&self) -> LaunchTarget {
        self.0.first().copied().unwrap_or_default()
    }

    #[must_use]
    pub fn as_slice(&self) -> &[LaunchTarget] {
        &self.0
    }
}

impl<'de> Deserialize<'de> for TargetList {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum OneOrMany {
            One(LaunchTarget),
            Many(Vec<LaunchTarget>),
        }

        match OneOrMany::deserialize(deserializer)? {
            OneOrMany::One(t) => Ok(Self::new(vec![t])),
            OneOrMany::Many(v) => Ok(Self::new(v)),
        }
    }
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
    pub tabs: TabsConfig,
    pub features: FeaturesConfig,
    pub tools: ToolsConfig,
    pub launch: LaunchConfig,
    pub layout: LayoutConfig,
    pub custom_actions: Vec<CustomActionConfig>,
    pub projects: Vec<ProjectConfig>,
    pub snippets: Vec<SnippetConfig>,
    pub custom_sources: Vec<CustomSourceConfig>,
    /// Populated when `config.toml` exists but failed to parse.
    #[serde(skip)]
    pub load_warning: Option<String>,
}

/// Tab visibility, ordering, and default startup tab (`[tabs]` in `config.toml`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TabsConfig {
    /// Optional explicit allowlist and order of visible tabs
    /// (e.g. `["all", "commands", "agents", "files", "git"]`).
    pub enabled: Option<Vec<String>>,
    /// Optional blocklist of tabs to hide (e.g. `["hosts", "processes"]`).
    pub disabled: Vec<String>,
    /// Optional default tab when launching without `--tab`.
    pub default: Option<String>,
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
    pub default_agent: String,
}

impl Default for ToolsConfig {
    fn default() -> Self {
        Self {
            editor: "auto".to_string(),
            diff_tool: "auto".to_string(),
            git_ui: "auto".to_string(),
            file_browser: "auto".to_string(),
            finder: "auto".to_string(),
            grep: "auto".to_string(),
            default_agent: "claude".to_string(),
        }
    }
}

/// Concrete tool commands and binary availability resolved once at startup.
#[derive(Clone, Debug)]
pub struct ResolvedTools {
    pub editor: String,
    /// `Some(bin)` for an external diff viewer (e.g. `hunk`), or `None` for built-in `git diff | less -R`.
    pub diff_tool: Option<String>,
    /// `Some(bin)` if a git TUI (e.g. `lazygit`) is configured or detected, `None` otherwise.
    pub git_ui: Option<String>,
    /// `Some(bin)` if a terminal file manager (e.g. `yazi`) is configured or detected, `None` otherwise.
    pub file_browser: Option<String>,
    pub finder: String,
    pub grep: String,
    pub default_agent: String,
    pub has_gh: bool,
    pub has_docker: bool,
    pub has_zoxide: bool,
}

impl Default for ResolvedTools {
    fn default() -> Self {
        Self {
            editor: "vi".to_string(),
            diff_tool: None,
            git_ui: None,
            file_browser: None,
            finder: "native".to_string(),
            grep: "native".to_string(),
            default_agent: "claude".to_string(),
            has_gh: false,
            has_docker: false,
            has_zoxide: false,
        }
    }
}

impl ResolvedTools {
    /// Human-readable label for the active diff viewer.
    #[must_use]
    pub fn diff_label(&self) -> &str {
        self.diff_tool.as_deref().unwrap_or("git diff")
    }

    /// Resolve configured tool preferences against `$VISUAL`/`$EDITOR` and `$PATH`.
    #[must_use]
    pub fn resolve(tools: &ToolsConfig) -> Self {
        Self::resolve_with(tools, command_exists)
    }

    /// Deterministic resolver accepting a custom binary-existence predicate (used in tests).
    #[must_use]
    pub fn resolve_with<F>(tools: &ToolsConfig, exists: F) -> Self
    where
        F: Fn(&str) -> bool,
    {
        let editor = resolve_editor(&tools.editor, &exists);
        let diff_tool = resolve_diff_tool(&tools.diff_tool, &exists);
        let git_ui = resolve_optional_tool(&tools.git_ui, &["lazygit", "tig", "gitui"], &exists);
        let file_browser = resolve_optional_tool(
            &tools.file_browser,
            &["yazi", "spf", "lf", "ranger", "nnn"],
            &exists,
        );
        let finder = resolve_finder(&tools.finder, &exists);
        let grep = resolve_grep(&tools.grep, &exists);
        let default_agent = if tools.default_agent.trim().is_empty() {
            "claude".to_string()
        } else {
            tools.default_agent.trim().to_string()
        };

        Self {
            editor,
            diff_tool,
            git_ui,
            file_browser,
            finder,
            grep,
            default_agent,
            has_gh: exists("gh"),
            has_docker: exists("docker"),
            has_zoxide: exists("zoxide"),
        }
    }
}

fn is_auto(val: &str) -> bool {
    let t = val.trim();
    t.is_empty() || t.eq_ignore_ascii_case("auto")
}

fn is_disabled_tool(val: &str) -> bool {
    let t = val.trim();
    t.eq_ignore_ascii_case("none")
        || t.eq_ignore_ascii_case("off")
        || t.eq_ignore_ascii_case("false")
}

fn resolve_editor<F: Fn(&str) -> bool>(configured: &str, exists: &F) -> String {
    if !is_auto(configured) {
        return configured.trim().to_string();
    }
    for env_key in ["VISUAL", "EDITOR"] {
        if let Ok(val) = std::env::var(env_key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && exists(trimmed) {
                return trimmed.to_string();
            }
        }
    }
    for candidate in ["nvim", "vim", "nano", "vi"] {
        if exists(candidate) {
            return candidate.to_string();
        }
    }
    "vi".to_string()
}

fn resolve_diff_tool<F: Fn(&str) -> bool>(configured: &str, exists: &F) -> Option<String> {
    let trimmed = configured.trim();
    if is_disabled_tool(trimmed) || trimmed.eq_ignore_ascii_case("git") {
        return None;
    }
    if is_auto(trimmed) {
        return exists("hunk").then(|| "hunk".to_string());
    }
    Some(trimmed.to_string())
}

fn resolve_optional_tool<F: Fn(&str) -> bool>(
    configured: &str,
    candidates: &[&str],
    exists: &F,
) -> Option<String> {
    let trimmed = configured.trim();
    if is_disabled_tool(trimmed) {
        return None;
    }
    if is_auto(trimmed) {
        return candidates
            .iter()
            .find(|c| exists(c))
            .map(|c| (*c).to_string());
    }
    Some(trimmed.to_string())
}

fn resolve_finder<F: Fn(&str) -> bool>(configured: &str, exists: &F) -> String {
    if !is_auto(configured) {
        return configured.trim().to_string();
    }
    if exists("fd") {
        "fd".to_string()
    } else if exists("fdfind") {
        "fdfind".to_string()
    } else {
        "native".to_string()
    }
}

fn resolve_grep<F: Fn(&str) -> bool>(configured: &str, exists: &F) -> String {
    if !is_auto(configured) {
        return configured.trim().to_string();
    }
    if exists("rg") {
        "rg".to_string()
    } else {
        "native".to_string()
    }
}

/// Check whether `cmd` (taking its first whitespace-delimited binary token) is executable in `$PATH`.
#[must_use]
pub fn command_exists(cmd: &str) -> bool {
    let Some(bin) = cmd.split_whitespace().next() else {
        return false;
    };
    let bin_path = Path::new(bin);
    if bin_path.components().count() > 1 {
        return is_executable_file(bin_path);
    }
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| is_executable_file(&dir.join(bin)))
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct LaunchConfig {
    pub menu: ActionMenuStyle,
    pub diff: TargetList,
    pub git_ui: TargetList,
    pub editor: TargetList,
    pub browser: TargetList,
    pub popup_commands: TargetList,
    pub agent: TargetList,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        use LaunchTarget::{Pane, Popup, Tab};
        Self {
            menu: ActionMenuStyle::Submenu,
            diff: TargetList::new(vec![Popup, Pane, Tab]),
            git_ui: TargetList::new(vec![Popup, Pane, Tab]),
            editor: TargetList::new(vec![Pane, Tab, Popup]),
            browser: TargetList::new(vec![Pane, Tab, Popup]),
            popup_commands: TargetList::new(vec![Popup, Pane, Tab]),
            agent: TargetList::new(vec![Pane, Tab]),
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
        match toml::from_str::<Self>(&raw) {
            Ok(cfg) => cfg,
            Err(err) => {
                let first_line = err
                    .to_string()
                    .lines()
                    .next()
                    .unwrap_or("invalid TOML")
                    .to_string();
                Self {
                    load_warning: Some(format!(
                        "config.toml parse error (using defaults): {first_line}"
                    )),
                    ..Self::default()
                }
            }
        }
    }

    /// Resolve configured tool preferences against `$VISUAL`/`$EDITOR` and `$PATH`.
    #[must_use]
    pub fn resolve_tools(&self) -> ResolvedTools {
        ResolvedTools::resolve(&self.tools)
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

#[must_use]
pub fn config_file_path() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("HERDR_PLUGIN_CONFIG_DIR")
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir).join("config.toml"));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(
            PathBuf::from(xdg).join("herdr/plugins/config/herdr-omni-launcher/config.toml"),
        );
    }
    std::env::var_os("HOME").map(|h| {
        PathBuf::from(h).join(".config/herdr/plugins/config/herdr-omni-launcher/config.toml")
    })
}

/// Commented default configuration template printed by `--print-default-config` / `--init-config`.
pub const DEFAULT_CONFIG_TEMPLATE: &str = r#"# herdr-omni-launcher configuration
# Location: ~/.config/herdr/plugins/config/herdr-omni-launcher/config.toml
# Every section and field is optional; omit anything you want to keep at its default.

[tabs]
# Optional explicit allowlist and order of visible tabs:
# Valid names: "all", "commands", "agents", "files", "search", "history", "git", "hosts", "processes", "sources"
# enabled = ["all", "commands", "agents", "files", "search", "git"]
#
# Or simply hide specific tabs while keeping the rest in default order:
# disabled = ["hosts", "processes"]
#
# Default tab when opening without `--tab`:
# default = "all"

[features]
zoxide = true
home_search = true
ripgrep_search = true
shell_history = true
remote_hosts = true
processes = true
bat_preview = true
mru_ranking = true

[tools]
# "auto" detects installed tools and falls back gracefully with zero extra dependencies.
# Set any tool to an explicit command name, or "none" to hide optional TUI actions.
editor = "auto"          # $VISUAL -> $EDITOR -> nvim/vim/nano/vi (or e.g. "fresh", "hx")
diff_tool = "auto"       # hunk if installed, otherwise built-in `git diff | less -R`
git_ui = "auto"          # lazygit / tig / gitui if installed (or "none")
file_browser = "auto"    # yazi / spf / lf / ranger / nnn if installed (or "none")
finder = "auto"          # fd / fdfind if installed, otherwise pure-Rust walker ("native")
grep = "auto"            # rg if installed, otherwise pure-Rust search ("native")
default_agent = "claude" # default agent kind for spawn/PR/issue actions

[launch]
# "submenu" (default): group multi-target actions under a › submenu in Ctrl+K
# "flat": list every target as a separate row
menu = "submenu"
# Each field accepts a single target ("popup" | "pane" | "tab") or a list (first = default).
# A single target collapses automatically with no submenu (saves one Enter).
diff = ["popup", "pane", "tab"]
git_ui = ["popup", "pane", "tab"]
editor = ["pane", "tab", "popup"]
browser = ["pane", "tab", "popup"]
popup_commands = ["popup", "pane", "tab"]
agent = ["pane", "tab"]

[layout]
pane_strategy = "auto" # "auto" | "tilish" | "split_right" | "split_down"
tilish_action = "herdr-tilish.new-pane"

# Add custom context-aware actions:
# [[custom_actions]]
# label = "Open in yazi"
# command = "yazi {dir}"
# contexts = ["dir"]   # "file" | "dir" | "git" | "pane" | "command" | "all"
# target = "pane"      # "popup" | "pane" | "tab"

# Declarative project workspaces with optional startup recipes:
# [[projects]]
# name = "my-api"
# path = "~/Projects/my-api"
# startup_command = "cargo watch -x run"
# spawn_agent = "claude api-agent"

# Reusable prompt / command snippets:
# [[snippets]]
# title = "Review diff"
# body = "Review uncommitted changes in {git_root} for bugs and edge cases."
# category = "agent"
# auto_submit = true

# User-defined external data sources (enables the "Sources" tab):
# [[custom_sources]]
# name = "k8s-pods"
# icon = "☸"
# list_command = "kubectl get pods -A --no-headers"
# preview_command = "kubectl describe pod -n {0} {1}"
# action_command = "kubectl logs -f -n {0} {1}"
# target = "pane"
"#;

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
menu = "flat"
diff = "tab"
editor = ["pane", "tab"]

[layout]
pane_strategy = "tilish"
"#;
        let cfg: LauncherConfig = toml::from_str(toml_str).unwrap();
        assert!(!cfg.features.zoxide);
        assert!(cfg.features.ripgrep_search);
        assert_eq!(cfg.tools.editor, "nvim");
        assert_eq!(cfg.tools.diff_tool, "auto");
        assert_eq!(cfg.launch.menu, ActionMenuStyle::Flat);
        assert_eq!(cfg.launch.diff.default_target(), LaunchTarget::Tab);
        assert_eq!(cfg.launch.diff.as_slice(), &[LaunchTarget::Tab]);
        assert_eq!(
            cfg.launch.editor.as_slice(),
            &[LaunchTarget::Pane, LaunchTarget::Tab]
        );
        assert_eq!(cfg.launch.git_ui.default_target(), LaunchTarget::Popup);
        assert_eq!(cfg.layout.pane_strategy, PaneStrategy::Tilish);
        assert!(cfg.uses_tilish());
    }

    #[test]
    fn default_config_template_parses_cleanly() {
        let cfg: LauncherConfig = toml::from_str(DEFAULT_CONFIG_TEMPLATE).unwrap();
        assert_eq!(cfg.tools.editor, "auto");
        assert_eq!(cfg.tools.diff_tool, "auto");
        assert_eq!(cfg.tools.default_agent, "claude");
    }

    #[test]
    fn invalid_config_file_records_load_warning() {
        let path =
            std::env::temp_dir().join(format!("herdr-omni-bad-cfg-{}.toml", std::process::id()));
        std::fs::write(&path, "[tabs\nbroken = true").unwrap();
        let cfg = LauncherConfig::load_from(&path);
        let _ = std::fs::remove_file(&path);
        assert!(cfg.load_warning.is_some());
    }

    #[test]
    fn resolved_tools_falls_back_cleanly_when_no_optional_tools_installed() {
        let tools = ToolsConfig::default();
        let resolved = ResolvedTools::resolve_with(&tools, |_| false);
        assert_eq!(resolved.editor, "vi");
        assert_eq!(resolved.diff_tool, None);
        assert_eq!(resolved.diff_label(), "git diff");
        assert_eq!(resolved.git_ui, None);
        assert_eq!(resolved.file_browser, None);
        assert_eq!(resolved.finder, "native");
        assert_eq!(resolved.grep, "native");
        assert!(!resolved.has_gh);
        assert!(!resolved.has_docker);
        assert!(!resolved.has_zoxide);
    }

    #[test]
    fn resolved_tools_detects_installed_tools_and_respects_overrides() {
        let tools = ToolsConfig {
            git_ui: "none".to_string(),
            diff_tool: "auto".to_string(),
            ..ToolsConfig::default()
        };
        let resolved = ResolvedTools::resolve_with(&tools, |bin| {
            matches!(
                bin,
                "hunk" | "lazygit" | "yazi" | "fd" | "rg" | "gh" | "docker" | "zoxide"
            )
        });
        assert_eq!(resolved.diff_tool.as_deref(), Some("hunk"));
        assert_eq!(resolved.git_ui, None); // explicitly disabled via "none"
        assert_eq!(resolved.file_browser.as_deref(), Some("yazi"));
        assert_eq!(resolved.finder, "fd");
        assert_eq!(resolved.grep, "rg");
        assert!(resolved.has_gh);
        assert!(resolved.has_docker);
        assert!(resolved.has_zoxide);
    }

    #[test]
    fn deserializes_tabs_config() {
        let toml_str = r#"
[tabs]
enabled = ["agents", "files", "git"]
disabled = ["hosts"]
default = "agents"
"#;
        let cfg: LauncherConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(
            cfg.tabs.enabled.as_deref(),
            Some(&["agents".to_string(), "files".to_string(), "git".to_string()][..])
        );
        assert_eq!(cfg.tabs.disabled, vec!["hosts".to_string()]);
        assert_eq!(cfg.tabs.default.as_deref(), Some("agents"));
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

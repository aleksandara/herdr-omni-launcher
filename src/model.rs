//! Core extensible data model for `herdr-omni-launcher`.

use crate::config::{LaunchTarget, LauncherConfig, ResolvedTools};
use crate::herdr::HerdrClient;
use clap::ValueEnum;
use std::path::PathBuf;

/// Top-level launcher tabs.
///
/// To add a new tab:
/// 1. Add a variant here and in [`TabId::ALL`].
/// 2. Implement a provider in `src/providers/`.
/// 3. Register it in `src/providers/mod.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ValueEnum)]
pub enum TabId {
    All,
    Commands,
    Agents,
    Files,
    Search,
    History,
    Git,
    Hosts,
    Processes,
    Sources,
}

impl TabId {
    pub const ALL: [TabId; 10] = [
        TabId::All,
        TabId::Commands,
        TabId::Agents,
        TabId::Files,
        TabId::Search,
        TabId::History,
        TabId::Git,
        TabId::Hosts,
        TabId::Processes,
        TabId::Sources,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            TabId::All => "All",
            TabId::Commands => "Commands",
            TabId::Agents => "Agents",
            TabId::Files => "Files",
            TabId::Search => "Search",
            TabId::History => "History",
            TabId::Git => "Git",
            TabId::Hosts => "Hosts",
            TabId::Processes => "Processes",
            TabId::Sources => "Sources",
        }
    }

    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            TabId::All => "✦",
            TabId::Commands => "⌘",
            TabId::Agents => "🤖",
            TabId::Files => "📄",
            TabId::Search => "🔎",
            TabId::History => "🕘",
            TabId::Git => "🌿",
            TabId::Hosts => "🌐",
            TabId::Processes => "⚙",
            TabId::Sources => "⚡",
        }
    }

    #[must_use]
    pub fn from_config_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "all" => Some(TabId::All),
            "commands" | "cmd" | "cmds" => Some(TabId::Commands),
            "agents" | "agent" => Some(TabId::Agents),
            "files" | "file" => Some(TabId::Files),
            "search" | "grep" | "rg" => Some(TabId::Search),
            "history" | "hist" => Some(TabId::History),
            "git" => Some(TabId::Git),
            "hosts" | "host" | "ssh" => Some(TabId::Hosts),
            "processes" | "process" | "ports" => Some(TabId::Processes),
            "sources" | "source" => Some(TabId::Sources),
            _ => None,
        }
    }

    #[must_use]
    fn is_feature_enabled(self, cfg: &LauncherConfig) -> bool {
        match self {
            TabId::Search => cfg.features.ripgrep_search,
            TabId::History => cfg.features.shell_history,
            TabId::Hosts => cfg.features.remote_hosts,
            TabId::Processes => cfg.features.processes,
            TabId::Sources => !cfg.custom_sources.is_empty(),
            _ => true,
        }
    }

    #[must_use]
    pub fn enabled_tabs(cfg: &LauncherConfig) -> Vec<TabId> {
        let disabled: Vec<TabId> = cfg
            .tabs
            .disabled
            .iter()
            .filter_map(|s| Self::from_config_name(s))
            .collect();

        let base: Vec<TabId> = if let Some(list) = &cfg.tabs.enabled {
            let mut out = Vec::new();
            for name in list {
                if let Some(tab) = Self::from_config_name(name)
                    && !out.contains(&tab)
                {
                    out.push(tab);
                }
            }
            if out.is_empty() {
                TabId::ALL.to_vec()
            } else {
                out
            }
        } else {
            TabId::ALL.to_vec()
        };

        let tabs: Vec<TabId> = base
            .into_iter()
            .filter(|t| t.is_feature_enabled(cfg) && !disabled.contains(t))
            .collect();

        if tabs.is_empty() {
            vec![TabId::All]
        } else {
            tabs
        }
    }

    #[must_use]
    pub fn default_tab(cfg: &LauncherConfig) -> Self {
        let enabled = Self::enabled_tabs(cfg);
        if let Some(name) = &cfg.tabs.default
            && let Some(tab) = Self::from_config_name(name)
            && enabled.contains(&tab)
        {
            return tab;
        }
        enabled.into_iter().next().unwrap_or(TabId::All)
    }

    #[must_use]
    pub fn is_enabled(self, cfg: &LauncherConfig) -> bool {
        Self::enabled_tabs(cfg).contains(&self)
    }

    #[must_use]
    pub fn next_enabled(self, cfg: &LauncherConfig) -> Self {
        let tabs = Self::enabled_tabs(cfg);
        if let Some(pos) = tabs.iter().position(|&t| t == self) {
            return tabs[(pos + 1) % tabs.len()];
        }
        tabs.into_iter().next().unwrap_or(TabId::All)
    }

    #[must_use]
    pub fn prev_enabled(self, cfg: &LauncherConfig) -> Self {
        let tabs = Self::enabled_tabs(cfg);
        if let Some(pos) = tabs.iter().position(|&t| t == self) {
            return tabs[(pos + tabs.len() - 1) % tabs.len()];
        }
        tabs.into_iter().next().unwrap_or(TabId::All)
    }
}

/// Sub-bar modes for the `Files` tab (mirrors `C-b C-p` + `Home`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ValueEnum)]
pub enum FileSubMode {
    Files,
    Dirs,
    GitRoot,
    Zoxide,
    Home,
    All,
}

impl FileSubMode {
    pub const ALL: [FileSubMode; 6] = [
        FileSubMode::Files,
        FileSubMode::Dirs,
        FileSubMode::GitRoot,
        FileSubMode::Zoxide,
        FileSubMode::Home,
        FileSubMode::All,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            FileSubMode::Files => "Files",
            FileSubMode::Dirs => "Dirs",
            FileSubMode::GitRoot => "Git Root",
            FileSubMode::Zoxide => "Zoxide",
            FileSubMode::Home => "Home",
            FileSubMode::All => "All",
        }
    }

    #[must_use]
    pub const fn shortcut_hint(self) -> &'static str {
        match self {
            FileSubMode::Files => "^f",
            FileSubMode::Dirs => "^d",
            FileSubMode::GitRoot => "^g",
            FileSubMode::Zoxide => "^x",
            FileSubMode::Home => "^o",
            FileSubMode::All => "^a",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            FileSubMode::Files => FileSubMode::Dirs,
            FileSubMode::Dirs => FileSubMode::GitRoot,
            FileSubMode::GitRoot => FileSubMode::Zoxide,
            FileSubMode::Zoxide => FileSubMode::Home,
            FileSubMode::Home => FileSubMode::All,
            FileSubMode::All => FileSubMode::Files,
        }
    }

    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            FileSubMode::Files => FileSubMode::All,
            FileSubMode::Dirs => FileSubMode::Files,
            FileSubMode::GitRoot => FileSubMode::Dirs,
            FileSubMode::Zoxide => FileSubMode::GitRoot,
            FileSubMode::Home => FileSubMode::Zoxide,
            FileSubMode::All => FileSubMode::Home,
        }
    }

    #[must_use]
    pub fn is_enabled(self, cfg: &LauncherConfig, tools: &ResolvedTools) -> bool {
        match self {
            FileSubMode::Zoxide => {
                cfg.features.zoxide && (tools.has_zoxide || !cfg.projects.is_empty())
            }
            FileSubMode::Home => cfg.features.home_search,
            _ => true,
        }
    }

    #[must_use]
    pub fn enabled_modes(cfg: &LauncherConfig, tools: &ResolvedTools) -> Vec<FileSubMode> {
        FileSubMode::ALL
            .into_iter()
            .filter(|m| m.is_enabled(cfg, tools))
            .collect()
    }

    #[must_use]
    pub fn next_enabled(self, cfg: &LauncherConfig, tools: &ResolvedTools) -> Self {
        let mut cur = self.next();
        while !cur.is_enabled(cfg, tools) && cur != self {
            cur = cur.next();
        }
        cur
    }

    #[must_use]
    pub fn prev_enabled(self, cfg: &LauncherConfig, tools: &ResolvedTools) -> Self {
        let mut cur = self.prev();
        while !cur.is_enabled(cfg, tools) && cur != self {
            cur = cur.prev();
        }
        cur
    }
}

/// Sub-bar modes for the `Git` tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GitSubMode {
    All,
    Status,
    Branches,
    Commits,
    Worktrees,
    Stashes,
    PullRequests,
    Issues,
}

impl GitSubMode {
    pub const ALL: [GitSubMode; 8] = [
        GitSubMode::All,
        GitSubMode::Status,
        GitSubMode::Branches,
        GitSubMode::Commits,
        GitSubMode::Worktrees,
        GitSubMode::Stashes,
        GitSubMode::PullRequests,
        GitSubMode::Issues,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            GitSubMode::All => "All",
            GitSubMode::Status => "Status",
            GitSubMode::Branches => "Branches",
            GitSubMode::Commits => "Commits",
            GitSubMode::Worktrees => "Worktrees",
            GitSubMode::Stashes => "Stashes",
            GitSubMode::PullRequests => "PRs",
            GitSubMode::Issues => "Issues",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            GitSubMode::All => GitSubMode::Status,
            GitSubMode::Status => GitSubMode::Branches,
            GitSubMode::Branches => GitSubMode::Commits,
            GitSubMode::Commits => GitSubMode::Worktrees,
            GitSubMode::Worktrees => GitSubMode::Stashes,
            GitSubMode::Stashes => GitSubMode::PullRequests,
            GitSubMode::PullRequests => GitSubMode::Issues,
            GitSubMode::Issues => GitSubMode::All,
        }
    }

    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            GitSubMode::All => GitSubMode::Issues,
            GitSubMode::Status => GitSubMode::All,
            GitSubMode::Branches => GitSubMode::Status,
            GitSubMode::Commits => GitSubMode::Branches,
            GitSubMode::Worktrees => GitSubMode::Commits,
            GitSubMode::Stashes => GitSubMode::Worktrees,
            GitSubMode::PullRequests => GitSubMode::Stashes,
            GitSubMode::Issues => GitSubMode::PullRequests,
        }
    }
    #[must_use]
    pub const fn is_enabled(self, tools: &ResolvedTools) -> bool {
        match self {
            GitSubMode::PullRequests | GitSubMode::Issues => tools.has_gh,
            _ => true,
        }
    }

    #[must_use]
    pub fn enabled_modes(tools: &ResolvedTools) -> Vec<GitSubMode> {
        GitSubMode::ALL
            .into_iter()
            .filter(|m| m.is_enabled(tools))
            .collect()
    }

    #[must_use]
    pub fn next_enabled(self, tools: &ResolvedTools) -> Self {
        let mut cur = self.next();
        while !cur.is_enabled(tools) && cur != self {
            cur = cur.next();
        }
        cur
    }

    #[must_use]
    pub fn prev_enabled(self, tools: &ResolvedTools) -> Self {
        let mut cur = self.prev();
        while !cur.is_enabled(tools) && cur != self {
            cur = cur.prev();
        }
        cur
    }
}

/// Sub-bar modes for the `Processes` tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProcessSubMode {
    All,
    Ports,
    Running,
    Containers,
}

impl ProcessSubMode {
    pub const ALL: [ProcessSubMode; 4] = [
        ProcessSubMode::All,
        ProcessSubMode::Ports,
        ProcessSubMode::Running,
        ProcessSubMode::Containers,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            ProcessSubMode::All => "All",
            ProcessSubMode::Ports => "Listening Ports",
            ProcessSubMode::Running => "Processes",
            ProcessSubMode::Containers => "Docker",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            ProcessSubMode::All => ProcessSubMode::Ports,
            ProcessSubMode::Ports => ProcessSubMode::Running,
            ProcessSubMode::Running => ProcessSubMode::Containers,
            ProcessSubMode::Containers => ProcessSubMode::All,
        }
    }

    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            ProcessSubMode::All => ProcessSubMode::Containers,
            ProcessSubMode::Ports => ProcessSubMode::All,
            ProcessSubMode::Running => ProcessSubMode::Ports,
            ProcessSubMode::Containers => ProcessSubMode::Running,
        }
    }

    #[must_use]
    pub const fn is_enabled(self, tools: &ResolvedTools) -> bool {
        match self {
            ProcessSubMode::Containers => tools.has_docker,
            _ => true,
        }
    }

    #[must_use]
    pub fn enabled_modes(tools: &ResolvedTools) -> Vec<ProcessSubMode> {
        ProcessSubMode::ALL
            .into_iter()
            .filter(|m| m.is_enabled(tools))
            .collect()
    }

    #[must_use]
    pub fn next_enabled(self, tools: &ResolvedTools) -> Self {
        let mut cur = self.next();
        while !cur.is_enabled(tools) && cur != self {
            cur = cur.next();
        }
        cur
    }

    #[must_use]
    pub fn prev_enabled(self, tools: &ResolvedTools) -> Self {
        let mut cur = self.prev();
        while !cur.is_enabled(tools) && cur != self {
            cur = cur.prev();
        }
        cur
    }
}

/// Semantic kind of a launcher item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Workspace,
    Tab,
    Pane,
    Agent,
    File,
    Dir,
    Project,
    Command,
    PluginAction,
    Snippet,
    GitFile,
    GitBranch,
    GitCommit,
    GitWorktree,
    GitStash,
    GitDiffExpr,
    GitHubPr,
    GitHubIssue,
    SearchMatch,
    HistoryCmd,
    Host,
    Port,
    Process,
    Container,
    Session,
    CustomSourceItem,
}

/// Visual tone for status indicators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusTone {
    Normal,
    Blocked,
    Working,
    Done,
    Idle,
    Accent,
    Muted,
}

/// Typed payload carried by each [`LauncherItem`] for action execution and previewing.
#[derive(Clone, Debug)]
pub enum ItemPayload {
    File {
        path: PathBuf,
        display_path: String,
    },
    Dir {
        path: PathBuf,
        display_path: String,
    },
    Project {
        name: String,
        path: PathBuf,
        startup_command: Option<String>,
        spawn_agent: Option<String>,
    },
    Workspace {
        workspace_id: String,
        cwd: PathBuf,
    },
    Tab {
        tab_id: String,
        workspace_id: String,
        cwd: Option<PathBuf>,
    },
    Pane {
        pane_id: String,
        workspace_id: String,
        cwd: PathBuf,
    },
    Command {
        action_name: String,
        command_type: String,
        shell_command: Option<String>,
        plugin_action: Option<(String, String)>,
        herdr_subcommand: Option<Vec<String>>,
        description: String,
    },
    GitFile {
        path: PathBuf,
        rel_path: String,
        status_code: String,
        staged: bool,
        git_root: PathBuf,
    },
    GitBranch {
        name: String,
        git_root: PathBuf,
    },
    GitCommit {
        hash: String,
        summary: String,
        git_root: PathBuf,
    },
    GitWorktree {
        path: PathBuf,
        branch: String,
    },
    GitStash {
        reference: String,
        summary: String,
        git_root: PathBuf,
    },
    GitDiffExpr {
        expr: String,
        git_root: PathBuf,
    },
    GitHubPr {
        number: u64,
        title: String,
        branch: String,
        author: String,
        url: String,
        is_draft: bool,
        body: String,
        git_root: PathBuf,
    },
    GitHubIssue {
        number: u64,
        title: String,
        author: String,
        url: String,
        labels: Vec<String>,
        body: String,
        git_root: PathBuf,
    },
    SearchMatch {
        path: PathBuf,
        rel_path: String,
        line_num: usize,
    },
    HistoryCmd {
        command: String,
    },
    Snippet {
        title: String,
        body: String,
        auto_submit: bool,
    },
    Host {
        id: String,
        label: String,
        target: String,
    },
    Port {
        port: u16,
        pid: String,
        process: String,
        address: String,
    },
    Process {
        pid: String,
        ppid: String,
        cpu: String,
        mem: String,
        user: String,
        name: String,
        command: String,
    },
    Container {
        id: String,
        name: String,
        image: String,
        status: String,
        state: String,
        ports: String,
    },
    Session {
        name: String,
        running: bool,
        is_default: bool,
    },
    CustomSourceItem {
        source_idx: usize,
        raw_line: String,
        fields: Vec<String>,
    },
}

/// A single row in the launcher list.
#[derive(Clone, Debug)]
pub struct LauncherItem {
    pub id: String,
    pub kind: ItemKind,
    pub title: String,
    pub subtitle: String,
    pub meta: String,
    pub shortcut: Option<String>,
    /// Indentation depth (0 = workspace, 1 = tab, 2 = pane/agent).
    pub indent: u16,
    /// Tree node key for collapsible Workspace/Tab groups in Agents view.
    pub tree_key: Option<String>,
    /// Parent tree keys (if any parent is collapsed, this row is hidden when query is empty).
    pub parent_keys: Vec<String>,
    pub has_children: bool,
    pub is_focused: bool,
    pub status_glyph: Option<&'static str>,
    pub status_tone: StatusTone,
    pub icon: String,
    pub icon_color: Option<(u8, u8, u8)>,
    pub search_extra: String,
    pub score_boost: i32,
    pub payload: ItemPayload,
}

/// Action available for an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    // File & Dir actions
    PasteToPane,
    OpenEditorIn(LaunchTarget),
    OpenBrowserIn(LaunchTarget),
    CreateTabInDir,
    CreateWorkspaceInDir,
    NewPaneInDir,
    SplitPaneRightInDir,
    SplitPaneDownInDir,
    PivotCwd,
    OpenProject,
    CopyPath,

    // Agents / Herdr hierarchy actions
    FocusTarget,
    ToggleCollapse,
    ApproveAgent,
    DenyAgent,
    SendYesToAgent,
    InterruptAgent,
    PromptAgent,
    SendPaneOutputToAgent,
    SpawnAgent(LaunchTarget),
    CloseTarget,
    CopyId,
    CopyCwd,
    ZoomPane,
    MovePaneToNewTab,
    MovePaneToNewWorkspace,
    SwapPane(&'static str),
    OpenHostInNewTab,
    ReconnectHost,
    ListRemoteAgents,

    // Command actions
    RunCommand,
    RunPopupCommandIn(LaunchTarget),
    RunCommandInPane,
    RunCommandInNewPane,
    PasteSnippet { submit: bool },
    CopyCommand,

    // Git actions
    CheckoutBranch,
    OpenLazygitIn(LaunchTarget),
    OpenHunkFileDiffIn(LaunchTarget),
    OpenHunkStagedDiffIn(LaunchTarget),
    OpenHunkWorkingDiffIn(LaunchTarget),
    CompareWithHunkIn(LaunchTarget),
    OpenHunkCommitShowIn(LaunchTarget),
    CreateHerdrWorktree,
    OpenHerdrWorktree,
    RemoveHerdrWorktree,
    ApplyStash,
    PopStash,
    DropStash,
    OpenGitHubWeb,
    CheckoutPrWorktree,
    SpawnAgentForGitHubItem,
    OpenPortUrl,
    CopyPortOrUrl,
    KillPortProcess { force: bool },
    KillProcess { force: bool },
    CopyPid,
    DockerExecIn(LaunchTarget),
    DockerLogsIn(LaunchTarget),
    DockerToggle { restart: bool },
    AttachSession,
    StopSession,
    DeleteSession,
    PasteGitValue,
    RunCustomSourceAction(LaunchTarget),
    CustomAction(usize),
}

/// An entry in the Actions Popover (either a direct leaf action or a submenu group).
#[derive(Clone, Debug)]
pub struct ActionEntry {
    pub kind: ActionKind,
    pub label: String,
    pub shortcut: &'static str,
    #[allow(dead_code)]
    pub icon: &'static str,
    pub is_default: bool,
    /// Non-empty when this entry opens a target/option submenu (`›`).
    pub children: Vec<ActionEntry>,
}

impl ActionEntry {
    #[must_use]
    pub fn leaf(
        kind: ActionKind,
        label: impl Into<String>,
        shortcut: &'static str,
        icon: &'static str,
        is_default: bool,
    ) -> Self {
        Self {
            kind,
            label: label.into(),
            shortcut,
            icon,
            is_default,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn is_group(&self) -> bool {
        !self.children.is_empty()
    }
}

/// Optional sigil scope filter activated by typing a prefix character on an empty query
/// (inspired by `herdr-bar`: `@`, `!`, `%`, `$`, `>`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScopeFilter {
    #[default]
    None,
    Agents,
    Blocked,
    Panes,
    Shells,
    Commands,
    Staged,
    Unstaged,
}

impl ScopeFilter {
    #[must_use]
    pub const fn badge(self) -> Option<&'static str> {
        match self {
            ScopeFilter::None => None,
            ScopeFilter::Agents => Some("@ agents"),
            ScopeFilter::Blocked => Some("! needs you"),
            ScopeFilter::Panes => Some("% panes"),
            ScopeFilter::Shells => Some("$ shells"),
            ScopeFilter::Commands => Some("> commands"),
            ScopeFilter::Staged => Some("+ staged"),
            ScopeFilter::Unstaged => Some("~ unstaged"),
        }
    }

    #[must_use]
    pub fn from_sigil(tab: TabId, ch: char) -> Option<Self> {
        match (tab, ch) {
            (TabId::All | TabId::Agents, '@') => Some(ScopeFilter::Agents),
            (TabId::All | TabId::Agents, '!') => Some(ScopeFilter::Blocked),
            (TabId::All | TabId::Agents, '%') => Some(ScopeFilter::Panes),
            (TabId::All | TabId::Agents, '$') => Some(ScopeFilter::Shells),
            (TabId::All, '>') => Some(ScopeFilter::Commands),
            (TabId::Git, '+') => Some(ScopeFilter::Staged),
            (TabId::Git, '~') => Some(ScopeFilter::Unstaged),
            _ => None,
        }
    }

    #[must_use]
    pub fn matches(self, item: &LauncherItem) -> bool {
        match self {
            ScopeFilter::None => true,
            ScopeFilter::Agents => item.kind == ItemKind::Agent,
            ScopeFilter::Blocked => item.status_tone == StatusTone::Blocked,
            ScopeFilter::Panes => matches!(item.kind, ItemKind::Pane | ItemKind::Agent),
            ScopeFilter::Shells => item.kind == ItemKind::Pane,
            ScopeFilter::Commands => {
                matches!(item.kind, ItemKind::Command | ItemKind::PluginAction)
            }
            ScopeFilter::Staged => matches!(
                item.payload,
                ItemPayload::GitFile { staged: true, .. }
            ),
            ScopeFilter::Unstaged => matches!(
                item.payload,
                ItemPayload::GitFile { staged: false, .. }
            ),
        }
    }
}

/// Shared runtime context resolved at startup.
#[derive(Clone, Debug)]
pub struct AppContext {
    pub client: HerdrClient,
    pub config: LauncherConfig,
    pub tools: ResolvedTools,
    pub caller_pane_id: Option<String>,
    pub caller_workspace_id: Option<String>,
    pub cwd: PathBuf,
    pub git_root: Option<PathBuf>,
    pub home_dir: PathBuf,
    pub is_agent_pane: bool,
    pub query_line: Option<usize>,
}

impl AppContext {
    #[must_use]
    pub fn discover() -> Self {
        let client = HerdrClient::from_env();
        let config = LauncherConfig::load();
        let tools = config.resolve_tools();
        let (pane_id, cwd, is_agent_pane) = client.current_pane_context();
        let git_root = find_git_root(&cwd);
        let home_dir = std::env::var_os("HOME").map_or_else(|| cwd.clone(), PathBuf::from);

        Self {
            caller_workspace_id: client.caller_workspace_id.clone(),
            caller_pane_id: pane_id,
            client,
            config,
            tools,
            cwd,
            git_root,
            home_dir,
            is_agent_pane,
            query_line: None,
        }
    }
}

#[must_use]
pub fn find_git_root(dir: &std::path::Path) -> Option<PathBuf> {
    let mut cur = Some(dir);
    while let Some(d) = cur {
        if d.join(".git").exists() {
            return Some(d.to_path_buf());
        }
        cur = d.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_filter_parses_sigils_per_tab() {
        assert_eq!(
            ScopeFilter::from_sigil(TabId::Agents, '@'),
            Some(ScopeFilter::Agents)
        );
        assert_eq!(
            ScopeFilter::from_sigil(TabId::Agents, '!'),
            Some(ScopeFilter::Blocked)
        );
        assert_eq!(
            ScopeFilter::from_sigil(TabId::All, '>'),
            Some(ScopeFilter::Commands)
        );
        assert_eq!(
            ScopeFilter::from_sigil(TabId::Git, '+'),
            Some(ScopeFilter::Staged)
        );
        assert_eq!(ScopeFilter::from_sigil(TabId::Files, '@'), None);
    }

    #[test]
    fn tabs_config_supports_allowlist_blocklist_ordering_and_default() {
        let mut cfg = LauncherConfig::default();
        cfg.tabs.enabled = Some(vec![
            "git".into(),
            "agents".into(),
            "files".into(),
            "hosts".into(),
        ]);
        cfg.tabs.disabled = vec!["hosts".into()];
        cfg.tabs.default = Some("agents".into());

        let tabs = TabId::enabled_tabs(&cfg);
        assert_eq!(tabs, vec![TabId::Git, TabId::Agents, TabId::Files]);
        assert_eq!(TabId::default_tab(&cfg), TabId::Agents);
        assert_eq!(TabId::Git.next_enabled(&cfg), TabId::Agents);
        assert_eq!(TabId::Files.next_enabled(&cfg), TabId::Git);
        assert_eq!(TabId::Git.prev_enabled(&cfg), TabId::Files);
    }

    #[test]
    fn tabs_config_never_returns_empty_tab_list() {
        let mut cfg = LauncherConfig::default();
        cfg.tabs.disabled = TabId::ALL
            .iter()
            .map(|t| t.label().to_ascii_lowercase())
            .collect();
        assert_eq!(TabId::enabled_tabs(&cfg), vec![TabId::All]);
    }

    #[test]
    fn sub_modes_hide_optional_tools_when_unavailable() {
        let cfg = LauncherConfig::default();
        let plain = ResolvedTools::default();
        assert!(!FileSubMode::Zoxide.is_enabled(&cfg, &plain));
        assert!(!GitSubMode::PullRequests.is_enabled(&plain));
        assert!(!GitSubMode::Issues.is_enabled(&plain));
        assert!(!ProcessSubMode::Containers.is_enabled(&plain));
    }
}

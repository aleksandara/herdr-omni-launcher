//! Core extensible data model for `herdr-omni-launcher`.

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
    Files,
    Search,
    History,
    Agents,
    Git,
    Hosts,
}

impl TabId {
    pub const ALL: [TabId; 8] = [
        TabId::All,
        TabId::Commands,
        TabId::Files,
        TabId::Search,
        TabId::History,
        TabId::Agents,
        TabId::Git,
        TabId::Hosts,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            TabId::All => "All",
            TabId::Commands => "Commands",
            TabId::Files => "Files",
            TabId::Search => "Search",
            TabId::History => "History",
            TabId::Agents => "Agents",
            TabId::Git => "Git",
            TabId::Hosts => "Hosts",
        }
    }

    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            TabId::All => "✦",
            TabId::Commands => "⌘",
            TabId::Files => "📄",
            TabId::Search => "🔎",
            TabId::History => "🕘",
            TabId::Agents => "🤖",
            TabId::Git => "🌿",
            TabId::Hosts => "🌐",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            TabId::All => TabId::Commands,
            TabId::Commands => TabId::Files,
            TabId::Files => TabId::Search,
            TabId::Search => TabId::History,
            TabId::History => TabId::Agents,
            TabId::Agents => TabId::Git,
            TabId::Git => TabId::Hosts,
            TabId::Hosts => TabId::All,
        }
    }

    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            TabId::All => TabId::Hosts,
            TabId::Commands => TabId::All,
            TabId::Files => TabId::Commands,
            TabId::Search => TabId::Files,
            TabId::History => TabId::Search,
            TabId::Agents => TabId::History,
            TabId::Git => TabId::Agents,
            TabId::Hosts => TabId::Git,
        }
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
}

/// Sub-bar modes for the `Git` tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GitSubMode {
    All,
    Status,
    Branches,
    Commits,
    Worktrees,
}

impl GitSubMode {
    pub const ALL: [GitSubMode; 5] = [
        GitSubMode::All,
        GitSubMode::Status,
        GitSubMode::Branches,
        GitSubMode::Commits,
        GitSubMode::Worktrees,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            GitSubMode::All => "All",
            GitSubMode::Status => "Status",
            GitSubMode::Branches => "Branches",
            GitSubMode::Commits => "Commits",
            GitSubMode::Worktrees => "Worktrees",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            GitSubMode::All => GitSubMode::Status,
            GitSubMode::Status => GitSubMode::Branches,
            GitSubMode::Branches => GitSubMode::Commits,
            GitSubMode::Commits => GitSubMode::Worktrees,
            GitSubMode::Worktrees => GitSubMode::All,
        }
    }

    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            GitSubMode::All => GitSubMode::Worktrees,
            GitSubMode::Status => GitSubMode::All,
            GitSubMode::Branches => GitSubMode::Status,
            GitSubMode::Commits => GitSubMode::Branches,
            GitSubMode::Worktrees => GitSubMode::Commits,
        }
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
    Command,
    PluginAction,
    GitFile,
    GitBranch,
    GitCommit,
    GitWorktree,
    SearchMatch,
    HistoryCmd,
    Host,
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
    SearchMatch {
        path: PathBuf,
        rel_path: String,
        line_num: usize,
    },
    HistoryCmd {
        command: String,
    },
    Host {
        id: String,
        label: String,
        target: String,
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
    pub search_extra: String,
    pub score_boost: i32,
    pub payload: ItemPayload,
}

/// Action available for an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    // File & Dir actions
    PasteToPane,
    OpenFreshNewPaneRight,
    OpenFreshNewPaneDown,
    OpenFreshNewTab,
    OpenYaziNewPane,
    CreateTabInDir,
    CreateWorkspaceInDir,
    SplitPaneRightInDir,
    SplitPaneDownInDir,
    CopyPath,

    // Agents / Herdr hierarchy actions
    FocusTarget,
    ToggleCollapse,
    ApproveAgent,
    SendYesToAgent,
    InterruptAgent,
    CloseTarget,
    CopyId,
    CopyCwd,
    OpenHostInNewTab,

    // Command actions
    RunCommand,
    RunCommandInPane,
    RunCommandInNewPane,
    CopyCommand,

    // Git actions
    CheckoutBranch,
    OpenLazygit,
    OpenHunkFileDiff,
    OpenHunkStagedDiff,
    OpenHunkWorkingDiff,
    CompareWithHunk,
    OpenHunkCommitShow,
    PasteGitValue,
}

/// An entry in the Actions Popover.
#[derive(Clone, Debug)]
pub struct ActionEntry {
    pub kind: ActionKind,
    pub label: String,
    pub shortcut: &'static str,
    pub icon: &'static str,
    pub is_default: bool,
}

/// Shared runtime context resolved at startup.
#[derive(Clone, Debug)]
pub struct AppContext {
    pub client: HerdrClient,
    pub caller_pane_id: Option<String>,
    pub caller_workspace_id: Option<String>,
    pub cwd: PathBuf,
    pub git_root: Option<PathBuf>,
    pub home_dir: PathBuf,
    pub is_agent_pane: bool,
}

impl AppContext {
    #[must_use]
    pub fn discover() -> Self {
        let client = HerdrClient::from_env();
        let (pane_id, cwd, is_agent_pane) = client.current_pane_context();
        let git_root = find_git_root(&cwd);
        let home_dir = std::env::var_os("HOME").map_or_else(|| cwd.clone(), PathBuf::from);

        Self {
            caller_workspace_id: client.caller_workspace_id.clone(),
            caller_pane_id: pane_id,
            client,
            cwd,
            git_root,
            home_dir,
            is_agent_pane,
        }
    }
}

fn find_git_root(dir: &std::path::Path) -> Option<PathBuf> {
    let mut cur = Some(dir);
    while let Some(d) = cur {
        if d.join(".git").exists() {
            return Some(d.to_path_buf());
        }
        cur = d.parent();
    }
    None
}

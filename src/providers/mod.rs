//! Provider registry and `All` tab aggregator.

pub mod agents;
pub mod commands;
pub mod files;
pub mod git;

use crate::model::{AppContext, FileSubMode, GitSubMode, LauncherItem, TabId};

/// Load items for a given tab + sub-mode.
#[must_use]
pub fn load_tab(
    ctx: &AppContext,
    tab: TabId,
    file_mode: FileSubMode,
    git_mode: GitSubMode,
) -> Vec<LauncherItem> {
    match tab {
        TabId::Agents => agents::load_agents(ctx),
        TabId::Files => files::load_files(ctx, file_mode),
        TabId::Commands => commands::load_commands(ctx),
        TabId::Git => git::load_git(ctx, git_mode),
        TabId::All => load_all(ctx),
    }
}

/// Unified `All` tab: Agents/Workspaces + Commands + Git + Files (local + Zoxide).
#[must_use]
pub fn load_all(ctx: &AppContext) -> Vec<LauncherItem> {
    let mut out = Vec::new();
    // Keep flat indentation in `All` so heterogeneous results align cleanly.
    for mut item in agents::load_agents(ctx) {
        item.indent = 0;
        item.parent_keys.clear();
        out.push(item);
    }
    out.extend(commands::load_commands(ctx));
    out.extend(git::load_git(ctx, GitSubMode::Status));
    out.extend(git::load_git(ctx, GitSubMode::Branches));
    out.extend(files::load_files(ctx, FileSubMode::Zoxide));
    out.extend(files::load_files(ctx, FileSubMode::Files));
    out
}

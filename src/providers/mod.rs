//! Provider registry and `All` tab aggregator.

pub mod agents;
pub mod commands;
pub mod files;
pub mod git;
pub mod history;
pub mod hosts;
pub mod processes;
pub mod search;
pub mod sources;
pub mod tasks;

use crate::model::{AppContext, FileSubMode, GitSubMode, LauncherItem, ProcessSubMode, TabId};

/// Load items for a given tab + sub-mode.
#[must_use]
pub fn load_tab(
    ctx: &AppContext,
    tab: TabId,
    file_mode: FileSubMode,
    git_mode: GitSubMode,
    process_mode: ProcessSubMode,
    source_idx: usize,
    query: &str,
) -> Vec<LauncherItem> {
    match tab {
        TabId::Agents => agents::load_agents(ctx),
        TabId::Files => files::load_files(ctx, file_mode),
        TabId::Search => search::load_search(ctx, query),
        TabId::History => history::load_history(ctx),
        TabId::Commands => commands::load_commands(ctx),
        TabId::Git => git::load_git(ctx, git_mode),
        TabId::Hosts => hosts::load_hosts(ctx),
        TabId::Processes => processes::load_processes(ctx, process_mode),
        TabId::Sources => sources::load_custom_source(ctx, source_idx),
        TabId::All => load_all(ctx),
    }
}

/// Fast batch for the unified `All` tab (everything except slow `lsof` listening ports).
#[must_use]
pub fn load_all_fast(ctx: &AppContext) -> Vec<LauncherItem> {
    std::thread::scope(|s| {
        let h_agents = s.spawn(|| agents::load_agents(ctx));
        let h_cmds = s.spawn(|| commands::load_commands(ctx));
        let h_git_st = s.spawn(|| git::load_git(ctx, GitSubMode::Status));
        let h_git_br = s.spawn(|| git::load_git(ctx, GitSubMode::Branches));
        let h_zox = s.spawn(|| {
            if ctx.config.features.zoxide && ctx.tools.has_zoxide {
                files::load_files(ctx, FileSubMode::Zoxide)
            } else {
                files::load_configured_projects(ctx)
            }
        });
        let h_files = s.spawn(|| files::load_files(ctx, FileSubMode::Files));

        let mut out = Vec::new();
        for mut item in h_agents.join().unwrap_or_default() {
            item.indent = 0;
            item.parent_keys.clear();
            item.has_children = false;
            item.tree_key = None;
            out.push(item);
        }
        out.extend(h_cmds.join().unwrap_or_default());
        out.extend(h_git_st.join().unwrap_or_default());
        out.extend(h_git_br.join().unwrap_or_default());
        out.extend(h_zox.join().unwrap_or_default());
        out.extend(h_files.join().unwrap_or_default());
        out
    })
}

/// Unified `All` tab: Agents/Workspaces + Commands + Listening Ports + Git + Files (local + Zoxide), loaded in parallel.
#[must_use]
pub fn load_all(ctx: &AppContext) -> Vec<LauncherItem> {
    std::thread::scope(|s| {
        let h_fast = s.spawn(|| load_all_fast(ctx));
        let h_ports = s.spawn(|| processes::load_processes(ctx, ProcessSubMode::Ports));
        let mut out = h_fast.join().unwrap_or_default();
        out.extend(h_ports.join().unwrap_or_default());
        out
    })
}

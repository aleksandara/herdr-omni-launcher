//! `herdr-omni-launcher` — Extensible omni-launcher for Herdr.

mod actions;
mod ansi;
mod app;
mod config;
mod fuzzy;
mod herdr;
mod model;
mod mru;
mod preview;
mod providers;
mod theme;
mod ui;

use anyhow::Result;
use clap::Parser;
use model::{FileSubMode, TabId};
use std::process::Command;

#[derive(Debug, Parser)]
#[command(name = "herdr-omni-launcher", version, about)]
struct Cli {
    /// Initial tab to open
    #[arg(long, value_enum, default_value_t = TabId::All)]
    tab: TabId,

    /// Initial sub-mode when opening on the Files tab
    #[arg(long, value_enum, default_value_t = FileSubMode::Files)]
    files_mode: FileSubMode,

    /// Disable the right-hand preview pane on startup
    #[arg(long)]
    no_preview: bool,

    /// Ask Herdr to open the launcher popup pane (used by plugin actions)
    #[arg(long)]
    open: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.open {
        let bin = std::env::var("HERDR_BIN_PATH")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "herdr".to_string());
        let entrypoint = match cli.tab {
            TabId::All => "launcher",
            TabId::Commands => "commands",
            TabId::Agents => "agents",
            TabId::Files => "files",
            TabId::Search => "search",
            TabId::History => "history",
            TabId::Git => "git",
            TabId::Hosts => "hosts",
            TabId::Processes => "processes",
            TabId::Sources => "sources",
        };
        let status = Command::new(bin)
            .args([
                "plugin",
                "pane",
                "open",
                "--plugin",
                "herdr-omni-launcher",
                "--entrypoint",
                entrypoint,
                "--focus",
            ])
            .status()?;
        if !status.success() {
            anyhow::bail!("herdr plugin pane open failed with {status}");
        }
        return Ok(());
    }

    let mut app = app::App::new(cli.tab, cli.files_mode, !cli.no_preview);
    app.run()
}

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
    /// Initial tab to open (overrides `[tabs].default` in config.toml)
    #[arg(long, value_enum)]
    tab: Option<TabId>,

    /// Initial sub-mode when opening on the Files tab
    #[arg(long, value_enum, default_value_t = FileSubMode::Files)]
    files_mode: FileSubMode,

    /// Disable the right-hand preview pane on startup
    #[arg(long)]
    no_preview: bool,

    /// Ask Herdr to open the launcher popup pane (used by plugin actions)
    #[arg(long)]
    open: bool,

    /// Print the documented default config.toml to stdout and exit
    #[arg(long)]
    print_default_config: bool,

    /// Create a starter config.toml at the default plugin config path if missing
    #[arg(long)]
    init_config: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.print_default_config {
        print!("{}", config::DEFAULT_CONFIG_TEMPLATE);
        return Ok(());
    }

    if cli.init_config {
        let path = config::config_file_path().ok_or_else(|| {
            anyhow::anyhow!("Could not determine config directory ($HOME / $XDG_CONFIG_HOME)")
        })?;
        if path.exists() {
            println!("Config already exists: {}", path.display());
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, config::DEFAULT_CONFIG_TEMPLATE)?;
        println!("Wrote starter config to {}", path.display());
        return Ok(());
    }

    if cli.open {
        let bin = std::env::var("HERDR_BIN_PATH")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "herdr".to_string());
        let entrypoint = match cli.tab {
            None | Some(TabId::All) => "launcher",
            Some(TabId::Commands) => "commands",
            Some(TabId::Agents) => "agents",
            Some(TabId::Files) => "files",
            Some(TabId::Search) => "search",
            Some(TabId::History) => "history",
            Some(TabId::Git) => "git",
            Some(TabId::Hosts) => "hosts",
            Some(TabId::Processes) => "processes",
            Some(TabId::Sources) => "sources",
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

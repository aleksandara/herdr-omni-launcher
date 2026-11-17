//! Files & Directories provider (mirrors `C-b C-p` + new `Home` sub-bar).
//!
//! Uses `fd` and `zoxide` under the hood and renders natively in Rust.

use crate::model::{AppContext, FileSubMode, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MAX_HOME_ENTRIES: usize = 25_000;
const MAX_LOCAL_ENTRIES: usize = 15_000;

/// Load file/directory items for the requested [`FileSubMode`].
#[must_use]
pub fn load_files(ctx: &AppContext, mode: FileSubMode) -> Vec<LauncherItem> {
    match mode {
        FileSubMode::Files => run_fd(
            &ctx.cwd,
            &["-H", "--type", "f", "--exclude", ".git"],
            MAX_LOCAL_ENTRIES,
            false,
            false,
        ),
        FileSubMode::Dirs => run_fd(
            &ctx.cwd,
            &["-H", "--type", "d", "--exclude", ".git"],
            MAX_LOCAL_ENTRIES,
            true,
            false,
        ),
        FileSubMode::GitRoot => {
            let Some(root) = &ctx.git_root else {
                return Vec::new();
            };
            run_fd(
                root,
                &["-H", "--type", "f", "--exclude", ".git"],
                MAX_LOCAL_ENTRIES,
                false,
                false,
            )
        }
        FileSubMode::Zoxide => load_zoxide(ctx),
        FileSubMode::Home => run_fd(
            &ctx.home_dir,
            &[
                "-H",
                "--max-depth",
                "6",
                "--exclude",
                ".git",
                "--exclude",
                "node_modules",
                "--exclude",
                ".cache",
                "--exclude",
                "Library/Caches",
                "--exclude",
                ".Trash",
            ],
            MAX_HOME_ENTRIES,
            false,
            true,
        ),
        FileSubMode::All => run_fd(
            &ctx.cwd,
            &["-H", "--no-ignore", "--type", "f", "--exclude", "node_modules"],
            MAX_LOCAL_ENTRIES,
            false,
            false,
        ),
    }
}

fn run_fd(
    base_dir: &Path,
    args: &[&str],
    limit: usize,
    force_dir: bool,
    is_home: bool,
) -> Vec<LauncherItem> {
    let mut cmd = Command::new("fd");
    cmd.args(args)
        .current_dir(base_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let Ok(mut child) = cmd.spawn() else {
        return Vec::new();
    };
    let Some(stdout) = child.stdout.take() else {
        return Vec::new();
    };

    let reader = BufReader::new(stdout);
    let mut items = Vec::new();

    for line in reader.lines().map_while(Result::ok) {
        let rel = line.trim().trim_end_matches('/');
        if rel.is_empty() {
            continue;
        }
        let full_path = base_dir.join(rel);
        let is_dir = force_dir || line.ends_with('/') || full_path.is_dir();
        let display = if is_home {
            format!("~/{rel}")
        } else {
            rel.to_string()
        };

        let file_name = Path::new(rel)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(rel)
            .to_string();

        items.push(LauncherItem {
            id: format!("path:{}", full_path.display()),
            kind: if is_dir { ItemKind::Dir } else { ItemKind::File },
            title: display.clone(),
            subtitle: file_name,
            meta: if is_dir { "dir".into() } else { ext_label(rel) },
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: if is_dir {
                StatusTone::Accent
            } else {
                StatusTone::Normal
            },
            icon: if is_dir { "📁" } else { "📄" }.to_string(),
            icon_color: None,
            search_extra: full_path.to_string_lossy().to_string(),
            score_boost: 0,
            payload: if is_dir {
                ItemPayload::Dir {
                    path: full_path,
                    display_path: display,
                }
            } else {
                ItemPayload::File {
                    path: full_path,
                    display_path: display,
                }
            },
        });

        if items.len() >= limit {
            let _ = child.kill();
            break;
        }
    }

    let _ = child.wait();
    items
}

fn load_zoxide(ctx: &AppContext) -> Vec<LauncherItem> {
    let Ok(output) = Command::new("zoxide").args(["query", "-l"]).output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let home_str = ctx.home_dir.to_string_lossy();
    let stdout = String::from_utf8_lossy(&output.stdout);

    stdout
        .lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            let raw = line.trim();
            if raw.is_empty() {
                return None;
            }
            let path = PathBuf::from(raw);
            let display = raw
                .strip_prefix(home_str.as_ref())
                .map_or_else(|| raw.to_string(), |r| format!("~{r}"));
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(raw)
                .to_string();

            Some(LauncherItem {
                id: format!("zoxide:{raw}"),
                kind: ItemKind::Dir,
                title: display.clone(),
                subtitle: name,
                meta: "zoxide".to_string(),
                shortcut: None,
                indent: 0,
                tree_key: None,
                parent_keys: Vec::new(),
                has_children: false,
                is_focused: false,
                status_glyph: None,
                status_tone: StatusTone::Accent,
                icon: "⚡".to_string(),
                icon_color: None,
                search_extra: raw.to_string(),
                score_boost: (50_i32).saturating_sub(idx as i32).max(0),
                payload: ItemPayload::Dir {
                    path,
                    display_path: display,
                },
            })
        })
        .collect()
}

fn ext_label(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

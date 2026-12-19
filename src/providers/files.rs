//! Files & Directories provider (mirrors `C-b C-p` + new `Home` sub-bar).
//!
//! Uses `fd` and `zoxide` under the hood and renders natively in Rust.

use crate::model::{AppContext, FileSubMode, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_HOME_ENTRIES: usize = 25_000;
const MAX_LOCAL_ENTRIES: usize = 15_000;

const HOME_FD_BASE_ARGS: &[&str] = &[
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
];

/// Load file/directory items for the requested [`FileSubMode`].
#[must_use]
pub fn load_files(ctx: &AppContext, mode: FileSubMode) -> Vec<LauncherItem> {
    if !mode.is_enabled(&ctx.config, &ctx.tools) {
        return Vec::new();
    }
    let finder = ctx.tools.finder.as_str();
    match mode {
        FileSubMode::Files => find_entries(
            finder,
            &ctx.cwd,
            &["-H", "--type", "f", "--exclude", ".git"],
            MAX_LOCAL_ENTRIES,
            false,
            false,
            false,
        ),
        FileSubMode::Dirs => find_entries(
            finder,
            &ctx.cwd,
            &["-H", "--type", "d", "--exclude", ".git"],
            MAX_LOCAL_ENTRIES,
            true,
            false,
            false,
        ),
        FileSubMode::GitRoot => {
            let Some(root) = &ctx.git_root else {
                return Vec::new();
            };
            find_entries(
                finder,
                root,
                &["-H", "--type", "f", "--exclude", ".git"],
                MAX_LOCAL_ENTRIES,
                false,
                false,
                false,
            )
        }
        FileSubMode::Zoxide => load_zoxide(ctx),
        FileSubMode::Home => find_entries(
            finder,
            &ctx.home_dir,
            HOME_FD_BASE_ARGS,
            MAX_HOME_ENTRIES,
            false,
            true,
            false,
        ),
        FileSubMode::All => find_entries(
            finder,
            &ctx.cwd,
            &[
                "-H",
                "--no-ignore",
                "--type",
                "f",
                "--exclude",
                "node_modules",
            ],
            MAX_LOCAL_ENTRIES,
            false,
            false,
            true,
        ),
    }
}

pub type ActiveChild = Mutex<Option<(u64, Child)>>;

/// Live query-driven search for [`FileSubMode::Home`] that passes the query
/// directly to `fd --full-path --ignore-case` and supports cancellation.
#[must_use]
pub fn load_home_query(
    ctx: &AppContext,
    query: &str,
    cancel_gen: &AtomicU64,
    expected_gen: u64,
    active_child: &ActiveChild,
) -> Vec<LauncherItem> {
    if !FileSubMode::Home.is_enabled(&ctx.config, &ctx.tools) {
        return Vec::new();
    }
    let Some(pattern) = build_home_fd_pattern(query) else {
        return load_files(ctx, FileSubMode::Home);
    };
    let finder = ctx.tools.finder.as_str();
    if finder != "native" {
        let mut cmd = Command::new(finder);
        cmd.args(HOME_FD_BASE_ARGS)
            .args(["-p", "-i", "--", &pattern])
            .current_dir(&ctx.home_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Ok(mut child) = cmd.spawn()
            && let Some(stdout) = child.stdout.take()
        {
            if cancel_gen.load(Ordering::Relaxed) != expected_gen {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
            if let Ok(mut guard) = active_child.lock() {
                if let Some((_, mut prev)) = guard.take() {
                    let _ = prev.kill();
                    let _ = prev.wait();
                }
                *guard = Some((expected_gen, child));
            }
            return collect_fd_stdout_inner(
                stdout,
                &ctx.home_dir,
                MAX_HOME_ENTRIES,
                false,
                true,
                None,
                Some((cancel_gen, expected_gen, active_child)),
            );
        }
    }

    let tokens: Vec<String> = query
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    native_walk_inner(
        &ctx.home_dir,
        MAX_HOME_ENTRIES,
        6,
        false,
        true,
        true,
        &tokens,
    )
}

fn build_home_fd_pattern(query: &str) -> Option<String> {
    let raw_tokens: Vec<&str> = query.split_whitespace().filter(|t| !t.is_empty()).collect();
    match raw_tokens.len() {
        0 => None,
        1 => Some(escape_regex_literal(raw_tokens[0])),
        2 => {
            let a = escape_regex_literal(raw_tokens[0]);
            let b = escape_regex_literal(raw_tokens[1]);
            Some(format!("({a}.*{b}|{b}.*{a})"))
        }
        _ => raw_tokens
            .into_iter()
            .max_by_key(|t| t.len())
            .map(escape_regex_literal),
    }
}

fn escape_regex_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(
            ch,
            '\\' | '.' | '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn find_entries(
    finder: &str,
    base_dir: &Path,
    fd_args: &[&str],
    limit: usize,
    force_dir: bool,
    is_home: bool,
    dirs_only_false_include_all: bool,
) -> Vec<LauncherItem> {
    if finder != "native" {
        let mut cmd = Command::new(finder);
        cmd.args(fd_args)
            .current_dir(base_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Ok(mut child) = cmd.spawn()
            && let Some(stdout) = child.stdout.take()
        {
            return collect_fd_stdout(&mut child, stdout, base_dir, limit, force_dir, is_home);
        }
    }
    let max_depth = if is_home { 6 } else { 12 };
    native_walk(
        base_dir,
        limit,
        max_depth,
        force_dir,
        is_home,
        !dirs_only_false_include_all,
    )
}

fn collect_fd_stdout(
    child: &mut std::process::Child,
    stdout: std::process::ChildStdout,
    base_dir: &Path,
    limit: usize,
    force_dir: bool,
    is_home: bool,
) -> Vec<LauncherItem> {
    collect_fd_stdout_inner(
        stdout,
        base_dir,
        limit,
        force_dir,
        is_home,
        Some(child),
        None,
    )
}

fn collect_fd_stdout_inner(
    stdout: std::process::ChildStdout,
    base_dir: &Path,
    limit: usize,
    force_dir: bool,
    is_home: bool,
    mut direct_child: Option<&mut Child>,
    cancel: Option<(&AtomicU64, u64, &ActiveChild)>,
) -> Vec<LauncherItem> {
    let reader = BufReader::new(stdout);
    let mut items = Vec::new();

    for line in reader.lines().map_while(Result::ok) {
        if let Some((gen_atom, expected, _)) = cancel
            && gen_atom.load(Ordering::Relaxed) != expected
        {
            break;
        }
        let trimmed_slash = line.trim_end_matches('/');
        if trimmed_slash.is_empty() {
            continue;
        }
        let rel = trimmed_slash;
        let full_path = base_dir.join(rel);
        // Avoid up to 15,000 stat() calls when `fd` was already invoked with `--type f` or `--type d`.
        let is_dir = if force_dir {
            true
        } else if is_home {
            line.ends_with('/') || full_path.is_dir()
        } else {
            line.ends_with('/')
        };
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
            kind: if is_dir {
                ItemKind::Dir
            } else {
                ItemKind::File
            },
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
            if let Some(child) = direct_child.as_deref_mut() {
                let _ = child.kill();
            } else if let Some((_, expected_gen, active_child)) = cancel
                && let Ok(mut guard) = active_child.lock()
                && guard.as_ref().is_some_and(|(g, _)| *g == expected_gen)
                && let Some((_, mut child)) = guard.take()
            {
                let _ = child.kill();
                let _ = child.wait();
            }
            break;
        }
    }

    if let Some(child) = direct_child {
        let _ = child.wait();
    } else if let Some((_, expected_gen, active_child)) = cancel
        && let Ok(mut guard) = active_child.lock()
        && guard.as_ref().is_some_and(|(g, _)| *g == expected_gen)
        && let Some((_, mut child)) = guard.take()
    {
        let _ = child.kill();
        let _ = child.wait();
    }
    items
}

/// Build launcher items from user-configured `[[projects]]` in `config.toml`.
#[must_use]
pub fn load_configured_projects(ctx: &AppContext) -> Vec<LauncherItem> {
    ctx.config
        .projects
        .iter()
        .filter(|p| !p.path.trim().is_empty())
        .map(|p| {
            let expanded = if let Some(rest) = p.path.strip_prefix("~/") {
                ctx.home_dir.join(rest)
            } else if p.path == "~" {
                ctx.home_dir.clone()
            } else {
                PathBuf::from(&p.path)
            };
            let title = if p.name.trim().is_empty() {
                expanded
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&p.path)
                    .to_string()
            } else {
                p.name.clone()
            };
            let mut recipe_parts = Vec::new();
            if let Some(cmd) = &p.startup_command
                && !cmd.trim().is_empty()
            {
                recipe_parts.push(cmd.as_str());
            }
            if let Some(ag) = &p.spawn_agent
                && !ag.trim().is_empty()
            {
                recipe_parts.push(ag.as_str());
            }
            let subtitle = if recipe_parts.is_empty() {
                p.path.clone()
            } else {
                format!("{} · {}", p.path, recipe_parts.join(" + "))
            };
            LauncherItem {
                id: format!("project:{}", expanded.display()),
                kind: ItemKind::Project,
                title: title.clone(),
                subtitle,
                meta: "project".to_string(),
                shortcut: None,
                indent: 0,
                tree_key: None,
                parent_keys: Vec::new(),
                has_children: false,
                is_focused: false,
                status_glyph: Some("★"),
                status_tone: StatusTone::Accent,
                icon: "🚀".to_string(),
                icon_color: None,
                search_extra: format!("project {title} {}", p.path),
                score_boost: 60,
                payload: ItemPayload::Project {
                    name: title,
                    path: expanded,
                    startup_command: p.startup_command.clone(),
                    spawn_agent: p.spawn_agent.clone(),
                },
            }
        })
        .collect()
}

fn load_zoxide(ctx: &AppContext) -> Vec<LauncherItem> {
    let mut items = load_configured_projects(ctx);
    let Ok(output) = Command::new("zoxide").args(["query", "-l"]).output() else {
        return items;
    };
    if !output.status.success() {
        return items;
    }
    let home_str = ctx.home_dir.to_string_lossy();
    let home_clean = home_str.trim_end_matches('/');
    let stdout = String::from_utf8_lossy(&output.stdout);

    items.extend(stdout.lines().enumerate().filter_map(|(idx, line)| {
        let raw = line.trim_end_matches('\r');
        if raw.is_empty() {
            return None;
        }
        let path = PathBuf::from(raw);
        let display = if !home_clean.is_empty()
            && let Some(r) = raw.strip_prefix(home_clean)
            && (r.is_empty() || r.starts_with('/'))
        {
            if r.is_empty() {
                "~".to_string()
            } else {
                format!("~{r}")
            }
        } else {
            raw.to_string()
        };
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
    }));
    items
}

fn ext_label(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// Pure-Rust fallback directory walker used when `fd` is disabled or unavailable.
#[must_use]
pub fn native_walk(
    base_dir: &Path,
    limit: usize,
    max_depth: usize,
    dirs_only: bool,
    is_home: bool,
    skip_hidden_git: bool,
) -> Vec<LauncherItem> {
    native_walk_inner(
        base_dir,
        limit,
        max_depth,
        dirs_only,
        is_home,
        skip_hidden_git,
        &[],
    )
}

fn native_walk_inner(
    base_dir: &Path,
    limit: usize,
    max_depth: usize,
    dirs_only: bool,
    is_home: bool,
    skip_hidden_git: bool,
    query_tokens: &[String],
) -> Vec<LauncherItem> {
    let mut items = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = vec![(base_dir.to_path_buf(), 0)];

    while let Some((dir, depth)) = stack.pop() {
        if items.len() >= limit || depth > max_depth {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if items.len() >= limit {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name == "node_modules"
                || name == ".Trash"
                || (is_home && name == ".cache")
                || (skip_hidden_git && name == ".git")
            {
                continue;
            }
            let full = entry.path();
            if is_home && full.ends_with("Library/Caches") {
                continue;
            }
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            if is_dir && depth + 1 < max_depth {
                stack.push((full.clone(), depth + 1));
            }
            if dirs_only && !is_dir {
                continue;
            }
            if !dirs_only && is_dir && !is_home {
                continue;
            }
            let rel = full
                .strip_prefix(base_dir)
                .map_or_else(|_| name.clone(), |p| p.to_string_lossy().to_string());
            let display = if is_home {
                format!("~/{rel}")
            } else {
                rel.clone()
            };
            if !query_tokens.is_empty() {
                let lower = display.to_ascii_lowercase();
                if !query_tokens.iter().all(|t| lower.contains(t.as_str())) {
                    continue;
                }
            }
            items.push(LauncherItem {
                id: format!("path:{}", full.display()),
                kind: if is_dir {
                    ItemKind::Dir
                } else {
                    ItemKind::File
                },
                title: display.clone(),
                subtitle: name,
                meta: if is_dir {
                    "dir".into()
                } else {
                    ext_label(&rel)
                },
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
                search_extra: full.to_string_lossy().to_string(),
                score_boost: 0,
                payload: if is_dir {
                    ItemPayload::Dir {
                        path: full,
                        display_path: display,
                    }
                } else {
                    ItemPayload::File {
                        path: full,
                        display_path: display,
                    }
                },
            });
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_walk_lists_files_without_fd() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let items = native_walk(&root, 100, 3, false, false, true);
        assert!(items.iter().any(|i| i.title.ends_with("main.rs")));
    }

    #[test]
    fn build_home_fd_pattern_handles_single_two_and_many_tokens() {
        assert_eq!(build_home_fd_pattern("   "), None);
        assert_eq!(build_home_fd_pattern("toggl").as_deref(), Some("toggl"));
        assert_eq!(
            build_home_fd_pattern("Downloads Toggl").as_deref(),
            Some("(Downloads.*Toggl|Toggl.*Downloads)")
        );
        assert_eq!(
            build_home_fd_pattern("Downloads Toggl pdf").as_deref(),
            Some("Downloads")
        );
        assert_eq!(
            build_home_fd_pattern("report (1).pdf").as_deref(),
            Some(r"(report.*\(1\)\.pdf|\(1\)\.pdf.*report)")
        );
    }

    #[test]
    fn native_walk_query_filters_by_all_tokens() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let tokens = vec!["src".to_string(), "files.rs".to_string()];
        let items = native_walk_inner(root, 100, 4, false, true, true, &tokens);
        assert!(
            items
                .iter()
                .any(|i| i.title.ends_with("src/providers/files.rs"))
        );
        assert!(!items.iter().any(|i| i.title.ends_with("src/main.rs")));
    }
}

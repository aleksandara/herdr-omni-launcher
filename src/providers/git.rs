//! Git provider: status files, branches, recent commits, and worktrees.

use crate::model::{AppContext, GitSubMode, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Load git items for the requested [`GitSubMode`] in parallel.
#[must_use]
pub fn load_git(ctx: &AppContext, mode: GitSubMode) -> Vec<LauncherItem> {
    let Some(root) = &ctx.git_root else {
        return Vec::new();
    };
    if mode != GitSubMode::All {
        let mut items = Vec::new();
        match mode {
            GitSubMode::Status => load_status(root, &mut items),
            GitSubMode::Branches => load_branches(root, &mut items),
            GitSubMode::Worktrees => load_worktrees(root, &mut items),
            GitSubMode::Commits => load_commits(root, &mut items),
            GitSubMode::Stashes => load_stashes(root, &mut items),
            GitSubMode::All => {}
        }
        return items;
    }

    std::thread::scope(|s| {
        let h_st = s.spawn(|| {
            let mut v = Vec::new();
            load_status(root, &mut v);
            v
        });
        let h_br = s.spawn(|| {
            let mut v = Vec::new();
            load_branches(root, &mut v);
            v
        });
        let h_wt = s.spawn(|| {
            let mut v = Vec::new();
            load_worktrees(root, &mut v);
            v
        });
        let h_cm = s.spawn(|| {
            let mut v = Vec::new();
            load_commits(root, &mut v);
            v
        });
        let h_sh = s.spawn(|| {
            let mut v = Vec::new();
            load_stashes(root, &mut v);
            v
        });

        let mut items = h_st.join().unwrap_or_default();
        items.extend(h_br.join().unwrap_or_default());
        items.extend(h_wt.join().unwrap_or_default());
        items.extend(h_cm.join().unwrap_or_default());
        items.extend(h_sh.join().unwrap_or_default());
        items
    })
}

fn load_status(root: &Path, items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("git")
        .args(["status", "--porcelain=v1", "-uall"])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }

    let text = String::from_utf8_lossy(&out.stdout);
    parse_status_porcelain(root, &text, items);
}

pub fn parse_status_porcelain(root: &Path, text: &str, items: &mut Vec<LauncherItem>) {
    for line in text.lines() {
        if line.len() < 4 {
            continue;
        }
        let bytes = line.as_bytes();
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        let rel = line[3..].trim().trim_matches('"').to_string();
        let full = root.join(&rel);

        // Staged change (index column X)
        if x != ' ' && x != '?' {
            let code = x.to_string();
            let tone = match x {
                'A' => StatusTone::Done,
                'D' => StatusTone::Blocked,
                _ => StatusTone::Idle,
            };
            items.push(LauncherItem {
                id: format!("git_staged:{rel}"),
                kind: ItemKind::GitFile,
                title: rel.clone(),
                subtitle: format!("staged ({code})"),
                meta: format!("staged:{code}"),
                shortcut: None,
                indent: 0,
                tree_key: None,
                parent_keys: Vec::new(),
                has_children: false,
                is_focused: false,
                status_glyph: Some("✓"),
                status_tone: tone,
                icon: "🟢".to_string(),
            icon_color: None,
                search_extra: format!("staged index {code} {rel}"),
                score_boost: 35,
                payload: ItemPayload::GitFile {
                    path: full.clone(),
                    rel_path: rel.clone(),
                    status_code: code,
                    staged: true,
                    git_root: root.to_path_buf(),
                },
            });
        }

        // Unstaged / untracked change (working tree column Y)
        if y != ' ' {
            let code = if x == '?' && y == '?' {
                "??".to_string()
            } else {
                y.to_string()
            };
            let tone = match code.as_str() {
                "??" | "A" => StatusTone::Done,
                "D" => StatusTone::Blocked,
                _ => StatusTone::Working,
            };
            items.push(LauncherItem {
                id: format!("git_unstaged:{rel}"),
                kind: ItemKind::GitFile,
                title: rel.clone(),
                subtitle: if code == "??" {
                    "untracked".to_string()
                } else {
                    format!("unstaged ({code})")
                },
                meta: if code == "??" {
                    "untracked".to_string()
                } else {
                    format!("unstaged:{code}")
                },
                shortcut: None,
                indent: 0,
                tree_key: None,
                parent_keys: Vec::new(),
                has_children: false,
                is_focused: false,
                status_glyph: Some("●"),
                status_tone: tone,
                icon: "📝".to_string(),
            icon_color: None,
                search_extra: format!("unstaged working {code} {rel}"),
                score_boost: 30,
                payload: ItemPayload::GitFile {
                    path: full,
                    rel_path: rel,
                    status_code: code,
                    staged: false,
                    git_root: root.to_path_buf(),
                },
            });
        }
    }
}

fn load_branches(root: &Path, items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("git")
        .args([
            "branch",
            "--format=%(HEAD)|%(refname:short)|%(upstream:short)|%(subject)",
        ])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }

    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut parts = line.splitn(4, '|');
        let head = parts.next().unwrap_or("").trim();
        let name = parts.next().unwrap_or("").trim().to_string();
        let upstream = parts.next().unwrap_or("").trim();
        let subject = parts.next().unwrap_or("").trim();
        if name.is_empty() {
            continue;
        }
        let is_current = head == "*";

        items.push(LauncherItem {
            id: format!("git_branch:{name}"),
            kind: ItemKind::GitBranch,
            title: name.clone(),
            subtitle: if upstream.is_empty() {
                subject.to_string()
            } else {
                format!("→ {upstream}  {subject}")
            },
            meta: if is_current {
                "current".into()
            } else {
                "branch".into()
            },
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: is_current,
            status_glyph: if is_current { Some("★") } else { None },
            status_tone: if is_current {
                StatusTone::Accent
            } else {
                StatusTone::Normal
            },
            icon: "🌿".to_string(),
            icon_color: None,
            search_extra: format!("branch {name} {upstream} {subject}"),
            score_boost: if is_current { 25 } else { 10 },
            payload: ItemPayload::GitBranch {
                name,
                git_root: root.to_path_buf(),
            },
        });
    }
}

fn load_commits(root: &Path, items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("git")
        .args(["log", "-n", "40", "--format=%h|%s|%an|%ar"])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }

    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut parts = line.splitn(4, '|');
        let hash = parts.next().unwrap_or("").trim().to_string();
        let summary = parts.next().unwrap_or("").trim().to_string();
        let author = parts.next().unwrap_or("").trim();
        let rel_time = parts.next().unwrap_or("").trim();
        if hash.is_empty() {
            continue;
        }

        items.push(LauncherItem {
            id: format!("git_commit:{hash}"),
            kind: ItemKind::GitCommit,
            title: summary.clone(),
            subtitle: format!("{hash} · {author}"),
            meta: rel_time.to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Muted,
            icon: "◉".to_string(),
            icon_color: None,
            search_extra: format!("commit {hash} {author} {summary}"),
            score_boost: 0,
            payload: ItemPayload::GitCommit {
                hash,
                summary,
                git_root: root.to_path_buf(),
            },
        });
    }
}

fn load_worktrees(root: &Path, items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("git")
        .args(["worktree", "list", "--porcelain"])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }

    let mut cur_path: Option<PathBuf> = None;
    let mut cur_branch = String::new();

    let flush = |path: Option<PathBuf>, branch: String, items: &mut Vec<LauncherItem>| {
        let Some(p) = path else {
            return;
        };
        let label = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("worktree")
            .to_string();
        let b = if branch.is_empty() {
            "detached".to_string()
        } else {
            branch
        };
        items.push(LauncherItem {
            id: format!("git_wt:{}", p.display()),
            kind: ItemKind::GitWorktree,
            title: label,
            subtitle: p.to_string_lossy().to_string(),
            meta: b.clone(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Accent,
            icon: "🌲".to_string(),
            icon_color: None,
            search_extra: format!("worktree {b} {}", p.display()),
            score_boost: 15,
            payload: ItemPayload::GitWorktree { path: p, branch: b },
        });
    };

    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if line.is_empty() {
            flush(cur_path.take(), std::mem::take(&mut cur_branch), items);
        } else if let Some(rest) = line.strip_prefix("worktree ") {
            cur_path = Some(PathBuf::from(rest.trim()));
        } else if let Some(rest) = line.strip_prefix("branch ") {
            cur_branch = rest
                .trim()
                .strip_prefix("refs/heads/")
                .unwrap_or(rest.trim())
                .to_string();
        }
    }
    flush(cur_path.take(), cur_branch, items);
}

fn load_stashes(root: &Path, items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("git")
        .args(["stash", "list", "--format=%gd%x09%gs"])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    parse_stash_list(root, &String::from_utf8_lossy(&out.stdout), items);
}

pub fn parse_stash_list(root: &Path, text: &str, items: &mut Vec<LauncherItem>) {
    for line in text.lines() {
        let mut parts = line.splitn(2, '\t');
        let Some(reference) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let summary = parts.next().map_or("", str::trim);
        items.push(LauncherItem {
            id: format!("git_stash:{reference}"),
            kind: ItemKind::GitStash,
            title: summary.to_string(),
            subtitle: reference.to_string(),
            meta: "stash".to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Idle,
            icon: "📦".to_string(),
            icon_color: None,
            search_extra: format!("stash {reference} {summary}"),
            score_boost: 10,
            payload: ItemPayload::GitStash {
                reference: reference.to_string(),
                summary: summary.to_string(),
                git_root: root.to_path_buf(),
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_git_stash_list_output() {
        let sample = "stash@{0}\tWIP on main: 1234abc fix bug\nstash@{1}\tOn feat: wip\n";
        let mut items = Vec::new();
        parse_stash_list(Path::new("/repo"), sample, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "git_stash:stash@{0}");
        assert_eq!(items[0].subtitle, "stash@{0}");
        assert_eq!(items[0].title, "WIP on main: 1234abc fix bug");
    }

    #[test]
    fn parses_staged_unstaged_and_untracked_separately() {
        let sample = "M  src/main.rs\n M src/ui.rs\nMM src/app.rs\n?? notes.md\n";
        let mut items = Vec::new();
        parse_status_porcelain(Path::new("/repo"), sample, &mut items);

        assert_eq!(items.len(), 5);
        assert_eq!(items[0].id, "git_staged:src/main.rs");
        assert_eq!(items[1].id, "git_unstaged:src/ui.rs");
        assert_eq!(items[2].id, "git_staged:src/app.rs");
        assert_eq!(items[3].id, "git_unstaged:src/app.rs");
        assert_eq!(items[4].id, "git_unstaged:notes.md");
        assert_eq!(items[4].meta, "untracked");
    }
}

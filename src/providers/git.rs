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
            GitSubMode::PullRequests => load_github_prs(root, &mut items),
            GitSubMode::Issues => load_github_issues(root, &mut items),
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
        .args(["status", "--porcelain=v1", "-z", "-uall"])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }

    parse_status_porcelain_z(root, &out.stdout, items);
}

pub fn parse_status_porcelain_z(root: &Path, raw: &[u8], items: &mut Vec<LauncherItem>) {
    let mut iter = raw.split(|&b| b == 0);
    while let Some(entry) = iter.next() {
        if entry.len() < 4 || entry[2] != b' ' || !entry[0].is_ascii() || !entry[1].is_ascii() {
            continue;
        }
        let x = entry[0] as char;
        let y = entry[1] as char;
        let rel = String::from_utf8_lossy(&entry[3..]).to_string();
        // In `-z` mode, rename/copy records are followed by a second NUL-terminated original path.
        if matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C') {
            let _ = iter.next();
        }
        push_status_items(root, x, y, rel, items);
    }
}

#[cfg(test)]
pub fn parse_status_porcelain(root: &Path, text: &str, items: &mut Vec<LauncherItem>) {
    for line in text.lines() {
        let bytes = line.as_bytes();
        if bytes.len() < 4 || bytes[2] != b' ' || !bytes[0].is_ascii() || !bytes[1].is_ascii() {
            continue;
        }
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        let raw_path = &line[3..];
        let rel_slice = if (matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C'))
            && let Some((_, new_path)) = raw_path.split_once(" -> ")
        {
            new_path
        } else {
            raw_path
        };
        let rel = rel_slice.trim_matches('"').to_string();
        push_status_items(root, x, y, rel, items);
    }
}

fn push_status_items(root: &Path, x: char, y: char, rel: String, items: &mut Vec<LauncherItem>) {
    let full = root.join(&rel);

    // Unmerged / merge conflict pairs emit a single conflict item.
    if x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D') {
        let code = format!("{x}{y}");
        items.push(LauncherItem {
            id: format!("git_conflict:{rel}"),
            kind: ItemKind::GitFile,
            title: rel.clone(),
            subtitle: format!("conflict ({code})"),
            meta: format!("conflict:{code}"),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: Some("!"),
            status_tone: StatusTone::Blocked,
            icon: "⚠️".to_string(),
            icon_color: None,
            search_extra: format!("conflict unmerged {code} {rel}"),
            score_boost: 40,
            payload: ItemPayload::GitFile {
                path: full,
                rel_path: rel,
                status_code: code,
                staged: false,
                git_root: root.to_path_buf(),
            },
        });
        return;
    }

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

fn load_branches(root: &Path, items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("git")
        .args([
            "branch",
            "--format=%(HEAD)%x1f%(refname:short)%x1f%(upstream:short)%x1f%(subject)",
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
        let mut parts = line.splitn(4, '\x1f');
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
        .args(["log", "-n", "40", "--format=%h%x1f%an%x1f%ar%x1f%s"])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }

    parse_commit_lines(root, &String::from_utf8_lossy(&out.stdout), items);
}

fn parse_commit_lines(root: &Path, text: &str, items: &mut Vec<LauncherItem>) {
    for line in text.lines() {
        let mut parts = line.splitn(4, '\x1f');
        let hash = parts.next().unwrap_or("").trim().to_string();
        let author = parts.next().unwrap_or("").trim();
        let rel_time = parts.next().unwrap_or("").trim();
        let summary = parts.next().unwrap_or("").trim().to_string();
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
    let mut cur_bare = false;

    let flush =
        |path: Option<PathBuf>, branch: String, is_bare: bool, items: &mut Vec<LauncherItem>| {
            let Some(p) = path else {
                return;
            };
            let label = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("worktree")
                .to_string();
            let b = if is_bare {
                "bare".to_string()
            } else if branch.is_empty() {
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
            flush(
                cur_path.take(),
                std::mem::take(&mut cur_branch),
                std::mem::take(&mut cur_bare),
                items,
            );
        } else if let Some(rest) = line.strip_prefix("worktree ") {
            cur_path = Some(PathBuf::from(rest.trim_end_matches('\r')));
        } else if line == "bare" {
            cur_bare = true;
        } else if let Some(rest) = line.strip_prefix("branch ") {
            cur_branch = rest
                .trim()
                .strip_prefix("refs/heads/")
                .unwrap_or(rest.trim())
                .to_string();
        }
    }
    flush(cur_path.take(), cur_branch, cur_bare, items);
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

fn load_github_prs(root: &Path, items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("gh")
        .args([
            "pr",
            "list",
            "--limit",
            "30",
            "--json",
            "number,title,headRefName,author,url,isDraft,body",
        ])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    parse_gh_prs_json(root, &String::from_utf8_lossy(&out.stdout), items);
}

pub fn parse_gh_prs_json(root: &Path, raw: &str, items: &mut Vec<LauncherItem>) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return;
    };
    let Some(arr) = val.as_array() else {
        return;
    };
    for pr in arr {
        let Some(number) = pr.get("number").and_then(serde_json::Value::as_u64) else {
            continue;
        };
        let title = pr
            .get("title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let branch = pr
            .get("headRefName")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let author = pr
            .get("author")
            .and_then(|a| a.get("login"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let url = pr
            .get("url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let is_draft = pr
            .get("isDraft")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let body = pr
            .get("body")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        items.push(LauncherItem {
            id: format!("gh_pr:{number}"),
            kind: ItemKind::GitHubPr,
            title: format!("#{number}  {title}"),
            subtitle: format!("{author} · {branch}"),
            meta: if is_draft {
                "draft".to_string()
            } else {
                "PR".to_string()
            },
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: Some(if is_draft { "○" } else { "●" }),
            status_tone: if is_draft {
                StatusTone::Muted
            } else {
                StatusTone::Done
            },
            icon: "🔀".to_string(),
            icon_color: None,
            search_extra: format!("pr #{number} {title} {branch} {author}"),
            score_boost: 15,
            payload: ItemPayload::GitHubPr {
                number,
                title,
                branch,
                author,
                url,
                is_draft,
                body,
                git_root: root.to_path_buf(),
            },
        });
    }
}

fn load_github_issues(root: &Path, items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("gh")
        .args([
            "issue",
            "list",
            "--limit",
            "30",
            "--json",
            "number,title,author,url,labels,body",
        ])
        .current_dir(root)
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    parse_gh_issues_json(root, &String::from_utf8_lossy(&out.stdout), items);
}

pub fn parse_gh_issues_json(root: &Path, raw: &str, items: &mut Vec<LauncherItem>) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return;
    };
    let Some(arr) = val.as_array() else {
        return;
    };
    for issue in arr {
        let Some(number) = issue.get("number").and_then(serde_json::Value::as_u64) else {
            continue;
        };
        let title = issue
            .get("title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let author = issue
            .get("author")
            .and_then(|a| a.get("login"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let url = issue
            .get("url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let labels: Vec<String> = issue
            .get("labels")
            .and_then(serde_json::Value::as_array)
            .map(|ls| {
                ls.iter()
                    .filter_map(|l| l.get("name").and_then(serde_json::Value::as_str))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let body = issue
            .get("body")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let label_str = labels.join(", ");
        items.push(LauncherItem {
            id: format!("gh_issue:{number}"),
            kind: ItemKind::GitHubIssue,
            title: format!("#{number}  {title}"),
            subtitle: if label_str.is_empty() {
                author.clone()
            } else {
                format!("{author} · {label_str}")
            },
            meta: "issue".to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: Some("●"),
            status_tone: StatusTone::Accent,
            icon: "🎯".to_string(),
            icon_color: None,
            search_extra: format!("issue #{number} {title} {author} {label_str}"),
            score_boost: 10,
            payload: ItemPayload::GitHubIssue {
                number,
                title,
                author,
                url,
                labels,
                body,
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

    #[test]
    fn handles_renames_conflicts_utf8_and_nul_porcelain() {
        let mut items = Vec::new();
        // Malformed UTF-8 prefix must not panic; rename splits on ` -> `; UU emits single conflict.
        parse_status_porcelain(
            Path::new("/repo"),
            "ééé\nR  old.rs -> new.rs\nUU conflict.rs\n",
            &mut items,
        );
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "git_staged:new.rs");
        assert_eq!(items[1].id, "git_conflict:conflict.rs");
        assert_eq!(items[1].status_tone, StatusTone::Blocked);

        // `-z` format handles renames with second NUL path and spaces in filenames.
        let mut z_items = Vec::new();
        let raw = b"R  new name.rs\0old name.rs\0??  leading space.txt\0";
        parse_status_porcelain_z(Path::new("/repo"), raw, &mut z_items);
        assert_eq!(z_items.len(), 2);
        assert_eq!(z_items[0].title, "new name.rs");
        assert_eq!(z_items[1].title, " leading space.txt");
    }

    #[test]
    fn commit_subject_containing_pipes_is_preserved() {
        let mut items = Vec::new();
        let sample = "abc1234\x1fAlice\x1f2 hours ago\x1ffix: handle A | B | C\n";
        parse_commit_lines(Path::new("/repo"), sample, &mut items);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "fix: handle A | B | C");
        assert_eq!(items[0].subtitle, "abc1234 · Alice");
        assert_eq!(items[0].meta, "2 hours ago");
    }

    #[test]
    fn parses_github_prs_and_issues_json() {
        let pr_json = r#"[{"number":42,"title":"Add PR tab","headRefName":"feat/pr-tab","author":{"login":"alice"},"url":"https://github.com/o/r/pull/42","isDraft":false,"body":"desc"}]"#;
        let mut prs = Vec::new();
        parse_gh_prs_json(Path::new("/repo"), pr_json, &mut prs);
        assert_eq!(prs.len(), 1);
        assert_eq!(prs[0].title, "#42  Add PR tab");
        assert_eq!(prs[0].subtitle, "alice · feat/pr-tab");
        assert_eq!(prs[0].meta, "PR");

        let issue_json = r#"[{"number":7,"title":"Fix crash","author":{"login":"bob"},"url":"https://github.com/o/r/issues/7","labels":[{"name":"bug"}],"body":"stack"}]"#;
        let mut issues = Vec::new();
        parse_gh_issues_json(Path::new("/repo"), issue_json, &mut issues);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].title, "#7  Fix crash");
        assert_eq!(issues[0].subtitle, "bob · bug");
    }
}

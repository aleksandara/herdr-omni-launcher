//! User-defined TOML data sources (`[[custom_sources]]` in `config.toml`).

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

const MAX_SOURCE_ITEMS: usize = 5_000;

/// Execute the `list_command` of `ctx.config.custom_sources[source_idx]` and stream items.
#[must_use]
pub fn load_custom_source(ctx: &AppContext, source_idx: usize) -> Vec<LauncherItem> {
    let Some(src) = ctx.config.custom_sources.get(source_idx) else {
        return Vec::new();
    };
    if src.list_command.trim().is_empty() {
        return Vec::new();
    }
    let Ok(mut child) = Command::new("sh")
        .args(["-c", &src.list_command])
        .current_dir(&ctx.cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                lines.push(line);
                if lines.len() >= MAX_SOURCE_ITEMS {
                    let _ = child.kill();
                    break;
                }
            }
        }
    }
    let _ = child.wait();
    parse_source_lines(
        source_idx,
        &src.name,
        if src.icon.is_empty() {
            "⚡"
        } else {
            &src.icon
        },
        src.delimiter.as_deref(),
        &lines,
    )
}

#[must_use]
pub fn parse_source_lines(
    source_idx: usize,
    source_name: &str,
    icon: &str,
    delimiter: Option<&str>,
    lines: &[String],
) -> Vec<LauncherItem> {
    lines
        .iter()
        .enumerate()
        .filter_map(|(idx, raw)| {
            let trimmed = raw.trim_end_matches('\r');
            if trimmed.trim().is_empty() {
                return None;
            }
            let fields: Vec<String> = match delimiter {
                Some(d) if !d.is_empty() => {
                    trimmed.split(d).map(|s| s.trim().to_string()).collect()
                }
                _ => trimmed.split_whitespace().map(str::to_string).collect(),
            };
            let title = fields
                .first()
                .cloned()
                .unwrap_or_else(|| trimmed.to_string());
            let subtitle = if fields.len() > 1 {
                fields[1..].join(" · ")
            } else {
                String::new()
            };
            Some(LauncherItem {
                id: format!("src:{source_idx}:{idx}:{title}"),
                kind: ItemKind::CustomSourceItem,
                title,
                subtitle,
                meta: source_name.to_string(),
                shortcut: None,
                indent: 0,
                tree_key: None,
                parent_keys: Vec::new(),
                has_children: false,
                is_focused: false,
                status_glyph: None,
                status_tone: StatusTone::Normal,
                icon: icon.to_string(),
                icon_color: None,
                search_extra: trimmed.to_string(),
                score_boost: 0,
                payload: ItemPayload::CustomSourceItem {
                    source_idx,
                    raw_line: trimmed.to_string(),
                    fields,
                },
            })
        })
        .collect()
}

/// Expand `{line}`, `{raw}`, `{0}`, `{1}`, ... in a custom source preview or action template.
#[must_use]
pub fn expand_source_template(template: &str, raw_line: &str, fields: &[String]) -> String {
    let mut out = String::with_capacity(template.len() + raw_line.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            let key = &after[..close];
            if key == "line" || key == "raw" {
                out.push_str(&shell_escape_arg(raw_line));
            } else if let Ok(idx) = key.parse::<usize>() {
                let val = fields.get(idx).map_or("", String::as_str);
                out.push_str(&shell_escape_arg(val));
            } else {
                out.push('{');
                out.push_str(key);
                out.push('}');
            }
            rest = &after[close + 1..];
        } else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn shell_escape_arg(s: &str) -> String {
    if !s.is_empty()
        && !s.starts_with('~')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':'))
    {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_delimited_source_lines_and_expands_placeholders() {
        let lines = vec!["pod-1\tRunning\tdefault".to_string()];
        let items = parse_source_lines(0, "k8s", "☸", Some("\t"), &lines);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "pod-1");
        assert_eq!(items[0].subtitle, "Running · default");

        if let ItemPayload::CustomSourceItem {
            raw_line, fields, ..
        } = &items[0].payload
        {
            let cmd = expand_source_template("kubectl logs -n {2} {0}", raw_line, fields);
            assert_eq!(cmd, "kubectl logs -n default pod-1");
        } else {
            panic!("expected CustomSourceItem");
        }
    }

    #[test]
    fn escapes_raw_placeholder_against_shell_injection() {
        let fields = vec!["a".to_string()];
        assert_eq!(
            expand_source_template("echo {raw}", "$(id)", &fields),
            "echo '$(id)'"
        );
        assert_eq!(
            expand_source_template("echo {raw}", "foo; rm -rf /", &fields),
            "echo 'foo; rm -rf /'"
        );
        assert_eq!(
            expand_source_template("echo {raw}", "it's $(whoami)", &fields),
            "echo 'it'\\''s $(whoami)'"
        );
        // Safe plain tokens remain unquoted, matching `{line}` and `{0}`.
        assert_eq!(
            expand_source_template("echo {raw}", "pod-1/status:ok", &fields),
            "echo pod-1/status:ok"
        );
    }
}

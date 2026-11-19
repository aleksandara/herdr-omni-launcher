//! Listening TCP ports (`lsof`) and running OS processes (`ps`) provider.

use crate::model::{
    AppContext, ItemKind, ItemPayload, LauncherItem, ProcessSubMode, StatusTone,
};
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;

const MAX_PROCESSES: usize = 500;

/// Load items for the `Processes` tab according to `mode`.
#[must_use]
pub fn load_processes(ctx: &AppContext, mode: ProcessSubMode) -> Vec<LauncherItem> {
    if !ctx.config.features.processes {
        return Vec::new();
    }
    match mode {
        ProcessSubMode::Ports => {
            let mut items = Vec::new();
            load_listening_ports(&mut items);
            items
        }
        ProcessSubMode::Running => {
            let mut items = Vec::new();
            load_running_processes(&mut items);
            items
        }
        ProcessSubMode::All => std::thread::scope(|s| {
            let h_ports = s.spawn(|| {
                let mut v = Vec::new();
                load_listening_ports(&mut v);
                v
            });
            let h_procs = s.spawn(|| {
                let mut v = Vec::new();
                load_running_processes(&mut v);
                v
            });
            let mut out = h_ports.join().unwrap_or_default();
            out.extend(h_procs.join().unwrap_or_default());
            out
        }),
    }
}

pub fn load_listening_ports(items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("lsof")
        .args(["-iTCP", "-sTCP:LISTEN", "-nP"])
        .output()
    else {
        return;
    };
    if !out.status.success() && out.stdout.is_empty() {
        return;
    }
    parse_lsof_ports(&String::from_utf8_lossy(&out.stdout), items);
}

pub fn parse_lsof_ports(text: &str, items: &mut Vec<LauncherItem>) {
    let mut seen: HashSet<(u16, String)> = HashSet::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }
        let process = cols[0].replace("\\x20", " ");
        let pid = cols[1];
        let addr = cols
            .iter()
            .rev()
            .find(|c| c.contains(':') && !c.starts_with('('))
            .copied()
            .unwrap_or("");
        let Some((_, port_str)) = addr.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        if !seen.insert((port, pid.to_string())) {
            continue;
        }
        items.push(LauncherItem {
            id: format!("port:{port}:{pid}"),
            kind: ItemKind::Port,
            title: format!(":{port}  {process}"),
            subtitle: format!("pid {pid} · {addr}"),
            meta: "port".to_string(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: Some("●"),
            status_tone: StatusTone::Done,
            icon: "🔌".to_string(),
            icon_color: None,
            search_extra: format!("port {port} {process} {pid} {addr} localhost:{port}"),
            score_boost: 25,
            payload: ItemPayload::Port {
                port,
                pid: pid.to_string(),
                process,
                address: addr.to_string(),
            },
        });
    }
}

fn load_running_processes(items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("ps")
        .args(["-eo", "pid=,ppid=,pcpu=,pmem=,user=,args="])
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    parse_ps_output(&String::from_utf8_lossy(&out.stdout), items);
}

pub fn parse_ps_output(text: &str, items: &mut Vec<LauncherItem>) {
    let my_pid = std::process::id().to_string();
    let mut parsed: Vec<(f32, f32, LauncherItem)> = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // First 5 whitespace-separated fields: pid, ppid, pcpu, pmem, user; remainder is args.
        let mut parts = trimmed.split_whitespace();
        let Some(pid) = parts.next() else {
            continue;
        };
        if pid == my_pid || !pid.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Some(ppid) = parts.next() else {
            continue;
        };
        let Some(cpu_str) = parts.next() else {
            continue;
        };
        let Some(mem_str) = parts.next() else {
            continue;
        };
        let Some(user) = parts.next() else {
            continue;
        };
        let command = parts.collect::<Vec<_>>().join(" ");
        if command.is_empty() {
            continue;
        }

        let first_tok = command.split_whitespace().next().unwrap_or(&command);
        let name = Path::new(first_tok)
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(first_tok)
            .to_string();

        let cpu_val: f32 = cpu_str.replace(',', ".").parse().unwrap_or(0.0);
        let mem_val: f32 = mem_str.replace(',', ".").parse().unwrap_or(0.0);
        let tone = if cpu_val >= 50.0 {
            StatusTone::Blocked
        } else if cpu_val >= 10.0 {
            StatusTone::Working
        } else {
            StatusTone::Normal
        };

        let item = LauncherItem {
            id: format!("proc:{pid}"),
            kind: ItemKind::Process,
            title: format!("{name}  (pid {pid})"),
            subtitle: command.clone(),
            meta: format!("{cpu_str}% cpu · {mem_str}% mem"),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: tone,
            icon: "⚙".to_string(),
            icon_color: None,
            search_extra: format!("process pid {pid} {ppid} {user} {name} {command}"),
            score_boost: 0,
            payload: ItemPayload::Process {
                pid: pid.to_string(),
                ppid: ppid.to_string(),
                cpu: cpu_str.to_string(),
                mem: mem_str.to_string(),
                user: user.to_string(),
                name,
                command,
            },
        };
        parsed.push((cpu_val, mem_val, item));
    }

    parsed.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| b.1.total_cmp(&a.1))
    });
    for (_, _, item) in parsed.into_iter().take(MAX_PROCESSES) {
        items.push(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lsof_listening_ports() {
        let sample = "\
COMMAND     PID        USER   FD   TYPE DEVICE SIZE/OFF NODE NAME
node      12345 user   22u  IPv4 0x1    0t0  TCP *:3000 (LISTEN)
node      12345 user   23u  IPv6 0x2    0t0  TCP [::1]:3000 (LISTEN)
postgres   9999 user   10u  IPv4 0x3    0t0  TCP 127.0.0.1:5432 (LISTEN)
";
        let mut items = Vec::new();
        parse_lsof_ports(sample, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, ":3000  node");
        assert_eq!(items[1].title, ":5432  postgres");
    }

    #[test]
    fn parses_and_sorts_ps_output_by_cpu_descending() {
        let sample = "\
  101     1   0.2  0.5 alice /usr/bin/python3 server.py --port 8000
  202   101  42.5  3.1 alice /usr/local/bin/node index.js
  303     1  75.0  1.2 root  /sbin/cargo build --release
";
        let mut items = Vec::new();
        parse_ps_output(sample, &mut items);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].title, "cargo  (pid 303)");
        assert_eq!(items[0].status_tone, StatusTone::Blocked);
        assert_eq!(items[1].title, "node  (pid 202)");
        assert_eq!(items[1].status_tone, StatusTone::Working);
        assert_eq!(items[2].title, "python3  (pid 101)");
        assert_eq!(items[2].subtitle, "/usr/bin/python3 server.py --port 8000");
    }
}

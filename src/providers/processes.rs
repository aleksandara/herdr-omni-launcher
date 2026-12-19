//! Listening TCP ports (`lsof`) and running OS processes (`ps`) provider.

use crate::model::{AppContext, ItemKind, ItemPayload, LauncherItem, ProcessSubMode, StatusTone};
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
        ProcessSubMode::Containers => {
            if !ctx.tools.has_docker {
                return Vec::new();
            }
            let mut items = Vec::new();
            load_docker_containers(&mut items);
            items
        }
        ProcessSubMode::All => std::thread::scope(|s| {
            let has_docker = ctx.tools.has_docker;
            let h_ports = s.spawn(|| {
                let mut v = Vec::new();
                load_listening_ports(&mut v);
                v
            });
            let h_containers = s.spawn(move || {
                let mut v = Vec::new();
                if has_docker {
                    load_docker_containers(&mut v);
                }
                v
            });
            let h_procs = s.spawn(|| {
                let mut v = Vec::new();
                load_running_processes(&mut v);
                v
            });
            let mut out = h_ports.join().unwrap_or_default();
            out.extend(h_containers.join().unwrap_or_default());
            out.extend(h_procs.join().unwrap_or_default());
            out
        }),
    }
}

pub fn load_listening_ports(items: &mut Vec<LauncherItem>) {
    if let Ok(out) = Command::new("lsof")
        .args(["-iTCP", "-sTCP:LISTEN", "-nP"])
        .output()
        && (out.status.success() || !out.stdout.is_empty())
    {
        parse_lsof_ports(&String::from_utf8_lossy(&out.stdout), items);
        return;
    }
    // Linux fallback when `lsof` is not installed.
    if let Ok(out) = Command::new("ss").args(["-tlnp"]).output()
        && out.status.success()
    {
        parse_ss_ports(&String::from_utf8_lossy(&out.stdout), items);
    }
}

pub fn parse_ss_ports(text: &str, items: &mut Vec<LauncherItem>) {
    let mut seen: HashSet<(u16, String)> = HashSet::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let addr = cols[3];
        let Some((_, port_str)) = addr.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        let proc_col = cols.get(5..).map(|s| s.join(" ")).unwrap_or_default();
        let process = proc_col
            .split('"')
            .nth(1)
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown")
            .to_string();
        let pid = proc_col
            .split("pid=")
            .nth(1)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .unwrap_or("")
            .to_string();
        if !seen.insert((port, pid.clone())) {
            continue;
        }
        items.push(LauncherItem {
            id: format!("port:{port}:{pid}"),
            kind: ItemKind::Port,
            title: format!(":{port}  {process}"),
            subtitle: if pid.is_empty() {
                addr.to_string()
            } else {
                format!("pid {pid} · {addr}")
            },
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
                pid,
                process,
                address: addr.to_string(),
            },
        });
    }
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

    parsed.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.total_cmp(&a.1)));
    for (_, _, item) in parsed.into_iter().take(MAX_PROCESSES) {
        items.push(item);
    }
}

fn load_docker_containers(items: &mut Vec<LauncherItem>) {
    let Ok(out) = Command::new("docker")
        .args(["ps", "-a", "--format", "json"])
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    parse_docker_ps_json(&String::from_utf8_lossy(&out.stdout), items);
}

pub fn parse_docker_ps_json(text: &str, items: &mut Vec<LauncherItem>) {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let id = val
            .get("ID")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let name = val
            .get("Names")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(&id)
            .to_string();
        if id.is_empty() {
            continue;
        }
        let image = val
            .get("Image")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let status = val
            .get("Status")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let state = val
            .get("State")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let ports = val
            .get("Ports")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let running = state.eq_ignore_ascii_case("running") || status.starts_with("Up ");

        items.push(LauncherItem {
            id: format!("docker:{id}"),
            kind: ItemKind::Container,
            title: format!("{name}  ({image})"),
            subtitle: if ports.is_empty() {
                status.clone()
            } else {
                format!("{status} · {ports}")
            },
            meta: if running {
                "docker:up".to_string()
            } else {
                format!(
                    "docker:{}",
                    if state.is_empty() { "stopped" } else { &state }
                )
            },
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: Some(if running { "●" } else { "○" }),
            status_tone: if running {
                StatusTone::Done
            } else {
                StatusTone::Muted
            },
            icon: "🐳".to_string(),
            icon_color: None,
            search_extra: format!("docker container {id} {name} {image} {status} {ports}"),
            score_boost: if running { 20 } else { 5 },
            payload: ItemPayload::Container {
                id,
                name,
                image,
                status,
                state,
                ports,
            },
        });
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
    fn parses_ss_listening_ports() {
        let sample = "\
State  Recv-Q Send-Q Local Address:Port Peer Address:Port Process
LISTEN 0      511          0.0.0.0:8080      0.0.0.0:*    users:((\"nginx\",pid=4242,fd=6))
LISTEN 0      128             [::]:5432         [::]:*    users:((\"postgres\",pid=9001,fd=7))
";
        let mut items = Vec::new();
        parse_ss_ports(sample, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, ":8080  nginx");
        assert_eq!(items[0].subtitle, "pid 4242 · 0.0.0.0:8080");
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

    #[test]
    fn parses_docker_ps_ndjson() {
        let sample = r#"{"ID":"abc123def456","Names":"postgres-dev","Image":"postgres:16","Status":"Up 2 hours","State":"running","Ports":"0.0.0.0:5432->5432/tcp"}
{"ID":"fff999000111","Names":"redis-old","Image":"redis:7","Status":"Exited (0) 3 days ago","State":"exited","Ports":""}"#;
        let mut items = Vec::new();
        parse_docker_ps_json(sample, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "postgres-dev  (postgres:16)");
        assert_eq!(items[0].status_tone, StatusTone::Done);
        assert_eq!(items[1].status_tone, StatusTone::Muted);
    }
}

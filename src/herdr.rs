//! Herdr socket and CLI client.
//!
//! Uses `HERDR_SOCKET_PATH` (newline-delimited JSON) for low-latency hot paths
//! (`session.snapshot`, `pane.read`, focus/split/create), falling back to the
//! `herdr` CLI binary (`HERDR_BIN_PATH` or `herdr`) when needed.

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const SOCKET_TIMEOUT: Duration = Duration::from_millis(1200);

/// Live Herdr session snapshot (`session.snapshot`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub workspaces: Vec<WorkspaceInfo>,
    pub tabs: Vec<TabInfo>,
    pub panes: Vec<PaneInfo>,
    pub agents: Vec<PaneInfo>,
    pub focused_workspace_id: Option<String>,
    pub focused_tab_id: Option<String>,
    pub focused_pane_id: Option<String>,
}

impl Snapshot {
    /// Iterate over all panes across top-level `panes`, `agents`, `tabs`, and `workspaces`.
    pub fn all_panes(&self) -> impl Iterator<Item = &PaneInfo> {
        self.panes
            .iter()
            .chain(self.agents.iter())
            .chain(self.tabs.iter().flat_map(|t| t.panes.iter()))
            .chain(
                self.workspaces
                    .iter()
                    .flat_map(|w| w.tabs.iter().flat_map(|t| t.panes.iter())),
            )
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WorkspaceInfo {
    pub workspace_id: String,
    pub label: String,
    pub name: String,
    pub cwd: String,
    pub focused: bool,
    pub active: bool,
    pub active_tab_id: Option<String>,
    pub tabs: Vec<TabInfo>,
    pub git_branch: Option<String>,
    pub branch: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TabInfo {
    pub tab_id: String,
    pub workspace_id: String,
    pub label: String,
    pub title: String,
    pub number: Option<u64>,
    pub tab_number: Option<u64>,
    pub focused: bool,
    pub active: bool,
    pub panes: Vec<PaneInfo>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct PaneInfo {
    pub pane_id: String,
    pub tab_id: String,
    pub workspace_id: String,
    pub title: String,
    pub name: String,
    pub label: String,
    pub terminal_title_stripped: String,
    pub terminal_title: String,
    pub cwd: String,
    pub foreground_cwd: String,
    pub focused: bool,
    pub active: bool,
    pub agent: Option<String>,
    pub agent_kind: Option<String>,
    pub agent_name: Option<String>,
    pub agent_status: Option<String>,
    pub process_name: Option<String>,
    pub command: Option<String>,
    pub git_branch: Option<String>,
    pub branch: Option<String>,
    pub elapsed_secs: Option<u64>,
    pub started_at_unix_ms: Option<u64>,
}

impl WorkspaceInfo {
    #[must_use]
    pub fn display_name(&self) -> &str {
        if !self.label.is_empty() {
            &self.label
        } else if !self.name.is_empty() {
            &self.name
        } else if !self.cwd.is_empty() {
            Path::new(&self.cwd)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&self.workspace_id)
        } else {
            &self.workspace_id
        }
    }

    #[must_use]
    pub fn branch_name(&self) -> Option<&str> {
        self.git_branch
            .as_deref()
            .or(self.branch.as_deref())
            .filter(|s| !s.is_empty())
    }
}

impl TabInfo {
    #[must_use]
    pub fn display_name(&self) -> String {
        let raw = if !self.label.is_empty() {
            &self.label
        } else if !self.title.is_empty() {
            &self.title
        } else {
            ""
        };
        if !raw.is_empty() {
            return raw.to_string();
        }
        if let Some(n) = self.number.or(self.tab_number) {
            return format!("Tab {n}");
        }
        self.tab_id.clone()
    }
}

impl PaneInfo {
    #[must_use]
    pub fn agent_kind_str(&self) -> Option<&str> {
        self.agent_kind
            .as_deref()
            .or(self.agent.as_deref())
            .filter(|s| !s.is_empty() && *s != "none")
    }

    #[must_use]
    pub fn is_agent(&self) -> bool {
        self.agent_kind_str().is_some()
            || self
                .agent_status
                .as_deref()
                .is_some_and(|s| matches!(s, "blocked" | "working" | "done" | "idle"))
    }

    #[must_use]
    pub fn display_title(&self) -> String {
        for candidate in [
            self.agent_name.as_deref(),
            Some(self.name.as_str()),
            Some(self.label.as_str()),
            Some(self.terminal_title_stripped.as_str()),
            Some(self.title.as_str()),
            Some(self.terminal_title.as_str()),
            self.process_name.as_deref(),
            self.command.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            let trimmed = candidate.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        self.pane_id.clone()
    }

    #[must_use]
    pub fn branch_name(&self) -> Option<&str> {
        self.git_branch
            .as_deref()
            .or(self.branch.as_deref())
            .filter(|s| !s.is_empty())
    }
}

/// Client for communicating with the running Herdr server.
#[derive(Clone, Debug)]
pub struct HerdrClient {
    socket_path: Option<PathBuf>,
    bin_path: String,
    pub caller_pane_id: Option<String>,
    pub caller_workspace_id: Option<String>,
}

#[derive(Serialize)]
struct SocketRequest<'a> {
    id: &'a str,
    method: &'a str,
    params: Value,
}

impl Default for HerdrClient {
    fn default() -> Self {
        Self::from_env()
    }
}

impl HerdrClient {
    #[must_use]
    pub fn from_env() -> Self {
        let socket_path = std::env::var_os("HERDR_SOCKET_PATH")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h).join(".config/herdr/herdr.sock"))
                    .filter(|p| p.exists())
            });
        let bin_path = std::env::var("HERDR_BIN_PATH")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if Path::new("/opt/homebrew/bin/herdr").exists() {
                    "/opt/homebrew/bin/herdr".to_string()
                } else {
                    "herdr".to_string()
                }
            });

        Self {
            socket_path,
            bin_path,
            caller_pane_id: std::env::var("HERDR_PANE_ID")
                .ok()
                .filter(|s| !s.is_empty()),
            caller_workspace_id: std::env::var("HERDR_WORKSPACE_ID")
                .ok()
                .filter(|s| !s.is_empty()),
        }
    }

    fn socket_call(&self, method: &str, params: Value) -> Result<Value> {
        let sock = self
            .socket_path
            .as_ref()
            .ok_or_else(|| anyhow!("HERDR_SOCKET_PATH not available"))?;

        let mut stream = UnixStream::connect(sock)
            .with_context(|| format!("connect herdr socket {}", sock.display()))?;
        let _ = stream.set_read_timeout(Some(SOCKET_TIMEOUT));
        let _ = stream.set_write_timeout(Some(SOCKET_TIMEOUT));

        let req = serde_json::to_string(&SocketRequest {
            id: "omni",
            method,
            params,
        })?;
        stream.write_all(req.as_bytes())?;
        stream.write_all(b"\n")?;
        stream.flush()?;

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.trim().is_empty() {
            return Err(anyhow!("empty response from herdr socket for {method}"));
        }

        let resp: Value = serde_json::from_str(&line)?;
        if let Some(err) = resp.get("error").filter(|v| !v.is_null()) {
            let msg = err
                .get("message")
                .and_then(Value::as_str)
                .or_else(|| err.as_str())
                .unwrap_or("herdr socket error");
            return Err(anyhow!("{msg}"));
        }

        Ok(resp.get("result").cloned().unwrap_or(resp))
    }

    pub fn cli_json(&self, args: &[&str]) -> Result<Value> {
        let output = Command::new(&self.bin_path)
            .args(args)
            .output()
            .with_context(|| format!("run {} {}", self.bin_path, args.join(" ")))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!(
                "herdr {} failed: {}",
                args.join(" "),
                stderr.trim()
            ));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let val: Value = serde_json::from_str(stdout.trim())?;
        Ok(val.get("result").cloned().unwrap_or(val))
    }

    pub fn cli_run(&self, args: &[&str]) -> Result<()> {
        let output = Command::new(&self.bin_path)
            .args(args)
            .output()
            .with_context(|| format!("run {} {}", self.bin_path, args.join(" ")))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!(
                "herdr {} failed: {}",
                args.join(" "),
                stderr.trim()
            ));
        }
        Ok(())
    }

    pub fn call(&self, method: &str, params: Value, cli_fallback: &[&str]) -> Result<Value> {
        if let Ok(res) = self.socket_call(method, params) {
            return Ok(res);
        }
        self.cli_json(cli_fallback)
    }

    pub fn session_snapshot(&self) -> Result<Snapshot> {
        let val = self.call("session.snapshot", json!({}), &["api", "snapshot"])?;
        let inner = val.get("snapshot").cloned().unwrap_or(val);
        serde_json::from_value(inner).context("parse herdr session snapshot")
    }

    /// Resolve the originating pane ID and its current working directory via fast socket snapshot.
    pub fn current_pane_context(&self) -> (Option<String>, PathBuf, bool) {
        if let Ok(snap) = self.session_snapshot() {
            let target_id = self
                .caller_pane_id
                .as_deref()
                .or(snap.focused_pane_id.as_deref());
            if let Some(pid) = target_id
                && let Some(pane) = snap.all_panes().find(|p| p.pane_id == pid)
            {
                let cwd = if !pane.foreground_cwd.is_empty()
                    && Path::new(&pane.foreground_cwd).is_dir()
                {
                    PathBuf::from(&pane.foreground_cwd)
                } else if !pane.cwd.is_empty() && Path::new(&pane.cwd).is_dir() {
                    PathBuf::from(&pane.cwd)
                } else {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                };
                return (Some(pane.pane_id.clone()), cwd, pane.is_agent());
            }
        }

        let fallback_cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let is_agent = self
            .caller_pane_id
            .as_deref()
            .is_some_and(|id| self.is_pane_running_agent(id));
        (self.caller_pane_id.clone(), fallback_cwd, is_agent)
    }

    pub fn is_pane_running_agent(&self, pane_id: &str) -> bool {
        let Ok(val) = self.call(
            "pane.process_info",
            json!({ "pane_id": pane_id }),
            &["pane", "process-info", pane_id],
        ) else {
            return false;
        };
        process_info_is_agent(&val)
    }

    pub fn pane_read(&self, pane_id: &str, lines: usize) -> Result<String> {
        let count = lines.to_string();
        let val = self.call(
            "pane.read",
            json!({ "pane_id": pane_id, "source": "recent", "lines": lines, "format": "ansi" }),
            &[
                "pane", "read", pane_id, "--source", "recent", "--lines", &count, "--format",
                "ansi",
            ],
        )?;
        if let Some(text) = val
            .get("read")
            .and_then(|r| r.get("text"))
            .and_then(Value::as_str)
        {
            return Ok(text.to_string());
        }
        if let Some(text) = val.get("text").and_then(Value::as_str) {
            return Ok(text.to_string());
        }
        if let Some(text) = val.get("content").and_then(Value::as_str) {
            return Ok(text.to_string());
        }
        if let Some(text) = val.as_str() {
            return Ok(text.to_string());
        }
        Ok(String::new())
    }

    pub fn pane_send_text(&self, pane_id: &str, text: &str) -> Result<()> {
        if self
            .socket_call(
                "pane.send_text",
                json!({ "pane_id": pane_id, "text": text }),
            )
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["pane", "send-text", pane_id, text])
    }

    pub fn pane_run(&self, pane_id: &str, command: &str) -> Result<()> {
        self.cli_run(&["pane", "run", pane_id, command])
    }

    pub fn pane_send_keys(&self, pane_id: &str, keys: &str) -> Result<()> {
        self.cli_run(&["pane", "send-keys", pane_id, keys])
    }

    pub fn pane_focus(&self, pane_id: &str) -> Result<()> {
        if self
            .socket_call("pane.focus", json!({ "pane_id": pane_id }))
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["pane", "focus", pane_id])
    }

    pub fn tab_focus(&self, tab_id: &str) -> Result<()> {
        if self
            .socket_call("tab.focus", json!({ "tab_id": tab_id }))
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["tab", "focus", tab_id])
    }

    pub fn workspace_focus(&self, workspace_id: &str) -> Result<()> {
        if self
            .socket_call("workspace.focus", json!({ "workspace_id": workspace_id }))
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["workspace", "focus", workspace_id])
    }

    pub fn pane_close(&self, pane_id: &str) -> Result<()> {
        if self
            .socket_call("pane.close", json!({ "pane_id": pane_id }))
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["pane", "close", pane_id])
    }

    pub fn tab_close(&self, tab_id: &str) -> Result<()> {
        if self
            .socket_call("tab.close", json!({ "tab_id": tab_id }))
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["tab", "close", tab_id])
    }

    pub fn workspace_rename(&self, workspace_id: &str, label: &str) -> Result<()> {
        if self
            .socket_call(
                "workspace.rename",
                json!({ "workspace_id": workspace_id, "label": label }),
            )
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["workspace", "rename", workspace_id, label])
    }

    pub fn tab_rename(&self, tab_id: &str, label: &str) -> Result<()> {
        if self
            .socket_call("tab.rename", json!({ "tab_id": tab_id, "label": label }))
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["tab", "rename", tab_id, label])
    }

    pub fn pane_rename(&self, pane_id: &str, label: &str) -> Result<()> {
        if self
            .socket_call("pane.rename", json!({ "pane_id": pane_id, "label": label }))
            .is_ok()
        {
            return Ok(());
        }
        self.cli_run(&["pane", "rename", pane_id, label])
    }

    pub fn pane_split(&self, pane_id: Option<&str>, direction: &str, cwd: &Path) -> Result<String> {
        let cwd_str = cwd.to_string_lossy();
        let mut args = vec![
            "pane",
            "split",
            "--direction",
            direction,
            "--cwd",
            &cwd_str,
            "--focus",
        ];
        if let Some(pid) = pane_id {
            args.push("--pane");
            args.push(pid);
        } else {
            args.push("--current");
        }
        let val = self.cli_json(&args)?;
        val.get("pane")
            .and_then(|p| p.get("pane_id"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| anyhow!("missing pane_id in pane split response"))
    }

    pub fn tab_create(&self, workspace_id: Option<&str>, cwd: &Path) -> Result<String> {
        let cwd_str = cwd.to_string_lossy();
        let mut args = vec!["tab", "create", "--cwd", &cwd_str, "--focus"];
        if let Some(ws) = workspace_id {
            args.push("--workspace");
            args.push(ws);
        }
        let val = self.cli_json(&args)?;
        extract_root_pane_id(&val)
            .ok_or_else(|| anyhow!("missing root_pane in tab create response"))
    }

    pub fn workspace_create(&self, cwd: &Path) -> Result<String> {
        let cwd_str = cwd.to_string_lossy();
        let val = self.cli_json(&["workspace", "create", "--cwd", &cwd_str, "--focus"])?;
        extract_root_pane_id(&val)
            .ok_or_else(|| anyhow!("missing root_pane in workspace create response"))
    }

    pub fn plugin_action_invoke(&self, plugin_id: &str, action_id: &str) -> Result<()> {
        let combined = format!("{plugin_id}.{action_id}");
        self.cli_run(&["plugin", "action", "invoke", &combined])
    }

    pub fn pane_zoom(&self, pane_id: &str) -> Result<()> {
        self.cli_run(&["pane", "zoom", "--toggle", "--pane", pane_id])
    }

    pub fn pane_move_to_new_tab(&self, pane_id: &str) -> Result<()> {
        self.cli_run(&["pane", "move", pane_id, "--new-tab", "--focus"])
    }

    pub fn pane_move_to_new_workspace(&self, pane_id: &str) -> Result<()> {
        self.cli_run(&["pane", "move", pane_id, "--new-workspace", "--focus"])
    }

    pub fn pane_swap(&self, pane_id: &str, direction: &str) -> Result<()> {
        self.cli_run(&["pane", "swap", "--pane", pane_id, "--direction", direction])
    }

    pub fn worktree_create(&self, repo_root: &Path, branch: &str) -> Result<()> {
        let cwd_str = repo_root.to_string_lossy();
        self.cli_run(&[
            "worktree",
            "create",
            "--cwd",
            &cwd_str,
            "--branch",
            branch,
            "--focus",
            "--trust-repository",
        ])
    }

    pub fn worktree_open(&self, path: &Path) -> Result<()> {
        let path_str = path.to_string_lossy();
        self.cli_run(&[
            "worktree",
            "open",
            "--path",
            &path_str,
            "--focus",
            "--trust-repository",
        ])
    }

    pub fn worktree_remove(&self, workspace_id: &str) -> Result<()> {
        self.cli_run(&[
            "worktree",
            "remove",
            "--workspace",
            workspace_id,
            "--trust-repository",
        ])
    }

    pub fn agent_start(&self, name: &str, kind: &str, pane_id: &str) -> Result<()> {
        self.cli_run(&["agent", "start", name, "--kind", kind, "--pane", pane_id])
    }

    pub fn send_prompt_to_pane(&self, pane_id: &str, prompt: &str) -> Result<()> {
        self.pane_send_text(pane_id, prompt)?;
        self.pane_send_keys(pane_id, "enter")
    }
}

fn extract_pane_id_field(v: &Value) -> Option<&str> {
    v.as_str()
        .or_else(|| v.get("pane_id").and_then(Value::as_str))
}

fn extract_root_pane_id(val: &Value) -> Option<String> {
    val.get("root_pane")
        .and_then(extract_pane_id_field)
        .or_else(|| {
            val.get("tab")
                .and_then(|t| t.get("root_pane"))
                .and_then(extract_pane_id_field)
        })
        .map(str::to_string)
}

fn process_info_is_agent(val: &Value) -> bool {
    const AGENTS: &[&str] = &[
        "claude",
        "codex",
        "gemini",
        "omp",
        "antigravity",
        "opencode",
        "kilo",
        "cursor",
        "copilot",
        "aider",
    ];
    let mut candidates: Vec<&str> = Vec::new();
    collect_process_candidates(val, &mut candidates);
    candidates.into_iter().any(|raw| {
        let first = raw.split_whitespace().next().unwrap_or(raw);
        let base = Path::new(first)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(first)
            .to_ascii_lowercase();
        AGENTS.iter().any(|&a| base == a)
    })
}

fn collect_process_candidates<'a>(val: &'a Value, out: &mut Vec<&'a str>) {
    let Some(obj) = val.as_object() else {
        return;
    };
    for key in [
        "process_name",
        "foreground_process",
        "command",
        "exe",
        "name",
        "agent",
        "agent_kind",
    ] {
        if let Some(s) = obj.get(key).and_then(Value::as_str)
            && !s.is_empty()
        {
            out.push(s);
        }
    }
    for key in ["argv", "args"] {
        if let Some(first) = obj
            .get(key)
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            && !first.is_empty()
        {
            out.push(first);
        }
    }
    for nested in ["process", "foreground", "pane"] {
        if let Some(sub) = obj.get(nested) {
            collect_process_candidates(sub, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_herdr_snapshot_envelope() {
        let raw = json!({
            "snapshot": {
                "focused_workspace_id": "w1",
                "focused_tab_id": "w1:t1",
                "focused_pane_id": "w1:p1",
                "workspaces": [{ "workspace_id": "w1", "label": "app", "focused": true }],
                "tabs": [{ "tab_id": "w1:t1", "workspace_id": "w1", "label": "1 · main", "number": 1 }],
                "agents": [{
                    "pane_id": "w1:p1",
                    "tab_id": "w1:t1",
                    "workspace_id": "w1",
                    "agent": "claude",
                    "agent_status": "working",
                    "terminal_title_stripped": "Fixing bug",
                    "cwd": "/repo"
                }]
            }
        });
        let inner = raw.get("snapshot").cloned().unwrap();
        let snap: Snapshot = serde_json::from_value(inner).unwrap();
        assert_eq!(snap.workspaces.len(), 1);
        assert_eq!(snap.tabs.len(), 1);
        assert_eq!(snap.agents.len(), 1);
        assert_eq!(snap.agents[0].display_title(), "Fixing bug");
        assert!(snap.agents[0].is_agent());
    }

    #[test]
    fn process_info_agent_detection_avoids_substring_false_positives() {
        // CWD containing "company" or "kilobyte" must NOT falsely match "omp" / "kilo".
        let shell_in_company = json!({
            "process_name": "zsh",
            "cwd": "/Users/dev/company/kilobyte-compiler"
        });
        assert!(!process_info_is_agent(&shell_in_company));

        let claude_proc = json!({
            "foreground": { "exe": "/usr/local/bin/claude" }
        });
        assert!(process_info_is_agent(&claude_proc));

        let omp_proc = json!({
            "command": "omp --model sonnet"
        });
        assert!(process_info_is_agent(&omp_proc));
    }

    #[test]
    fn extracts_root_pane_id_from_string_or_object() {
        let obj = json!({ "tab": { "root_pane": { "pane_id": "w1:p9" } } });
        assert_eq!(extract_root_pane_id(&obj).as_deref(), Some("w1:p9"));

        let s = json!({ "tab": { "root_pane": "w1:p8" } });
        assert_eq!(extract_root_pane_id(&s).as_deref(), Some("w1:p8"));
    }
}

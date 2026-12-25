//! End-to-end integration tests for `herdr-omni-launcher`.

#[allow(dead_code)]
#[path = "../src/herdr.rs"]
mod herdr;

use herdr::HerdrClient;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::Command;
use std::thread;

fn bin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_herdr-omni-launcher"))
}

#[test]
fn cli_help_and_version_succeed() {
    let help = Command::new(bin_path()).arg("--help").output().unwrap();
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("--tab"));
    assert!(stdout.contains("--files-mode"));

    let ver = Command::new(bin_path()).arg("--version").output().unwrap();
    assert!(ver.status.success());
}

#[test]
fn mock_herdr_socket_serves_snapshot_and_ansi_read() {
    let tmp = std::env::temp_dir().join(format!("herdr-omni-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let sock_path = tmp.join("herdr.sock");

    let listener = UnixListener::bind(&sock_path).unwrap();
    let server = thread::spawn(move || {
        for stream in listener.incoming().take(3).flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_ok() {
                let req: serde_json::Value = serde_json::from_str(&line).unwrap();
                let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
                let resp = match method {
                    "session.snapshot" => serde_json::json!({
                        "id": "omni",
                        "result": {
                            "snapshot": {
                                "focused_workspace_id": "w1",
                                "focused_tab_id": "w1:t1",
                                "focused_pane_id": "w1:p1",
                                "workspaces": [{ "workspace_id": "w1", "label": "e2e", "focused": true }],
                                "tabs": [{ "tab_id": "w1:t1", "workspace_id": "w1", "label": "1 · main" }],
                                "agents": [{
                                    "pane_id": "w1:p1",
                                    "tab_id": "w1:t1",
                                    "workspace_id": "w1",
                                    "agent": "claude",
                                    "agent_status": "working",
                                    "cwd": "/tmp",
                                    "terminal_title_stripped": "Running e2e"
                                }]
                            }
                        }
                    }),
                    "pane.read" => {
                        let params = req.get("params").expect("pane.read params");
                        assert_eq!(params.get("pane_id").and_then(|v| v.as_str()), Some("w1:p1"));
                        assert_eq!(params.get("source").and_then(|v| v.as_str()), Some("recent"));
                        assert_eq!(params.get("lines").and_then(serde_json::Value::as_u64), Some(20));
                        assert_eq!(params.get("format").and_then(|v| v.as_str()), Some("ansi"));
                        serde_json::json!({
                            "id": "omni",
                            "result": {
                                "read": { "text": "\x1b[32mok\x1b[0m\n" }
                            }
                        })
                    }
                    "pane.send_text" => serde_json::json!({
                        "id": "omni",
                        "error": { "message": "pane missing" }
                    }),
                    _ => serde_json::json!({ "id": "omni", "error": "unknown" }),
                };
                let mut writer = stream;
                let _ = writer.write_all(resp.to_string().as_bytes());
                let _ = writer.write_all(b"\n");
                let _ = writer.flush();
            }
        }
    });

    // Exercise the real HerdrClient against the mock socket.
    let client = HerdrClient::with_socket_path(sock_path, "/nonexistent/herdr");

    let snap = client
        .session_snapshot()
        .expect("HerdrClient::session_snapshot should parse mock socket response");
    assert_eq!(snap.focused_workspace_id.as_deref(), Some("w1"));
    assert_eq!(snap.focused_tab_id.as_deref(), Some("w1:t1"));
    assert_eq!(snap.focused_pane_id.as_deref(), Some("w1:p1"));
    assert_eq!(snap.workspaces.len(), 1);
    assert_eq!(snap.workspaces[0].display_name(), "e2e");
    assert_eq!(snap.tabs.len(), 1);
    assert_eq!(snap.tabs[0].display_name(), "1 · main");
    assert_eq!(snap.agents.len(), 1);
    assert_eq!(snap.agents[0].display_title(), "Running e2e");
    assert!(snap.agents[0].is_agent());

    let ansi = client
        .pane_read("w1:p1", 20)
        .expect("HerdrClient::pane_read should extract ANSI text");
    assert_eq!(ansi, "\x1b[32mok\x1b[0m\n");

    let err = client
        .pane_send_text("w1:p1", "hi")
        .expect_err("HerdrClient::pane_send_text should propagate socket error");
    assert!(err.to_string().contains("pane missing"));

    server.join().expect("mock server thread should not panic");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn print_default_config_and_init_config_work() {
    let bin = env!("CARGO_BIN_EXE_herdr-omni-launcher");

    let out = Command::new(bin)
        .arg("--print-default-config")
        .output()
        .expect("run --print-default-config");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("[tabs]"));
    assert!(stdout.contains("editor = \"auto\""));
    assert!(stdout.contains("diff_tool = \"auto\""));

    let tmp = std::env::temp_dir().join(format!("herdr-omni-init-cfg-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let init = Command::new(bin)
        .arg("--init-config")
        .env("HERDR_PLUGIN_CONFIG_DIR", &tmp)
        .output()
        .expect("run --init-config");
    assert!(init.status.success());
    let written = fs::read_to_string(tmp.join("config.toml")).expect("config.toml created");
    assert!(written.contains("[tabs]"));

    // Second invocation must not overwrite user edits.
    fs::write(tmp.join("config.toml"), "[tabs]\ndisabled = [\"hosts\"]\n").unwrap();
    let init2 = Command::new(bin)
        .arg("--init-config")
        .env("HERDR_PLUGIN_CONFIG_DIR", &tmp)
        .output()
        .expect("run --init-config again");
    assert!(init2.status.success());
    assert!(
        fs::read_to_string(tmp.join("config.toml"))
            .unwrap()
            .contains("disabled = [\"hosts\"]")
    );
    let _ = fs::remove_dir_all(&tmp);
}

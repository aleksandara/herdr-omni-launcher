#!/usr/bin/env python3
"""Minimal mock Herdr Unix socket server for deterministic demo recordings."""

import json
import os
import socket
import sys
import threading

SOCK_PATH = os.environ.get("HERDR_SOCKET_PATH", "/tmp/herdr-demo.sock")
REPO = "/demo-repo"

SNAPSHOT = {
    "focused_workspace_id": "w1",
    "focused_tab_id": "w1:t1",
    "focused_pane_id": "w1:p1",
    "workspaces": [
        {
            "workspace_id": "w1",
            "label": "acme-api",
            "cwd": REPO,
            "git_branch": "main",
            "focused": True,
        },
        {
            "workspace_id": "w2",
            "label": "web-app",
            "cwd": "/demo-web",
            "git_branch": "feat/dashboard",
            "focused": False,
        },
    ],
    "tabs": [
        {"tab_id": "w1:t1", "workspace_id": "w1", "label": "1 · backend", "focused": True},
        {"tab_id": "w1:t2", "workspace_id": "w1", "label": "2 · server"},
        {"tab_id": "w2:t1", "workspace_id": "w2", "label": "1 · ui"},
    ],
    "agents": [
        {
            "pane_id": "w1:p1",
            "tab_id": "w1:t1",
            "workspace_id": "w1",
            "agent": "claude",
            "agent_status": "blocked",
            "cwd": REPO,
            "focused": True,
            "terminal_title_stripped": "Refactor JWT token verification",
        },
        {
            "pane_id": "w1:p2",
            "tab_id": "w1:t1",
            "workspace_id": "w1",
            "agent": "codex",
            "agent_status": "working",
            "cwd": REPO,
            "terminal_title_stripped": "Add rate-limiter integration tests",
        },
        {
            "pane_id": "w2:p1",
            "tab_id": "w2:t1",
            "workspace_id": "w2",
            "agent": "gemini",
            "agent_status": "done",
            "cwd": "/demo-web",
            "terminal_title_stripped": "Audit keyboard accessibility",
        },
    ],
    "panes": [
        {
            "pane_id": "w1:p3",
            "tab_id": "w1:t2",
            "workspace_id": "w1",
            "title": "cargo run",
            "cwd": REPO,
            "terminal_title_stripped": "acme-api dev server :8080",
        }
    ],
}

PANE_OUTPUTS = {
    "w1:p1": (
        "\x1b[1;36m◆ Claude\x1b[0m  \x1b[33mNeeds approval\x1b[0m\n"
        "\x1b[90m────────────────────────────────────────────\x1b[0m\n"
        "I updated \x1b[1msrc/auth.rs\x1b[0m to enforce key rotation and\n"
        "constant-time signature checks in \x1b[36mverify_token()\x1b[0m.\n\n"
        "\x1b[32m+  if claims.exp <= now { return Err(AuthError::Expired); }\x1b[0m\n"
        "\x1b[32m+  verify_hmac_constant_time(&token, &key)?;\x1b[0m\n\n"
        "\x1b[1;33m? Run `cargo test --all-targets`?\x1b[0m\n"
        "  \x1b[1;32m❯ Yes, allow once\x1b[0m   (Alt+A to approve)\n"
        "    No, cancel        (Alt+D to deny)\n"
    ),
    "w1:p2": (
        "\x1b[1;32m● Codex\x1b[0m  \x1b[34mRunning tests...\x1b[0m\n"
        "\x1b[90m────────────────────────────────────────────\x1b[0m\n"
        "\x1b[32m   Compiling\x1b[0m acme-api v0.4.2 (/demo-repo)\n"
        "\x1b[32m    Finished\x1b[0m `test` profile in 1.18s\n"
        "\x1b[32m     Running\x1b[0m tests/rate_limit.rs\n\n"
        "test burst_allows_initial_requests ... \x1b[32mok\x1b[0m\n"
        "test sustained_load_returns_429    ... \x1b[32mok\x1b[0m\n"
        "test sliding_window_recovers       ... \x1b[33mrunning\x1b[0m\n"
    ),
    "w2:p1": (
        "\x1b[1;34m✦ Gemini\x1b[0m  \x1b[32mCompleted\x1b[0m\n"
        "\x1b[90m────────────────────────────────────────────\x1b[0m\n"
        "\x1b[32m✓\x1b[0m Added ARIA labels to command palette modal\n"
        "\x1b[32m✓\x1b[0m Verified Tab/Shift+Tab focus trap\n"
        "\x1b[32m✓\x1b[0m All 42 Playwright checks passing\n"
    ),
    "w1:p3": (
        "\x1b[32mINFO\x1b[0m acme_api::server: listening on \x1b[1;36mhttp://127.0.0.1:8080\x1b[0m\n"
        "\x1b[32mINFO\x1b[0m GET /healthz         \x1b[32m200 OK\x1b[0m  1.2ms\n"
        "\x1b[32mINFO\x1b[0m POST /v1/tokens      \x1b[32m201 Created\x1b[0m  4.8ms\n"
        "\x1b[33mWARN\x1b[0m GET /v1/projects     \x1b[33m401 Unauthorized\x1b[0m  0.6ms\n"
    ),
}


def handle_client(conn: socket.socket) -> None:
    try:
        with conn:
            buf = b""
            while b"\n" not in buf:
                chunk = conn.recv(4096)
                if not chunk:
                    break
                buf += chunk
            if not buf:
                return
            req = json.loads(buf.decode("utf-8", errors="replace").splitlines()[0])
            req_id = req.get("id", "omni")
            method = req.get("method", "")
            params = req.get("params", {}) or {}
            if method == "session.snapshot":
                resp = {"id": req_id, "result": {"snapshot": SNAPSHOT}}
            elif method == "pane.read":
                pid = params.get("pane_id", "w1:p1")
                text = PANE_OUTPUTS.get(pid, "Ready.\n")
                resp = {"id": req_id, "result": {"read": {"text": text}}}
            else:
                resp = {"id": req_id, "result": {"ok": True}}
            conn.sendall((json.dumps(resp) + "\n").encode("utf-8"))
    except Exception:
        pass


def main() -> None:
    if os.path.exists(SOCK_PATH):
        os.unlink(SOCK_PATH)
    srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    srv.bind(SOCK_PATH)
    srv.listen(32)
    while True:
        conn, _ = srv.accept()
        threading.Thread(target=handle_client, args=(conn,), daemon=True).start()


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        sys.exit(0)

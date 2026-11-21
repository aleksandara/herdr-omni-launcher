#!/usr/bin/env bash
set -euo pipefail

export HOME=/tmp/demo-home
export XDG_CONFIG_HOME="$HOME/.config"
export HERDR_SOCKET_PATH=/tmp/herdr-demo.sock
export HERDR_PANE_ID=w1:p1
export HERDR_WORKSPACE_ID=w1
export COLORFGBG="15;0"
export TERM=xterm-256color

rm -rf "$HOME" /demo-repo /demo-web
mkdir -p "$HOME/.config/herdr/plugins/config/herdr-omni-launcher" /demo-repo/src /demo-web

# Herdr theme config (Catppuccin Mocha)
cat > "$HOME/.config/herdr/config.toml" <<'EOF'
[theme]
name = "catppuccin"
EOF

# Launcher plugin config with realistic snippets & projects
cat > "$HOME/.config/herdr/plugins/config/herdr-omni-launcher/config.toml" <<'EOF'
[tabs]
disabled = ["hosts"]

[tools]
editor = "auto"
diff_tool = "auto"
finder = "auto"
grep = "auto"

[[projects]]
name = "acme-api"
path = "/demo-repo"
startup_command = "cargo run"
spawn_agent = "claude api-agent"

[[projects]]
name = "web-app"
path = "/demo-web"
startup_command = "npm run dev"

[[snippets]]
title = "Review uncommitted diff"
body = "Review uncommitted changes in {git_root} for bugs and edge cases."
category = "agent"
auto_submit = true
EOF

# Sample shell history (100% synthetic, isolated inside container $HOME)
export HISTFILE="$HOME/.zsh_history"
cat > "$HOME/.zsh_history" <<'EOF'
: 1700000001:0;cargo test --all-targets
: 1700000002:0;cargo clippy --all-targets -- -D warnings
: 1700000003:0;git log --oneline -n 10
: 1700000004:0;git diff --staged --stat
: 1700000005:0;curl -s http://localhost:8080/healthz | jq .
: 1700000006:0;docker compose up -d postgres redis
EOF

# Create realistic sample Rust repo with git history + staged/unstaged changes
cd /demo-repo
git init -q -b main
git config user.name "Alex Rivera"
git config user.email "alex@acme.dev"

cat > Cargo.toml <<'EOF'
[package]
name = "acme-api"
version = "0.4.2"
edition = "2024"
EOF

cat > Makefile <<'EOF'
dev:
	cargo run

test:
	cargo test --all-targets

lint:
	cargo clippy --all-targets -- -D warnings
EOF

cat > src/main.rs <<'EOF'
mod auth;
mod router;

fn main() {
    let addr = "127.0.0.1:8080";
    println!("acme-api listening on http://{addr}");
    router::serve(addr);
}
EOF

cat > src/auth.rs <<'EOF'
//! JWT authentication and token verification.

#[derive(Debug, PartialEq, Eq)]
pub enum AuthError {
    MissingHeader,
    InvalidSignature,
    Expired,
}

pub fn verify_token(token: &str, secret: &str) -> Result<String, AuthError> {
    if token.is_empty() || secret.is_empty() {
        return Err(AuthError::InvalidSignature);
    }
    Ok(token.to_string())
}
EOF

cat > src/router.rs <<'EOF'
//! HTTP route dispatch for acme-api.

use crate::auth::verify_token;

pub fn serve(addr: &str) {
    let _ = verify_token("demo-jwt", "secret");
    println!("router ready at {addr}");
}
EOF

git add .
git commit -q -m "feat: initial acme-api server and router"

# Create feature branch for git tab
git checkout -q -b feat/oauth
git checkout -q main

# Add a second commit
cat > README.md <<'EOF'
# acme-api

Lightweight authentication and routing service.
EOF
git add README.md
git commit -q -m "docs: add service overview README"

# Staged change in src/auth.rs
cat > src/auth.rs <<'EOF'
//! JWT authentication and constant-time token verification.

#[derive(Debug, PartialEq, Eq)]
pub enum AuthError {
    MissingHeader,
    InvalidSignature,
    Expired,
}

/// Verify a signed bearer token and return the subject claim.
pub fn verify_token(token: &str, secret: &str, now_secs: u64, exp_secs: u64) -> Result<String, AuthError> {
    if token.is_empty() || secret.is_empty() {
        return Err(AuthError::InvalidSignature);
    }
    if exp_secs <= now_secs {
        return Err(AuthError::Expired);
    }
    Ok(token.to_string())
}
EOF
git add src/auth.rs

# Unstaged change in src/router.rs
cat > src/router.rs <<'EOF'
//! HTTP route dispatch for acme-api.

use crate::auth::verify_token;

pub fn serve(addr: &str) {
    let _ = verify_token("demo-jwt", "secret", 1_700_000_000, 1_700_003_600);
    println!("router ready at {addr} (auth enabled)");
}
EOF

# Start mock Herdr socket daemon
python3 /demo/mock-herdr.py &
MOCK_PID=$!
trap 'kill "$MOCK_PID" 2>/dev/null || true' EXIT

for _ in $(seq 1 30); do
    [ -S "$HERDR_SOCKET_PATH" ] && break
    sleep 0.1
done

mkdir -p /out
vhs /demo/demo.tape
ls -lh /out/demo.gif

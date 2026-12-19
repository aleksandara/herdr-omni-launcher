# Contributing to herdr-omni-launcher

Thanks for your interest in contributing!

## Development Requirements

- Rust 1.88 or newer (`rustfmt` and `clippy` components installed)
- Linux or macOS

## Before Opening a Pull Request

Run the same checks that CI enforces:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-targets --all-features --locked
cargo build --release --locked
```

Optional Docker end-to-end suite:

```sh
./scripts/e2e-docker.sh
```

Please keep external tools (`fd`, `rg`, `bat`, `zoxide`, `hunk`, `lazygit`, `yazi`, `gh`, `docker`) optional with graceful fallbacks, and add or update tests for any new behavior or bug fixes.

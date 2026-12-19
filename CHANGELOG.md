# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-19

### Added
- Initial release with up to 10 tabs: All, Commands, Agents, Files, Search, History, Git, Hosts, Processes, and custom Sources.
- Live ANSI previews, sigil scope filters, multi-select batch actions, flexible launch targets (`popup` / `pane` / `tab`), and `herdr-tilish` integration.
- Zero hard external dependencies with auto-detection and pure-Rust fallbacks for `fd`, `rg`, `bat`, `zoxide`, `hunk`, `lazygit`, `yazi`, `gh`, and `docker`.
- Unit and integration test suite (`tests/e2e.rs`), Docker E2E script, and deterministic demo GIF pipeline.
- Release workflow (`.github/workflows/release.yml`) building macOS/Linux (arm64/x86_64) archives with prebuilt-ready `herdr-plugin.toml`, `SHA256SUMS`, per-archive `.sha256` checksums, guarded GitHub build provenance attestations, native `gh release create`, and generated Homebrew formula (`herdr-omni-launcher.rb` for `aleksandara/homebrew-tap`).
- OSS files (`SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, issue templates, PR template).
- CI upgrades: SHA-pinned GitHub Actions with `persist-credentials: false`, `taiki-e/install-action` + `cargo audit`, `fmt`, `MSRV (1.88)`, `version-sync`, macOS/Linux test and build matrices, `--locked` flags, and job timeouts.

### Fixed
- Guard live Home `fd` search against leading-`-` option injection and generation-scoped child cancellation/reaping.
- Ignore `KeyEventKind::Release` events to prevent double keystrokes on Kitty-protocol terminals.
- Restore terminal cursor on drop/panic and cancel stale previews before cache hits.
- Validate git branch names, sanitize remote PR/issue text, validate kill PIDs (`> 1`), propagate `agent_start` errors, and guard `create_pane_for_launch` on snapshot failure.
- Harden live `GitDiffExpr` previews against unsafe git diff flags.
- Restrict `unmetafy_zsh` to zsh history files to avoid corrupting bash UTF-8 containing `0x83`.

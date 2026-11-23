//! Unit tests for action catalog, execution, and shell helpers.

use super::shell::{
    batch_paste_string, editor_open_command, expand_home_var, parse_spawn_agent_input,
    paste_string_for_item, render_custom_command, shell_escape,
};
use super::*;
use crate::config::{LaunchTarget, LauncherConfig, PaneStrategy, ResolvedTools};
use crate::herdr::HerdrClient;
use crate::model::{ActionKind, AppContext, ItemKind, ItemPayload, LauncherItem, StatusTone};
use std::path::{Path, PathBuf};

    fn test_tools_with_hunk() -> ResolvedTools {
        ResolvedTools {
            editor: "fresh".into(),
            diff_tool: Some("hunk".into()),
            git_ui: Some("lazygit".into()),
            file_browser: Some("yazi".into()),
            finder: "fd".into(),
            grep: "rg".into(),
            default_agent: "claude".into(),
            has_gh: true,
            has_docker: true,
            has_zoxide: true,
        }
    }

    fn test_ctx(is_agent_pane: bool) -> AppContext {
        AppContext {
            client: HerdrClient::from_env(),
            config: LauncherConfig::default(),
            tools: test_tools_with_hunk(),
            caller_pane_id: Some("w1:p1".into()),
            caller_workspace_id: Some("w1".into()),
            cwd: PathBuf::from("/repo"),
            git_root: Some(PathBuf::from("/repo")),
            home_dir: PathBuf::from("/home/user"),
            is_agent_pane,
            query_line: None,
        }
    }

    fn make_item(kind: ItemKind, payload: ItemPayload) -> LauncherItem {
        LauncherItem {
            id: "test".into(),
            kind,
            title: "test".into(),
            subtitle: String::new(),
            meta: String::new(),
            shortcut: None,
            indent: 0,
            tree_key: None,
            parent_keys: Vec::new(),
            has_children: false,
            is_focused: false,
            status_glyph: None,
            status_tone: StatusTone::Normal,
            icon: String::new(),
            icon_color: None,
            search_extra: String::new(),
            score_boost: 0,
            payload,
        }
    }

    #[test]
    fn paste_string_prefixes_at_for_agent_panes_and_escapes_for_shells() {
        let item = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/my file.rs"),
                display_path: "my file.rs".into(),
            },
        );
        assert_eq!(
            paste_string_for_item(&test_ctx(true), &item).as_deref(),
            Some("@my file.rs ")
        );
        assert_eq!(
            paste_string_for_item(&test_ctx(false), &item).as_deref(),
            Some("'my file.rs' ")
        );
    }

    #[test]
    fn popup_command_returns_run_in_current_terminal() {
        let ctx = test_ctx(false);
        let item = make_item(
            ItemKind::Command,
            ItemPayload::Command {
                action_name: "cheatsheet".into(),
                command_type: "popup".into(),
                shell_command: Some("echo hi".into()),
                plugin_action: None,
                herdr_subcommand: None,
                description: String::new(),
            },
        );
        let outcome = execute_action(&ctx, &item, ActionKind::RunCommand).unwrap();
        assert_eq!(
            outcome,
            ExecOutcome::RunInCurrentTerminal("cd /repo && echo hi".to_string())
        );
    }

    #[test]
    fn hunk_actions_build_expected_commands_for_staged_and_branch() {
        let ctx = test_ctx(false);
        let staged = make_item(
            ItemKind::GitFile,
            ItemPayload::GitFile {
                path: PathBuf::from("/repo/src/main.rs"),
                rel_path: "src/main.rs".into(),
                status_code: "M".into(),
                staged: true,
                git_root: PathBuf::from("/repo"),
            },
        );
        assert_eq!(
            execute_action(
                &ctx,
                &staged,
                ActionKind::OpenHunkFileDiffIn(LaunchTarget::Popup)
            )
            .unwrap(),
            ExecOutcome::RunInCurrentTerminal(
                "cd /repo && hunk diff --staged -- src/main.rs".into()
            )
        );

        let branch = make_item(
            ItemKind::GitBranch,
            ItemPayload::GitBranch {
                name: "main".into(),
                git_root: PathBuf::from("/repo"),
            },
        );
        assert_eq!(
            execute_action(
                &ctx,
                &branch,
                ActionKind::CompareWithHunkIn(LaunchTarget::Popup)
            )
            .unwrap(),
            ExecOutcome::RunInCurrentTerminal("cd /repo && hunk diff main".into())
        );
    }

    #[test]
    fn plain_git_fallback_works_without_hunk_or_lazygit() {
        let mut ctx = test_ctx(false);
        ctx.tools = ResolvedTools::default();

        let staged = make_item(
            ItemKind::GitFile,
            ItemPayload::GitFile {
                path: PathBuf::from("/repo/src/main.rs"),
                rel_path: "src/main.rs".into(),
                status_code: "M".into(),
                staged: true,
                git_root: PathBuf::from("/repo"),
            },
        );
        assert_eq!(
            execute_action(
                &ctx,
                &staged,
                ActionKind::OpenHunkFileDiffIn(LaunchTarget::Popup)
            )
            .unwrap(),
            ExecOutcome::RunInCurrentTerminal(
                "cd /repo && git diff --color=always --staged -- src/main.rs | less -R".into()
            )
        );

        let untracked = make_item(
            ItemKind::GitFile,
            ItemPayload::GitFile {
                path: PathBuf::from("/repo/new.rs"),
                rel_path: "new.rs".into(),
                status_code: "??".into(),
                staged: false,
                git_root: PathBuf::from("/repo"),
            },
        );
        assert_eq!(
            execute_action(
                &ctx,
                &untracked,
                ActionKind::OpenHunkFileDiffIn(LaunchTarget::Popup)
            )
            .unwrap(),
            ExecOutcome::RunInCurrentTerminal("cd /repo && less -R -- new.rs".into())
        );

        // Optional TUI actions are hidden in catalog when not installed.
        let actions = actions_for_item(&staged, &ctx.config, &ctx.tools);
        assert!(!actions
            .iter()
            .any(|a| matches!(a.kind, ActionKind::OpenLazygitIn(_))));
        assert_eq!(actions[0].label, "Diff");
    }

    #[test]
    fn batch_paste_and_hunk_diff_work_for_multiple_items() {
        let a = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/src/a.rs"),
                display_path: "src/a.rs".into(),
            },
        );
        let b = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/src/b.rs"),
                display_path: "src/b.rs".into(),
            },
        );
        let refs = [&a, &b];
        assert_eq!(
            batch_paste_string(&test_ctx(true), &refs).as_deref(),
            Some("@src/a.rs @src/b.rs ")
        );
        assert_eq!(
            batch_hunk_diff_command(&test_ctx(false), &refs).as_deref(),
            Some("cd /repo && hunk diff -- /repo/src/a.rs /repo/src/b.rs")
        );
    }

    #[test]
    fn git_diff_expr_passes_raw_args_to_hunk() {
        let ctx = test_ctx(false);
        let expr_item = make_item(
            ItemKind::GitDiffExpr,
            ItemPayload::GitDiffExpr {
                expr: "HEAD..main -- src/".into(),
                git_root: PathBuf::from("/repo"),
            },
        );
        assert_eq!(
            execute_action(
                &ctx,
                &expr_item,
                ActionKind::CompareWithHunkIn(LaunchTarget::Popup)
            )
            .unwrap(),
            ExecOutcome::RunInCurrentTerminal("cd /repo && hunk diff HEAD..main -- src/".into())
        );
    }

    #[test]
    fn tilish_dir_actions_collapse_splits_into_single_new_pane() {
        let mut cfg = LauncherConfig::default();
        cfg.layout.pane_strategy = PaneStrategy::Tilish;
        let dir = make_item(
            ItemKind::Dir,
            ItemPayload::Dir {
                path: PathBuf::from("/repo/src"),
                display_path: "src".into(),
            },
        );
        let actions = actions_for_item(&dir, &cfg, &test_tools_with_hunk());
        assert!(actions.iter().any(|a| a.kind == ActionKind::NewPaneInDir));
        assert!(!actions.iter().any(|a| a.kind == ActionKind::SplitPaneRightInDir));
    }

    #[test]
    fn custom_actions_filter_by_context_and_expand_placeholders() {
        let mut cfg = LauncherConfig::default();
        cfg.custom_actions.push(crate::config::CustomActionConfig {
            label: "Open in yazi".into(),
            command: "yazi {dir}".into(),
            contexts: vec!["dir".into()],
            target: LaunchTarget::Popup,
            shortcut: String::new(),
        });
        let dir = make_item(
            ItemKind::Dir,
            ItemPayload::Dir {
                path: PathBuf::from("/repo/my dir"),
                display_path: "my dir".into(),
            },
        );
        let file = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/a.rs"),
                display_path: "a.rs".into(),
            },
        );
        let tools = test_tools_with_hunk();
        assert!(actions_for_item(&dir, &cfg, &tools)
            .iter()
            .any(|a| a.label == "Open in yazi"));
        assert!(!actions_for_item(&file, &cfg, &tools)
            .iter()
            .any(|a| a.label == "Open in yazi"));

        let mut ctx = test_ctx(false);
        ctx.config = cfg;
        let outcome = execute_action(&ctx, &dir, ActionKind::CustomAction(0)).unwrap();
        assert_eq!(
            outcome,
            ExecOutcome::RunInCurrentTerminal("cd '/repo/my dir' && yazi '/repo/my dir'".into())
        );
    }

    #[test]
    fn editor_open_command_formats_line_flags() {
        let p = PathBuf::from("/repo/main.rs");
        assert_eq!(editor_open_command("fresh", &p, None), "fresh /repo/main.rs");
        assert_eq!(
            editor_open_command("fresh", &p, Some(42)),
            "fresh /repo/main.rs:42"
        );
        assert_eq!(
            editor_open_command("nvim", &p, Some(42)),
            "nvim +42 /repo/main.rs"
        );
        assert_eq!(
            editor_open_command("code", &p, Some(42)),
            "code -g /repo/main.rs:42"
        );
    }

    #[test]
    fn custom_actions_expand_rich_agent_and_line_placeholders() {
        use crate::config::CustomActionConfig;
        let mut cfg = LauncherConfig {
            custom_actions: vec![CustomActionConfig {
                label: "Inspect agent".into(),
                command: "echo {pane_id} {tab_id} {workspace_id} {agent_status} {cwd}".into(),
                contexts: vec!["pane".into()],
                target: LaunchTarget::Popup,
                shortcut: String::new(),
            }],
            ..Default::default()
        };
        let mut pane = make_item(
            ItemKind::Agent,
            ItemPayload::Pane {
                pane_id: "w1:p2".into(),
                workspace_id: "w1".into(),
                cwd: PathBuf::from("/repo/sub"),
            },
        );
        pane.parent_keys = vec!["ws:w1".into(), "tab:w1:t1".into()];
        pane.meta = "blocked".into();
        let mut ctx = test_ctx(false);
        ctx.config = cfg.clone();
        let outcome = execute_action(&ctx, &pane, ActionKind::CustomAction(0)).unwrap();
        assert_eq!(
            outcome,
            ExecOutcome::RunInCurrentTerminal(
                "cd /repo/sub && echo w1:p2 w1:t1 w1 blocked /repo/sub".into()
            )
        );

        cfg.custom_actions = vec![CustomActionConfig {
            label: "Jump".into(),
            command: "ed {path}:{line}".into(),
            contexts: vec!["search_match".into()],
            target: LaunchTarget::Popup,
            shortcut: String::new(),
        }];
        ctx.config = cfg;
        let sm = make_item(
            ItemKind::SearchMatch,
            ItemPayload::SearchMatch {
                path: PathBuf::from("/repo/src/lib.rs"),
                rel_path: "src/lib.rs".into(),
                line_num: 99,
            },
        );
        let outcome = execute_action(&ctx, &sm, ActionKind::CustomAction(0)).unwrap();
        assert_eq!(
            outcome,
            ExecOutcome::RunInCurrentTerminal("cd /repo/src && ed /repo/src/lib.rs:99".into())
        );
    }

    #[test]
    fn topology_host_and_worktree_actions_are_registered() {
        let cfg = LauncherConfig::default();
        let pane = make_item(
            ItemKind::Pane,
            ItemPayload::Pane {
                pane_id: "w1:p1".into(),
                workspace_id: "w1".into(),
                cwd: PathBuf::from("/repo"),
            },
        );
        let pane_actions = actions_for_item(&pane, &cfg, &ResolvedTools::default());
        assert!(pane_actions.iter().any(|a| a.kind == ActionKind::ZoomPane));
        assert!(pane_actions
            .iter()
            .any(|a| a.kind == ActionKind::MovePaneToNewTab));
        assert!(pane_actions
            .iter()
            .any(|a| a.kind == ActionKind::MovePaneToNewWorkspace));
        assert!(pane_actions
            .iter()
            .any(|a| a.kind == ActionKind::SwapPane("left")));

        let host = make_item(
            ItemKind::Host,
            ItemPayload::Host {
                id: "box".into(),
                label: "dev@box".into(),
                target: "dev@box".into(),
            },
        );
        let host_actions = actions_for_item(&host, &cfg, &ResolvedTools::default());
        assert!(host_actions
            .iter()
            .any(|a| a.kind == ActionKind::ReconnectHost));
        assert!(host_actions
            .iter()
            .any(|a| a.kind == ActionKind::ListRemoteAgents));

        let wt = make_item(
            ItemKind::GitWorktree,
            ItemPayload::GitWorktree {
                path: PathBuf::from("/repo-wt"),
                branch: "feat/x".into(),
            },
        );
        let wt_actions = actions_for_item(&wt, &cfg, &ResolvedTools::default());
        assert!(wt_actions
            .iter()
            .any(|a| a.kind == ActionKind::OpenHerdrWorktree));
        assert!(wt_actions
            .iter()
            .any(|a| a.kind == ActionKind::RemoveHerdrWorktree));
    }

    #[test]
    fn stash_port_and_session_actions_are_registered() {
        let cfg = LauncherConfig::default();
        let stash = make_item(
            ItemKind::GitStash,
            ItemPayload::GitStash {
                reference: "stash@{0}".into(),
                summary: "wip".into(),
                git_root: PathBuf::from("/repo"),
            },
        );
        let stash_actions = actions_for_item(&stash, &cfg, &ResolvedTools::default());
        assert!(stash_actions
            .iter()
            .any(|a| a.kind == ActionKind::ApplyStash));
        assert!(stash_actions.iter().any(|a| a.kind == ActionKind::PopStash));
        assert!(stash_actions
            .iter()
            .any(|a| a.kind == ActionKind::DropStash));

        let port = make_item(
            ItemKind::Port,
            ItemPayload::Port {
                port: 3000,
                pid: "123".into(),
                process: "node".into(),
                address: "*:3000".into(),
            },
        );
        let port_actions = actions_for_item(&port, &cfg, &ResolvedTools::default());
        assert!(port_actions
            .iter()
            .any(|a| a.kind == ActionKind::OpenPortUrl));
        assert!(port_actions
            .iter()
            .any(|a| a.kind == ActionKind::KillPortProcess { force: false }));

        let proc_item = make_item(
            ItemKind::Process,
            ItemPayload::Process {
                pid: "456".into(),
                ppid: "1".into(),
                cpu: "12.3".into(),
                mem: "1.4".into(),
                user: "alice".into(),
                name: "node".into(),
                command: "node server.js".into(),
            },
        );
        let proc_actions = actions_for_item(&proc_item, &cfg, &ResolvedTools::default());
        assert!(proc_actions.iter().any(|a| a.kind == ActionKind::CopyPid));
        assert!(proc_actions
            .iter()
            .any(|a| a.kind == ActionKind::KillProcess { force: false }));
        assert!(proc_actions
            .iter()
            .any(|a| a.kind == ActionKind::KillProcess { force: true }));

        let session = make_item(
            ItemKind::Session,
            ItemPayload::Session {
                name: "work".into(),
                running: true,
                is_default: false,
            },
        );
        let session_actions = actions_for_item(&session, &cfg, &ResolvedTools::default());
        assert!(session_actions
            .iter()
            .any(|a| a.kind == ActionKind::AttachSession));
        assert!(session_actions
            .iter()
            .any(|a| a.kind == ActionKind::StopSession));
    }

    #[test]
    fn spawn_agent_and_prompt_actions_and_parser() {
        assert_eq!(parse_spawn_agent_input(""), ("claude", "claude"));
        assert_eq!(parse_spawn_agent_input("codex"), ("codex", "codex"));
        assert_eq!(
            parse_spawn_agent_input("claude fix-auth"),
            ("claude", "fix-auth")
        );

        let cfg = LauncherConfig::default();
        let dir = make_item(
            ItemKind::Dir,
            ItemPayload::Dir {
                path: PathBuf::from("/repo"),
                display_path: "/repo".into(),
            },
        );
        let dir_actions = actions_for_item(&dir, &cfg, &ResolvedTools::default());
        assert!(dir_actions
            .iter()
            .any(|a| a.kind == ActionKind::SpawnAgent(LaunchTarget::Pane)));

        let pane = make_item(
            ItemKind::Agent,
            ItemPayload::Pane {
                pane_id: "w1:p2".into(),
                workspace_id: "w1".into(),
                cwd: PathBuf::from("/repo"),
            },
        );
        let pane_actions = actions_for_item(&pane, &cfg, &ResolvedTools::default());
        assert!(pane_actions
            .iter()
            .any(|a| a.kind == ActionKind::PromptAgent));
    }

    #[test]
    fn shell_escape_and_expand_home_handle_edge_cases() {
        assert_eq!(shell_escape(""), "''");
        assert_eq!(shell_escape("~backup"), "'~backup'");
        assert_eq!(shell_escape("foo/bar~1"), "foo/bar~1");
        assert_eq!(
            expand_home_var("echo $HOME $HOMEBREW_PREFIX ${HOME}/bin", "/Users/alex"),
            "echo /Users/alex $HOMEBREW_PREFIX /Users/alex/bin"
        );
    }

    #[test]
    fn editor_open_command_handles_editor_with_flags() {
        assert_eq!(
            editor_open_command("nvim -u NONE", Path::new("src/main.rs"), Some(42)),
            "nvim -u NONE +42 src/main.rs"
        );
    }

    #[test]
    fn render_custom_command_does_not_double_substitute_placeholders() {
        let mut ctx = test_ctx(false);
        ctx.cwd = PathBuf::from("/repo");
        let item = make_item(
            ItemKind::File,
            ItemPayload::File {
                path: PathBuf::from("/repo/{dir}/a.rs"),
                display_path: "{dir}/a.rs".into(),
            },
        );
        let cmd = render_custom_command(&ctx, &item, "echo {path} {dir}", Path::new("/repo/{dir}"));
        assert_eq!(cmd, "echo '/repo/{dir}/a.rs' '/repo/{dir}'");
    }

    #[test]
    fn git_diff_expr_escapes_shell_metacharacters() {
        let ctx = test_ctx(false);
        let item = make_item(
            ItemKind::GitDiffExpr,
            ItemPayload::GitDiffExpr {
                expr: "HEAD^..HEAD; rm -rf /".into(),
                git_root: PathBuf::from("/repo"),
            },
        );
        let out = execute_action(&ctx, &item, ActionKind::CompareWithHunkIn(LaunchTarget::Popup))
            .unwrap();
        assert_eq!(
            out,
            ExecOutcome::RunInCurrentTerminal(
                "cd /repo && hunk diff 'HEAD^..HEAD;' rm -rf /".into()
            )
        );
    }

    #[test]
    fn open_github_web_rejects_non_http_urls() {
        let ctx = test_ctx(false);
        let item = make_item(
            ItemKind::GitHubIssue,
            ItemPayload::GitHubIssue {
                number: 1,
                title: "test".into(),
                author: "alice".into(),
                url: "file:///etc/passwd".into(),
                labels: Vec::new(),
                body: String::new(),
                git_root: PathBuf::from("/repo"),
            },
        );
        let err = execute_action(&ctx, &item, ActionKind::OpenGitHubWeb).unwrap_err();
        assert!(err.to_string().contains("non-HTTP URL"));
    }

    #[test]
    fn keybind_only_herdr_command_errors_instead_of_silently_closing() {
        let ctx = test_ctx(false);
        let mut item = make_item(
            ItemKind::Command,
            ItemPayload::Command {
                action_name: "Command Palette".into(),
                command_type: "herdr".into(),
                shell_command: None,
                plugin_action: None,
                herdr_subcommand: None,
                description: String::new(),
            },
        );
        item.shortcut = Some("prefix+P".into());

        let err = execute_action(&ctx, &item, ActionKind::RunCommand).unwrap_err();
        assert!(err.to_string().contains("prefix+P"));

        let actions = actions_for_item(&item, &ctx.config, &ctx.tools);
        assert!(actions.iter().all(|a| a.kind != ActionKind::RunCommandInNewPane));
        assert!(actions.iter().all(|a| a.kind != ActionKind::CopyCommand));
    }

//! Unit tests for [`App`] state, filtering, search debouncing, and input guards.

use super::*;
use crate::app::modals::InputModal;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use std::path::PathBuf;

fn dummy_agent(id: &str, focused: bool, tone: StatusTone) -> LauncherItem {
    LauncherItem {
        id: id.into(),
        kind: ItemKind::Agent,
        title: id.into(),
        subtitle: String::new(),
        meta: String::new(),
        shortcut: None,
        indent: 2,
        tree_key: None,
        parent_keys: Vec::new(),
        has_children: false,
        is_focused: focused,
        status_glyph: None,
        status_tone: tone,
        icon: String::new(),
        icon_color: None,
        search_extra: String::new(),
        score_boost: 0,
        payload: ItemPayload::Pane {
            pane_id: id.into(),
            workspace_id: "w1".into(),
            cwd: PathBuf::from("/tmp"),
        },
    }
}

#[test]
fn initial_load_selects_first_item_and_query_change_resets_selection() {
    let mut app = test_app(TabId::Agents);
    let items = Arc::new(vec![
        dummy_agent("p1", true, StatusTone::Working),
        dummy_agent("p2", false, StatusTone::Idle),
        dummy_agent("p3", false, StatusTone::Blocked),
    ]);
    app.load_tx
        .send(LoadResult {
            epoch: 0,
            key: CacheKey::Agents,
            items: Arc::clone(&items),
            is_live_refresh: false,
            search_gen: None,
        })
        .unwrap();
    app.drain_background();
    assert_eq!(app.selected, 0);

    // Move selection to index 2, then type a query -> selection resets to 0.
    app.selected = 2;
    app.handle_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
    assert_eq!(app.selected, 0);

    // Move selection to index 2, then live refresh preserves the same item by ID.
    app.query.clear();
    app.refilter();
    app.selected = 2;
    app.load_tx
        .send(LoadResult {
            epoch: 0,
            key: CacheKey::Agents,
            items,
            is_live_refresh: true,
            search_gen: None,
        })
        .unwrap();
    app.drain_background();
    assert_eq!(app.selected, 2);
}

#[test]
fn detects_git_diff_expressions() {
    assert!(looks_like_git_diff_expr("HEAD..main"));
    assert!(looks_like_git_diff_expr("main...feature"));
    assert!(looks_like_git_diff_expr("HEAD~3"));
    assert!(looks_like_git_diff_expr("--staged"));
    assert!(looks_like_git_diff_expr("main feature"));
    assert!(!looks_like_git_diff_expr("main"));
}

#[test]
fn parses_file_line_suffix() {
    assert_eq!(
        parse_file_line_query("src/main.rs:42"),
        ("src/main.rs", Some(42))
    );
    assert_eq!(parse_file_line_query("src/main.rs"), ("src/main.rs", None));
}

fn test_app(initial_tab: TabId) -> App {
    let (load_tx, load_rx) = mpsc::channel();
    let (preview_tx, preview_rx) = mpsc::channel();
    App {
        ctx: AppContext {
            cwd: PathBuf::from("/tmp"),
            git_root: Some(PathBuf::from("/tmp")),
            home_dir: PathBuf::from("/tmp"),
            caller_pane_id: None,
            caller_workspace_id: None,
            is_agent_pane: false,
            client: crate::herdr::HerdrClient::from_env(),
            config: crate::config::LauncherConfig::default(),
            tools: crate::config::ResolvedTools::default(),
            query_line: None,
        },
        theme: Theme::from_name("herdr-dark"),
        fuzzy: FuzzyEngine::new(),
        mru: MruStore::default(),
        active_tab: initial_tab,
        file_mode: FileSubMode::Files,
        git_mode: GitSubMode::All,
        process_mode: ProcessSubMode::All,
        source_idx: 0,
        scope_filter: ScopeFilter::None,
        query: String::new(),
        items: Arc::new(Vec::new()),
        visible: Vec::new(),
        selected: 0,
        scroll_offset: 0,
        collapsed_keys: HashSet::new(),
        marked_ids: HashSet::new(),
        cache: HashMap::new(),
        loading_key: None,
        load_epoch: 0,
        live_refresh_in_flight: Arc::new(AtomicBool::new(false)),
        pending_search_at: None,
        search_gen: 0,
        home_search_gen: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        active_home_child: Arc::new(std::sync::Mutex::new(None)),
        load_tx,
        load_rx,
        show_preview: false,
        preview: PreviewContent::default(),
        preview_scroll: None,
        preview_selection: None,
        preview_gen: 0,
        preview_cache: HashMap::new(),
        preview_tx,
        preview_rx,
        actions_open: false,
        action_query: String::new(),
        all_actions: Vec::new(),
        filtered_actions: Vec::new(),
        action_selected: 0,
        action_submenu: None,
        status_message: None,
        rename_state: None,
        close_confirm: None,
        input_modal: None,
        last_refresh: Instant::now(),
        regions: UiRegions::default(),
        needs_redraw: true,
        should_quit: false,
        pending_terminal_cmd: None,
    }
}

#[test]
fn git_diff_expr_refilter_does_not_duplicate_or_oob() {
    let mut app = test_app(TabId::Git);
    app.items = Arc::new(vec![dummy_agent("main", false, StatusTone::Idle)]);

    // Typing a git diff expression adds exactly one GitDiffExpr row.
    app.query = "HEAD..main".to_string();
    app.refilter();
    let diff_rows = app
        .visible
        .iter()
        .filter(|r| app.items[r.item_idx].kind == ItemKind::GitDiffExpr)
        .count();
    assert_eq!(diff_rows, 1);

    // Updating the query replaces it rather than duplicating.
    app.query = "HEAD~2..main".to_string();
    app.refilter();
    let diff_rows = app
        .visible
        .iter()
        .filter(|r| app.items[r.item_idx].kind == ItemKind::GitDiffExpr)
        .count();
    assert_eq!(diff_rows, 1);

    // Clearing the query removes the synthetic item and leaves all visible indices in bounds.
    app.query.clear();
    app.refilter();
    for row in &app.visible {
        assert!(row.item_idx < app.items.len());
        assert_ne!(app.items[row.item_idx].kind, ItemKind::GitDiffExpr);
    }
}

#[test]
fn stale_search_results_are_dropped_by_generation() {
    let mut app = test_app(TabId::Search);
    app.search_gen = 5;
    let stale = LoadResult {
        epoch: 0,
        key: CacheKey::Search,
        items: Arc::new(vec![dummy_agent("stale", false, StatusTone::Idle)]),
        is_live_refresh: false,
        search_gen: Some(4),
    };
    app.load_tx.send(stale).unwrap();
    app.drain_background();
    assert!(app.items.is_empty());

    let fresh = LoadResult {
        epoch: 0,
        key: CacheKey::Search,
        items: Arc::new(vec![dummy_agent("fresh", false, StatusTone::Idle)]),
        is_live_refresh: false,
        search_gen: Some(5),
    };
    app.load_tx.send(fresh).unwrap();
    app.drain_background();
    assert_eq!(app.items.len(), 1);
    assert_eq!(app.items[0].id, "fresh");
}

#[test]
fn ctrl_u_on_search_clears_items_and_tab_switch_cancels_debounce() {
    let mut app = test_app(TabId::Search);
    app.query = "needle".to_string();
    app.items = Arc::new(vec![dummy_agent("needle_hit", false, StatusTone::Idle)]);
    app.refilter();
    assert_eq!(app.visible.len(), 1);

    app.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    assert_eq!(app.query, "");
    assert!(app.items.is_empty());
    assert!(app.visible.is_empty());

    // Pending search debounce is cleared on tab switch.
    app.pending_search_at = Instant::now().checked_sub(Duration::from_secs(1));
    app.cache.insert(
        CacheKey::Git(GitSubMode::All),
        Arc::new(vec![dummy_agent("g1", false, StatusTone::Idle)]),
    );
    app.switch_tab(TabId::Git);
    assert!(app.pending_search_at.is_none());
    app.maybe_fire_debounced_search();
    assert_eq!(app.items.len(), 1);
}

#[test]
fn unhandled_ctrl_alt_keys_do_not_leak_and_disabled_tabs_are_blocked() {
    let mut app = test_app(TabId::Git);
    app.ctx.config.features.ripgrep_search = false;
    app.ctx.config.features.zoxide = false;

    // Disabled tab cannot be switched to.
    app.switch_tab(TabId::Search);
    assert_eq!(app.active_tab, TabId::Git);

    // Disabled file mode cannot be switched to.
    app.switch_file_mode(FileSubMode::Zoxide);
    assert_eq!(app.file_mode, FileSubMode::Files);

    // Unhandled Ctrl+l / Alt+b must not insert characters into query.
    app.handle_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL));
    app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::ALT));
    assert_eq!(app.query, "");

    // Mouse clicks while input_modal is open do nothing.
    app.input_modal = Some(InputModal::AgentPrompt {
        title: "Prompt".into(),
        hint: "Hint".into(),
        pane_ids: vec!["p1".into()],
        input: String::new(),
    });
    app.regions
        .tabs
        .push((ratatui::layout::Rect::new(0, 0, 10, 1), TabId::All));
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 2,
        row: 0,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(app.active_tab, TabId::Git);
}

#[test]
fn pivot_cwd_switches_context_clears_cache_and_opens_files() {
    let mut app = test_app(TabId::All);
    app.query = "old".to_string();
    app.cache.insert(CacheKey::All, Arc::new(Vec::new()));
    let target = std::env::temp_dir();
    app.pivot_cwd(&target);
    assert_eq!(app.ctx.cwd, target);
    assert_eq!(app.query, "");
    assert!(app.cache.is_empty());
    assert_eq!(app.active_tab, TabId::Files);
    assert_eq!(app.file_mode, FileSubMode::Files);
    assert!(
        app.status_message
            .as_deref()
            .unwrap_or("")
            .contains("Browsing ")
    );
}

#[test]
fn jump_to_next_blocked_agent_cycles_blocked_items() {
    let mut app = test_app(TabId::Agents);
    app.items = Arc::new(vec![
        dummy_agent("p1", false, StatusTone::Working),
        dummy_agent("p2", false, StatusTone::Blocked),
        dummy_agent("p3", false, StatusTone::Idle),
        dummy_agent("p4", false, StatusTone::Blocked),
    ]);
    app.refilter();
    app.selected = 0;
    app.jump_to_next_blocked_agent();
    assert_eq!(app.selected, 1);
    app.jump_to_next_blocked_agent();
    assert_eq!(app.selected, 3);
    app.jump_to_next_blocked_agent();
    assert_eq!(app.selected, 1);
}

#[test]
fn preview_mouse_drag_selects_and_scroll_clears() {
    use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use ratatui::layout::Rect;

    let mut app = test_app(TabId::Files);
    app.show_preview = true;
    app.regions.preview_inner_area = Rect::new(50, 4, 30, 10);
    app.regions.preview_rows = vec![
        "fn main() { println!(\"hi\"); }"
            .chars()
            .map(|c| Some(c.to_string()))
            .collect(),
    ];

    let ev = |kind, column, row| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };

    // Click without drag clears selection
    app.handle_mouse(ev(MouseEventKind::Down(MouseButton::Left), 53, 4));
    assert!(app.preview_selection.is_some());
    app.handle_mouse(ev(MouseEventKind::Up(MouseButton::Left), 53, 4));
    assert!(app.preview_selection.is_none());

    // Drag selection copies and sets status_message
    app.handle_mouse(ev(MouseEventKind::Down(MouseButton::Left), 53, 4));
    app.handle_mouse(ev(MouseEventKind::Drag(MouseButton::Left), 58, 4));
    app.handle_mouse(ev(MouseEventKind::Up(MouseButton::Left), 58, 4));
    let sel = app
        .preview_selection
        .expect("selection should remain highlighted");
    assert!(!sel.active);
    assert_eq!(sel.anchor, (53, 4));
    assert_eq!(sel.head, (58, 4));
    assert!(
        app.status_message
            .as_deref()
            .unwrap_or("")
            .contains("Copied 6 chars")
    );

    // Scrolling preview clears selection
    app.scroll_preview(3);
    assert!(app.preview_selection.is_none());
}

#[test]
fn action_submenu_drills_in_backs_out_flattens_on_search_and_collapses_single_target() {
    let mut app = test_app(TabId::Files);
    app.items = Arc::new(vec![LauncherItem {
        id: "f1".into(),
        kind: ItemKind::File,
        title: "main.rs".into(),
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
        payload: ItemPayload::File {
            path: PathBuf::from("/tmp/main.rs"),
            display_path: "main.rs".into(),
        },
    }]);
    app.refilter();

    // Default config has 3 editor targets -> grouped submenu entry at index 1.
    app.open_actions_modal();
    assert!(app.filtered_actions[1].is_group());
    assert_eq!(app.filtered_actions[1].children.len(), 3);

    // Press Down + Enter -> enters submenu instead of closing modal.
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(app.actions_open);
    assert!(app.action_submenu.is_some());
    assert_eq!(app.filtered_actions.len(), 3);

    // Esc pops back to parent list and restores cursor to index 1.
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(app.actions_open);
    assert!(app.action_submenu.is_none());
    assert_eq!(app.action_selected, 1);

    // Typing "tab" at top level flattens groups and finds the leaf directly.
    for c in "tab".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    assert_eq!(app.filtered_actions.len(), 1);
    assert!(!app.filtered_actions[0].is_group());
    assert!(app.filtered_actions[0].label.contains("New tab"));

    // Configuring a single target collapses the group into a direct leaf (no submenu).
    app.ctx.config.launch.editor =
        crate::config::TargetList::new(vec![crate::config::LaunchTarget::Pane]);
    app.open_actions_modal();
    assert!(!app.filtered_actions[1].is_group());
    assert_eq!(
        app.filtered_actions[1].kind,
        crate::model::ActionKind::OpenEditorIn(crate::config::LaunchTarget::Pane)
    );
}

#[test]
fn rename_workspace_command_and_f2_open_rename_prompt() {
    let mut app = test_app(TabId::Commands);
    app.ctx.caller_workspace_id = Some("ws-42".into());
    app.items = Arc::new(vec![LauncherItem {
        id: "herdr_action:rename_workspace".into(),
        kind: ItemKind::Command,
        title: "Rename Workspace".into(),
        subtitle: "herdr action: rename_workspace (prompt for name)".into(),
        meta: "herdr".into(),
        shortcut: Some("prefix+shift+w".into()),
        indent: 0,
        tree_key: None,
        parent_keys: Vec::new(),
        has_children: false,
        is_focused: false,
        status_glyph: None,
        status_tone: StatusTone::Normal,
        icon: "⚙".into(),
        icon_color: None,
        search_extra: "rename_workspace".into(),
        score_boost: 5,
        payload: ItemPayload::Command {
            action_name: "Rename Workspace".into(),
            command_type: "herdr".into(),
            shell_command: None,
            plugin_action: None,
            herdr_subcommand: None,
            description: String::new(),
        },
    }]);
    app.refilter();

    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(!app.should_quit);
    assert!(app.rename_state.is_some());
    assert!(
        app.active_footer_prompt()
            .unwrap_or_default()
            .starts_with("Rename:")
    );

    // Esc cancels rename prompt without quitting.
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(app.rename_state.is_none());
    assert!(!app.should_quit);

    // Ctrl+R on a Workspace item also opens the inline rename prompt prefilled with its title.
    app.items = Arc::new(vec![LauncherItem {
        id: "ws:ws-42".into(),
        kind: ItemKind::Workspace,
        title: "my-ws".into(),
        subtitle: String::new(),
        meta: String::new(),
        shortcut: None,
        indent: 0,
        tree_key: None,
        parent_keys: Vec::new(),
        has_children: false,
        is_focused: true,
        status_glyph: None,
        status_tone: StatusTone::Normal,
        icon: "▣".into(),
        icon_color: None,
        search_extra: String::new(),
        score_boost: 0,
        payload: ItemPayload::Workspace {
            workspace_id: "ws-42".into(),
            cwd: std::path::PathBuf::from("/tmp"),
        },
    }]);
    app.refilter();
    app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    assert!(
        app.active_footer_prompt()
            .unwrap_or_default()
            .starts_with("Rename: my-ws")
    );
}

#[test]
fn home_query_results_drop_stale_generations_and_do_not_overwrite_browse_cache() {
    let mut app = test_app(TabId::Files);
    app.file_mode = FileSubMode::Home;
    app.cache.insert(
        CacheKey::Files(FileSubMode::Home),
        Arc::new(vec![dummy_agent("browse", false, StatusTone::Normal)]),
    );
    app.search_gen = 3;

    app.load_tx
        .send(LoadResult {
            epoch: 0,
            key: CacheKey::Files(FileSubMode::Home),
            items: Arc::new(vec![dummy_agent("stale", false, StatusTone::Normal)]),
            is_live_refresh: false,
            search_gen: Some(2),
        })
        .unwrap();
    app.load_tx
        .send(LoadResult {
            epoch: 0,
            key: CacheKey::Files(FileSubMode::Home),
            items: Arc::new(vec![dummy_agent("fresh", false, StatusTone::Normal)]),
            is_live_refresh: false,
            search_gen: Some(3),
        })
        .unwrap();

    app.drain_background();
    assert_eq!(app.items.len(), 1);
    assert_eq!(app.items[0].id, "fresh");
    assert_eq!(
        app.cache.get(&CacheKey::Files(FileSubMode::Home)).unwrap()[0].id,
        "browse"
    );
}

#[test]
fn typing_in_home_mode_schedules_debounced_search() {
    let mut app = test_app(TabId::Files);
    app.file_mode = FileSubMode::Home;
    app.handle_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
    assert_eq!(app.query, "t");
    assert!(app.pending_search_at.is_some());
}

#[test]
fn stale_epoch_results_are_dropped_after_pivot_cwd() {
    let mut app = test_app(TabId::Files);
    let old_epoch = app.load_epoch;
    let target = std::env::temp_dir();
    app.pivot_cwd(&target);
    assert_ne!(app.load_epoch, old_epoch);

    let key = app.current_cache_key();
    app.load_tx
        .send(LoadResult {
            epoch: old_epoch,
            key,
            items: Arc::new(vec![dummy_agent("stale_cwd", false, StatusTone::Idle)]),
            is_live_refresh: false,
            search_gen: None,
        })
        .unwrap();
    app.drain_background();
    assert!(app.items.is_empty());
    assert!(!app.cache.contains_key(&key));

    app.load_tx
        .send(LoadResult {
            epoch: app.load_epoch,
            key,
            items: Arc::new(vec![dummy_agent("fresh_cwd", false, StatusTone::Idle)]),
            is_live_refresh: false,
            search_gen: None,
        })
        .unwrap();
    app.drain_background();
    assert_eq!(app.items.len(), 1);
    assert_eq!(app.items[0].id, "fresh_cwd");
}

#[test]
fn maybe_live_refresh_skips_spawn_while_in_flight() {
    let mut app = test_app(TabId::Agents);
    app.last_refresh = Instant::now()
        .checked_sub(Duration::from_secs(5))
        .expect("subtract 5s from Instant");
    app.live_refresh_in_flight.store(true, Ordering::Release);

    app.maybe_live_refresh();

    assert!(
        app.last_refresh.elapsed() >= Duration::from_secs(4),
        "maybe_live_refresh should return early without resetting last_refresh while in flight"
    );
}

//! Application state machine, background loaders, and event loop.

use crate::actions::{
    ExecOutcome, actions_for_item, batch_hunk_diff_command, execute_action, execute_batch_default,
};
use crate::config::LaunchTarget;
use crate::fuzzy::FuzzyEngine;
use crate::model::{
    ActionEntry, ActionKind, AppContext, FileSubMode, GitSubMode, ItemKind, ItemPayload,
    LauncherItem, ProcessSubMode, ScopeFilter, StatusTone, TabId,
};
use crate::mru::MruStore;
use crate::preview::{PreviewContent, load_preview};
use crate::providers;
use crate::theme::Theme;
use crate::ui::{self, UiRegions, UiState, VisibleRow, compute_scroll_offset};
use anyhow::Result;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyModifiers,
    MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum CacheKey {
    All,
    Commands,
    Agents,
    Search,
    History,
    Hosts,
    Files(FileSubMode),
    Git(GitSubMode),
    Processes(ProcessSubMode),
}

struct LoadResult {
    key: CacheKey,
    items: Arc<Vec<LauncherItem>>,
    is_live_refresh: bool,
    search_gen: Option<u64>,
}

#[derive(Clone, Debug)]
struct RenameState {
    target_id: String,
    is_tab: bool,
    input: String,
}

#[derive(Clone, Debug)]
struct CloseConfirm {
    target_id: String,
    is_tab: bool,
    label: String,
}

struct PreviewResult {
    generation: u64,
    cache_key: Option<String>,
    content: PreviewContent,
}

pub struct App {
    ctx: AppContext,
    theme: Theme,
    fuzzy: FuzzyEngine,
    mru: MruStore,

    active_tab: TabId,
    file_mode: FileSubMode,
    git_mode: GitSubMode,
    process_mode: ProcessSubMode,
    scope_filter: ScopeFilter,

    query: String,
    items: Arc<Vec<LauncherItem>>,
    visible: Vec<VisibleRow>,
    selected: usize,
    scroll_offset: usize,
    collapsed_keys: HashSet<String>,
    marked_ids: HashSet<String>,

    cache: HashMap<CacheKey, Arc<Vec<LauncherItem>>>,
    loading_key: Option<CacheKey>,
    pending_search_at: Option<Instant>,
    search_gen: u64,
    load_tx: Sender<LoadResult>,
    load_rx: Receiver<LoadResult>,

    show_preview: bool,
    preview: PreviewContent,
    preview_scroll: Option<u16>,
    preview_gen: u64,
    preview_cache: HashMap<String, PreviewContent>,
    preview_tx: Sender<PreviewResult>,
    preview_rx: Receiver<PreviewResult>,

    actions_open: bool,
    action_query: String,
    all_actions: Vec<ActionEntry>,
    filtered_actions: Vec<ActionEntry>,
    action_selected: usize,

    status_message: Option<String>,
    rename_state: Option<RenameState>,
    close_confirm: Option<CloseConfirm>,
    input_modal: Option<InputModal>,
    last_refresh: Instant,
    regions: UiRegions,
    needs_redraw: bool,
    should_quit: bool,
    pending_terminal_cmd: Option<String>,
}

#[derive(Clone, Debug)]
enum InputModal {
    AgentPrompt {
        title: String,
        hint: String,
        pane_ids: Vec<String>,
        input: String,
    },
    SpawnAgent {
        title: String,
        hint: String,
        cwd: std::path::PathBuf,
        target: LaunchTarget,
        workspace_id: Option<String>,
        input: String,
    },
}

impl InputModal {
    fn as_ui_tuple(&self) -> (&str, &str, &str) {
        match self {
            InputModal::AgentPrompt {
                title, hint, input, ..
            }
            | InputModal::SpawnAgent {
                title, hint, input, ..
            } => (title.as_str(), hint.as_str(), input.as_str()),
        }
    }
}

impl App {
    #[must_use]
    pub fn new(
        initial_tab: TabId,
        initial_file_mode: FileSubMode,
        show_preview: bool,
    ) -> Self {
        let ctx = AppContext::discover();
        let theme = Theme::load();
        let (load_tx, load_rx) = mpsc::channel();
        let (preview_tx, preview_rx) = mpsc::channel();

        let active_tab = if initial_tab.is_enabled(&ctx.config) {
            initial_tab
        } else {
            TabId::enabled_tabs(&ctx.config)
                .into_iter()
                .next()
                .unwrap_or(TabId::All)
        };
        let file_mode = if initial_file_mode.is_enabled(&ctx.config) {
            initial_file_mode
        } else {
            FileSubMode::Files
        };

        let mut app = Self {
            ctx,
            theme,
            fuzzy: FuzzyEngine::new(),
            mru: MruStore::load_default(),
            active_tab,
            file_mode,
            git_mode: GitSubMode::All,
            process_mode: ProcessSubMode::All,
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
            pending_search_at: None,
            search_gen: 0,
            load_tx,
            load_rx,
            show_preview,
            preview: PreviewContent::default(),
            preview_scroll: None,
            preview_gen: 0,
            preview_cache: HashMap::new(),
            preview_tx,
            preview_rx,
            actions_open: false,
            action_query: String::new(),
            all_actions: Vec::new(),
            filtered_actions: Vec::new(),
            action_selected: 0,
            status_message: None,
            rename_state: None,
            close_confirm: None,
            input_modal: None,
            last_refresh: Instant::now(),
            regions: UiRegions::default(),
            needs_redraw: true,
            should_quit: false,
            pending_terminal_cmd: None,
        };
        app.activate_current_tab();
        app
    }

    pub fn run(&mut self) -> Result<()> {
        struct TerminalGuard;
        impl Drop for TerminalGuard {
            fn drop(&mut self) {
                let _ = disable_raw_mode();
                let mut out = io::stdout();
                let _ = execute!(out, LeaveAlternateScreen, DisableMouseCapture);
            }
        }

        enable_raw_mode()?;
        let guard = TerminalGuard;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        terminal.clear()?;

        let res = self.event_loop(&mut terminal);

        let _ = terminal.show_cursor();
        drop(terminal);
        drop(guard);

        if let Some(cmd) = self.pending_terminal_cmd.take() {
            let _ = std::process::Command::new("sh")
                .args(["-c", &cmd])
                .current_dir(&self.ctx.cwd)
                .status();
        }
        res
    }

    fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<()> {
        while !self.should_quit {
            self.drain_background();
            self.maybe_live_refresh();
            self.maybe_fire_debounced_search();

            if self.needs_redraw {
                let dynamic_status = self.active_footer_prompt();
                let status_ref = dynamic_status.as_deref().or(self.status_message.as_deref());
                let enabled_tabs = TabId::enabled_tabs(&self.ctx.config);
                let enabled_file_modes = FileSubMode::enabled_modes(&self.ctx.config);
                let state = UiState {
                    theme: &self.theme,
                    active_tab: self.active_tab,
                    enabled_tabs: &enabled_tabs,
                    file_mode: self.file_mode,
                    enabled_file_modes: &enabled_file_modes,
                    git_mode: self.git_mode,
                    process_mode: self.process_mode,
                    scope_filter: self.scope_filter,
                    query: &self.query,
                    is_loading: self.loading_key == Some(self.current_cache_key()),
                    is_agent_pane: self.ctx.is_agent_pane,
                    items: &self.items,
                    visible: &self.visible,
                    selected: self.selected,
                    scroll_offset: self.scroll_offset,
                    collapsed_keys: &self.collapsed_keys,
                    marked_ids: &self.marked_ids,
                    show_preview: self.show_preview,
                    preview: &self.preview,
                    preview_scroll: self.preview_scroll,
                    actions_open: self.actions_open,
                    action_query: &self.action_query,
                    actions: &self.filtered_actions,
                    action_selected: self.action_selected,
                    input_modal: self.input_modal.as_ref().map(InputModal::as_ui_tuple),
                    status_message: status_ref,
                };
                terminal.draw(|f| ui::draw(f, &state, &mut self.regions))?;
                self.scroll_offset = self.regions.list_scroll_offset;
                self.needs_redraw = false;
            }

            let poll_ms = if self.pending_search_at.is_some() || self.loading_key.is_some() {
                25
            } else {
                120
            };
            if event::poll(Duration::from_millis(poll_ms))? {
                match event::read()? {
                    Event::Key(key) => {
                        self.handle_key(key);
                        self.needs_redraw = true;
                    }
                    Event::Mouse(mouse) => {
                        self.handle_mouse(mouse);
                        self.needs_redraw = true;
                    }
                    Event::Resize(_, _) => {
                        self.needs_redraw = true;
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn drain_background(&mut self) {
        while let Ok(res) = self.load_rx.try_recv() {
            if res.key == CacheKey::Search && res.search_gen != Some(self.search_gen) {
                continue;
            }
            let is_current = res.key == self.current_cache_key();
            if self.loading_key == Some(res.key) {
                self.loading_key = None;
            }
            self.cache.insert(res.key, Arc::clone(&res.items));
            if is_current {
                let prev_id = self.selected_item().map(|i| i.id.clone());
                self.items = res.items;
                self.refilter();
                if res.is_live_refresh {
                    if let Some(pid) = prev_id
                        && let Some(pos) = self
                            .visible
                            .iter()
                            .position(|r| self.items[r.item_idx].id == pid)
                    {
                        self.selected = pos;
                    }
                } else if self.query.trim().is_empty()
                    && matches!(self.active_tab, TabId::Agents | TabId::All)
                {
                    self.selected = pick_smart_default_index(&self.items, &self.visible);
                }
                self.trigger_preview();
            }
            self.needs_redraw = true;
        }

        while let Ok(prev) = self.preview_rx.try_recv() {
            if let Some(key) = prev.cache_key {
                if self.preview_cache.len() >= 64 {
                    self.preview_cache.clear();
                }
                self.preview_cache.insert(key, prev.content.clone());
            }
            if prev.generation == self.preview_gen {
                self.preview = prev.content;
                self.needs_redraw = true;
            }
        }
    }

    fn current_cache_key(&self) -> CacheKey {
        match self.active_tab {
            TabId::All => CacheKey::All,
            TabId::Commands => CacheKey::Commands,
            TabId::Agents => CacheKey::Agents,
            TabId::Search => CacheKey::Search,
            TabId::History => CacheKey::History,
            TabId::Hosts => CacheKey::Hosts,
            TabId::Files => CacheKey::Files(self.file_mode),
            TabId::Git => CacheKey::Git(self.git_mode),
            TabId::Processes => CacheKey::Processes(self.process_mode),
        }
    }

    fn activate_current_tab(&mut self) {
        if self.active_tab == TabId::Search {
            self.spawn_search_load();
            return;
        }
        let key = self.current_cache_key();
        if let Some(cached) = self.cache.get(&key) {
            self.items = Arc::clone(cached);
            self.loading_key = None;
            self.refilter();
            self.trigger_preview();
            return;
        }

        self.items = Arc::new(Vec::new());
        self.visible.clear();
        self.selected = 0;
        self.scroll_offset = 0;
        self.preview = PreviewContent::default();
        self.loading_key = Some(key);

        let ctx = self.ctx.clone();
        let tab = self.active_tab;
        let file_mode = self.file_mode;
        let git_mode = self.git_mode;
        let process_mode = self.process_mode;
        let query = self.query.clone();
        let tx = self.load_tx.clone();

        std::thread::spawn(move || {
            let items = Arc::new(providers::load_tab(
                &ctx,
                tab,
                file_mode,
                git_mode,
                process_mode,
                &query,
            ));
            let _ = tx.send(LoadResult {
                key,
                items,
                is_live_refresh: false,
                search_gen: None,
            });
        });
    }

    fn maybe_live_refresh(&mut self) {
        if self.active_tab != TabId::Agents
            || self.loading_key.is_some()
            || self.actions_open
            || self.rename_state.is_some()
            || self.close_confirm.is_some()
            || self.input_modal.is_some()
            || self.last_refresh.elapsed() < Duration::from_millis(1500)
        {
            return;
        }
        self.last_refresh = Instant::now();
        let key = self.current_cache_key();
        let ctx = self.ctx.clone();
        let tab = self.active_tab;
        let file_mode = self.file_mode;
        let git_mode = self.git_mode;
        let process_mode = self.process_mode;
        let query = self.query.clone();
        let tx = self.load_tx.clone();
        std::thread::spawn(move || {
            let items = Arc::new(providers::load_tab(
                &ctx,
                tab,
                file_mode,
                git_mode,
                process_mode,
                &query,
            ));
            let _ = tx.send(LoadResult {
                key,
                items,
                is_live_refresh: true,
                search_gen: None,
            });
        });
    }

    fn maybe_fire_debounced_search(&mut self) {
        if self.active_tab != TabId::Search {
            self.pending_search_at = None;
            return;
        }
        if let Some(at) = self.pending_search_at
            && at.elapsed() >= Duration::from_millis(80)
        {
            self.pending_search_at = None;
            self.spawn_search_load();
        }
    }

    fn active_footer_prompt(&self) -> Option<String> {
        if let Some(ren) = &self.rename_state {
            return Some(format!(
                "Rename: {}▏   [Enter] save · [Esc] cancel",
                ren.input
            ));
        }
        if let Some(cc) = &self.close_confirm {
            return Some(format!(
                "Close '{}'?   [Enter / y] confirm · [Esc / n] cancel",
                cc.label
            ));
        }
        None
    }

    fn spawn_search_load(&mut self) {
        self.search_gen = self.search_gen.wrapping_add(1);
        let generation = self.search_gen;
        if self.query.trim().len() < 2 {
            self.items = Arc::new(Vec::new());
            self.visible.clear();
            self.selected = 0;
            self.preview = PreviewContent::default();
            self.loading_key = None;
            return;
        }
        self.loading_key = Some(CacheKey::Search);
        let ctx = self.ctx.clone();
        let query = self.query.clone();
        let tx = self.load_tx.clone();
        std::thread::spawn(move || {
            let items = Arc::new(providers::load_tab(
                &ctx,
                TabId::Search,
                FileSubMode::Files,
                GitSubMode::All,
                ProcessSubMode::All,
                &query,
            ));
            let _ = tx.send(LoadResult {
                key: CacheKey::Search,
                items,
                is_live_refresh: false,
                search_gen: Some(generation),
            });
        });
    }

    fn refilter(&mut self) {
        // Remove any previous synthetic GitDiffExpr item before scoring so indices stay valid.
        if self
            .items
            .last()
            .is_some_and(|i| i.kind == ItemKind::GitDiffExpr)
        {
            Arc::make_mut(&mut self.items).pop();
        }

        let (file_query_part, query_line) = if self.active_tab == TabId::Files {
            parse_file_line_query(&self.query)
        } else if self.active_tab == TabId::Search {
            let trimmed = self.query.trim_start();
            if let Some(rest) = trimmed.strip_prefix('%') {
                (rest.trim(), None)
            } else {
                (crate::providers::search::parse_search_query(&self.query).0, None)
            }
        } else {
            (self.query.as_str(), None)
        };
        self.ctx.query_line = query_line;
        let compiled = FuzzyEngine::compile(file_query_part);
        let query_active = compiled.is_some();
        let now = if self.ctx.config.features.mru_ranking {
            MruStore::now_secs()
        } else {
            0
        };
        let mut scored: Vec<(i64, VisibleRow)> = Vec::new();

        for (idx, item) in self.items.iter().enumerate() {
            if !self.scope_filter.matches(item) {
                continue;
            }
            if !query_active
                && self.scope_filter == ScopeFilter::None
                && self.active_tab == TabId::Agents
                && item
                    .parent_keys
                    .iter()
                    .any(|pk| self.collapsed_keys.contains(pk))
            {
                continue;
            }

            if let Some(m) =
                self.fuzzy
                    .score_compiled(compiled.as_ref(), &item.title, &item.search_extra)
            {
                let mru_boost = if self.ctx.config.features.mru_ranking {
                    i64::from(self.mru.boost_at(&item.id, now))
                } else {
                    0
                };
                let rank = if query_active {
                    i64::from(m.score) + i64::from(item.score_boost) + mru_boost
                } else {
                    mru_boost
                };
                scored.push((
                    rank,
                    VisibleRow {
                        item_idx: idx,
                        match_indices: m.indices,
                    },
                ));
            }
        }

        if query_active || self.active_tab != TabId::Agents {
            scored.sort_by_key(|entry| std::cmp::Reverse(entry.0));
        }

        let mut visible: Vec<VisibleRow> = scored.into_iter().map(|(_, r)| r).collect();

        if self.active_tab == TabId::Git && query_active {
            let trimmed = self.query.trim().to_string();
            let root = self
                .ctx
                .git_root
                .clone()
                .unwrap_or_else(|| self.ctx.cwd.clone());
            let expr_item = LauncherItem {
                id: format!("git_diff_expr:{trimmed}"),
                kind: ItemKind::GitDiffExpr,
                title: format!("hunk diff {trimmed}"),
                subtitle: "Compare custom git diff expression in hunk".to_string(),
                meta: "hunk".to_string(),
                shortcut: Some("Enter".to_string()),
                indent: 0,
                tree_key: None,
                parent_keys: Vec::new(),
                has_children: false,
                is_focused: false,
                status_glyph: None,
                status_tone: StatusTone::Accent,
                icon: "±".to_string(),
                icon_color: None,
                search_extra: String::new(),
                score_boost: 0,
                payload: ItemPayload::GitDiffExpr {
                    expr: trimmed.clone(),
                    git_root: root,
                },
            };
            let items_mut = Arc::make_mut(&mut self.items);
            let expr_idx = items_mut.len();
            items_mut.push(expr_item);
            let row = VisibleRow {
                item_idx: expr_idx,
                match_indices: Vec::new(),
            };
            if looks_like_git_diff_expr(&trimmed) {
                visible.insert(0, row);
            } else {
                visible.push(row);
            }
        }

        self.visible = visible;
        if self.selected >= self.visible.len() {
            self.selected = self.visible.len().saturating_sub(1);
        }
        self.scroll_offset = 0;
    }

    fn trigger_preview(&mut self) {
        if !self.show_preview {
            return;
        }
        self.preview_scroll = None;
        let Some(item) = self.selected_item().cloned() else {
            self.preview = PreviewContent::default();
            return;
        };
        let cacheable = !matches!(item.payload, ItemPayload::Pane { .. });
        if cacheable && let Some(cached) = self.preview_cache.get(&item.id) {
            self.preview = cached.clone();
            return;
        }
        self.preview_gen = self.preview_gen.wrapping_add(1);
        let generation = self.preview_gen;
        let cache_key = cacheable.then(|| item.id.clone());
        let ctx = self.ctx.clone();
        let tx = self.preview_tx.clone();
        std::thread::spawn(move || {
            let content = load_preview(&ctx, &item);
            let _ = tx.send(PreviewResult {
                generation,
                cache_key,
                content,
            });
        });
    }

    fn selected_item(&self) -> Option<&LauncherItem> {
        self.visible
            .get(self.selected)
            .and_then(|r| self.items.get(r.item_idx))
    }

    fn handle_key(&mut self, key: KeyEvent) {
        self.status_message = None;

        if self.rename_state.is_some() {
            self.handle_rename_key(key);
            return;
        }
        if self.close_confirm.is_some() {
            self.handle_close_confirm_key(key);
            return;
        }
        if self.input_modal.is_some() {
            self.handle_input_modal_key(key);
            return;
        }

        if self.actions_open {
            self.handle_actions_key(key);
            return;
        }

        // Alt+1..8 jumps to tabs directly; Alt+Up/Down scrolls preview
        if key.modifiers.contains(KeyModifiers::ALT) {
            match key.code {
                KeyCode::Up => return self.scroll_preview(-4),
                KeyCode::Down => return self.scroll_preview(4),
                KeyCode::Char('1') => return self.switch_tab(TabId::All),
                KeyCode::Char('2') => return self.switch_tab(TabId::Commands),
                KeyCode::Char('3') => return self.switch_tab(TabId::Agents),
                KeyCode::Char('4') => return self.switch_tab(TabId::Files),
                KeyCode::Char('5') => return self.switch_tab(TabId::Search),
                KeyCode::Char('6') => return self.switch_tab(TabId::History),
                KeyCode::Char('7') => return self.switch_tab(TabId::Git),
                KeyCode::Char('8') => return self.switch_tab(TabId::Hosts),
                KeyCode::Char('9') => return self.switch_tab(TabId::Processes),
                KeyCode::Enter => return self.open_actions_modal(),
                _ => {}
            }
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char(' ') => {
                    self.toggle_mark_and_advance(1);
                    return;
                }
                KeyCode::Char('c') => {
                    self.should_quit = true;
                    return;
                }
                KeyCode::Char('k') => {
                    self.open_actions_modal();
                    return;
                }
                KeyCode::Char('p') => {
                    self.show_preview = !self.show_preview;
                    if self.show_preview {
                        self.trigger_preview();
                    }
                    return;
                }
                KeyCode::Char('u') => {
                    self.query.clear();
                    if self.active_tab == TabId::Search {
                        self.pending_search_at = None;
                        self.spawn_search_load();
                    } else {
                        self.refilter();
                        self.trigger_preview();
                    }
                    return;
                }
                KeyCode::Char('j' | 'n') => {
                    self.move_selection(1);
                    return;
                }
                // Sub-bar shortcuts on Files tab (matching C-b C-p + Home)
                KeyCode::Char('f') if self.active_tab == TabId::Files => {
                    return self.switch_file_mode(FileSubMode::Files);
                }
                KeyCode::Char('d') if self.active_tab == TabId::Files => {
                    return self.switch_file_mode(FileSubMode::Dirs);
                }
                KeyCode::Char('g') if self.active_tab == TabId::Files => {
                    return self.switch_file_mode(FileSubMode::GitRoot);
                }
                KeyCode::Char('x') if self.active_tab == TabId::Files => {
                    return self.switch_file_mode(FileSubMode::Zoxide);
                }
                KeyCode::Char('o') if self.active_tab == TabId::Files => {
                    return self.switch_file_mode(FileSubMode::Home);
                }
                KeyCode::Char('a') if self.active_tab == TabId::Files => {
                    return self.switch_file_mode(FileSubMode::All);
                }
                // Quick action shortcuts
                KeyCode::Char('e') => {
                    self.run_quick_action(ActionKind::OpenEditorIn(
                        self.ctx.config.launch.editor_target,
                    ));
                    return;
                }
                KeyCode::Char('t') => {
                    self.run_quick_action(ActionKind::CreateTabInDir);
                    return;
                }
                KeyCode::Char('w') => {
                    self.run_quick_action(ActionKind::CreateWorkspaceInDir);
                    return;
                }
                KeyCode::Char('y') => {
                    self.run_quick_action(ActionKind::CopyPath);
                    return;
                }
                KeyCode::Char('r') => {
                    self.start_inline_rename();
                    return;
                }
                KeyCode::Char('m') => {
                    self.open_prompt_modal();
                    return;
                }
                KeyCode::Char('x') if matches!(self.active_tab, TabId::Agents | TabId::All) => {
                    self.run_quick_action(ActionKind::CloseTarget);
                    return;
                }
                KeyCode::Char('x') if self.active_tab == TabId::Processes => {
                    if let Some(item) = self.selected_item().cloned() {
                        match item.payload {
                            ItemPayload::Port { .. } => {
                                self.run_specific_action(ActionKind::KillPortProcess {
                                    force: false,
                                });
                            }
                            ItemPayload::Process { .. } => {
                                self.run_specific_action(ActionKind::KillProcess { force: false });
                            }
                            _ => {}
                        }
                    }
                    return;
                }
                _ => {}
            }
        }

        match key.code {
            KeyCode::Esc => {
                if self.marked_ids.is_empty() {
                    self.should_quit = true;
                } else {
                    self.marked_ids.clear();
                }
            }
            KeyCode::Tab => self.switch_tab(self.active_tab.next_enabled(&self.ctx.config)),
            KeyCode::BackTab => self.switch_tab(self.active_tab.prev_enabled(&self.ctx.config)),
            KeyCode::Up if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.toggle_mark_and_advance(-1);
            }
            KeyCode::Down if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.toggle_mark_and_advance(1);
            }
            KeyCode::Up => self.move_selection(-1),
            KeyCode::Down => self.move_selection(1),
            KeyCode::PageUp => self.move_selection(-10),
            KeyCode::PageDown => self.move_selection(10),
            KeyCode::Left if self.query.is_empty() => self.handle_left_empty(),
            KeyCode::Right if self.query.is_empty() => self.handle_right_empty(),
            KeyCode::Enter => self.run_default_action(),
            KeyCode::Backspace if self.query.pop().is_some() => {
                if self.active_tab == TabId::Search {
                    self.pending_search_at = Some(Instant::now());
                } else {
                    self.refilter();
                    self.trigger_preview();
                }
            }
            KeyCode::Backspace if self.query.is_empty() && self.scope_filter != ScopeFilter::None => {
                self.scope_filter = ScopeFilter::None;
                self.refilter();
                self.trigger_preview();
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                if self.query.is_empty()
                    && self.scope_filter == ScopeFilter::None
                    && let Some(scope) = ScopeFilter::from_sigil(self.active_tab, c)
                {
                    self.scope_filter = scope;
                    self.refilter();
                    self.trigger_preview();
                    return;
                }
                self.query.push(c);
                if self.active_tab == TabId::Search {
                    self.pending_search_at = Some(Instant::now());
                } else {
                    self.refilter();
                    self.trigger_preview();
                }
            }
            _ => {}
        }
    }

    fn handle_actions_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('k') => {
                    self.actions_open = false;
                    return;
                }
                KeyCode::Char('c') => {
                    self.actions_open = false;
                    self.should_quit = true;
                    return;
                }
                _ => return,
            }
        }
        match key.code {
            KeyCode::Esc => self.actions_open = false,
            KeyCode::Up => {
                self.action_selected = self.action_selected.saturating_sub(1);
            }
            KeyCode::Down if self.action_selected + 1 < self.filtered_actions.len() => {
                self.action_selected += 1;
            }
            KeyCode::Enter => {
                if let Some(act) = self.filtered_actions.get(self.action_selected).cloned() {
                    self.actions_open = false;
                    self.run_specific_action(act.kind);
                }
            }
            KeyCode::Backspace if self.action_query.pop().is_some() => {
                self.filter_actions();
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.action_query.push(c);
                self.filter_actions();
            }
            _ => {}
        }
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.input_modal.is_some()
            || self.rename_state.is_some()
            || self.close_confirm.is_some()
        {
            return;
        }
        let col = mouse.column;
        let row = mouse.row;

        match mouse.kind {
            MouseEventKind::ScrollUp => {
                if self.actions_open {
                    self.action_selected = self.action_selected.saturating_sub(1);
                } else if rect_contains(self.regions.preview_area, col, row) {
                    self.scroll_preview(-3);
                } else {
                    self.move_selection(-3);
                }
            }
            MouseEventKind::ScrollDown => {
                if self.actions_open {
                    if self.action_selected + 1 < self.filtered_actions.len() {
                        self.action_selected += 1;
                    }
                } else if rect_contains(self.regions.preview_area, col, row) {
                    self.scroll_preview(3);
                } else {
                    self.move_selection(3);
                }
            }
            MouseEventKind::Down(MouseButton::Right)
                if !self.actions_open && rect_contains(self.regions.list_area, col, row) =>
            {
                let idx =
                    self.regions.list_scroll_offset + (row - self.regions.list_area.y) as usize;
                if idx < self.visible.len() {
                    self.selected = idx;
                    self.trigger_preview();
                    self.open_actions_modal();
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if self.actions_open {
                    if rect_contains(self.regions.action_list_area, col, row) {
                        let idx = self.regions.action_scroll_offset
                            + (row - self.regions.action_list_area.y) as usize;
                        if let Some(act) = self.filtered_actions.get(idx).cloned() {
                            self.actions_open = false;
                            self.run_specific_action(act.kind);
                        }
                    } else if !rect_contains(self.regions.action_modal_area, col, row) {
                        self.actions_open = false;
                    }
                    return;
                }

                for &(rect, tab) in &self.regions.tabs.clone() {
                    if rect_contains(rect, col, row) {
                        self.switch_tab(tab);
                        return;
                    }
                }
                for &(rect, mode) in &self.regions.file_sub_tabs.clone() {
                    if rect_contains(rect, col, row) {
                        self.switch_file_mode(mode);
                        return;
                    }
                }
                for &(rect, mode) in &self.regions.git_sub_tabs.clone() {
                    if rect_contains(rect, col, row) {
                        self.switch_git_mode(mode);
                        return;
                    }
                }
                for &(rect, mode) in &self.regions.process_sub_tabs.clone() {
                    if rect_contains(rect, col, row) {
                        self.switch_process_mode(mode);
                        return;
                    }
                }
                if rect_contains(self.regions.preview_toggle, col, row) {
                    self.show_preview = !self.show_preview;
                    if self.show_preview {
                        self.trigger_preview();
                    }
                    return;
                }
                if rect_contains(self.regions.actions_button, col, row) {
                    self.open_actions_modal();
                    return;
                }
                if rect_contains(self.regions.list_area, col, row) {
                    let idx = self.regions.list_scroll_offset + (row - self.regions.list_area.y) as usize;
                    if idx < self.visible.len() {
                        if self.selected == idx {
                            self.run_default_action();
                        } else {
                            self.selected = idx;
                            self.trigger_preview();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn switch_tab(&mut self, tab: TabId) {
        if self.active_tab == tab || !tab.is_enabled(&self.ctx.config) {
            return;
        }
        self.pending_search_at = None;
        self.active_tab = tab;
        self.actions_open = false;
        self.scope_filter = ScopeFilter::None;
        self.marked_ids.clear();
        self.activate_current_tab();
    }

    fn toggle_mark_and_advance(&mut self, delta: isize) {
        let Some(id) = self.selected_item().map(|i| i.id.clone()) else {
            return;
        };
        if !self.marked_ids.remove(&id) {
            self.marked_ids.insert(id);
        }
        self.move_selection(delta);
    }

    fn switch_file_mode(&mut self, mode: FileSubMode) {
        if self.file_mode == mode || !mode.is_enabled(&self.ctx.config) {
            return;
        }
        self.file_mode = mode;
        self.activate_current_tab();
    }

    fn switch_git_mode(&mut self, mode: GitSubMode) {
        if self.git_mode == mode {
            return;
        }
        self.git_mode = mode;
        self.activate_current_tab();
    }

    fn switch_process_mode(&mut self, mode: ProcessSubMode) {
        if self.process_mode == mode {
            return;
        }
        self.process_mode = mode;
        self.activate_current_tab();
    }

    fn handle_left_empty(&mut self) {
        match self.active_tab {
            TabId::Agents => {
                if let Some(item) = self.selected_item().cloned()
                    && let Some(key) = item.tree_key
                    && item.has_children
                {
                    self.collapsed_keys.insert(key);
                    self.refilter();
                }
            }
            TabId::Files => self.switch_file_mode(self.file_mode.prev_enabled(&self.ctx.config)),
            TabId::Git => self.switch_git_mode(self.git_mode.prev()),
            TabId::Processes => self.switch_process_mode(self.process_mode.prev()),
            _ => {}
        }
    }

    fn handle_right_empty(&mut self) {
        match self.active_tab {
            TabId::Agents => {
                if let Some(item) = self.selected_item().cloned()
                    && let Some(key) = item.tree_key
                    && item.has_children
                {
                    self.collapsed_keys.remove(&key);
                    self.refilter();
                }
            }
            TabId::Files => self.switch_file_mode(self.file_mode.next_enabled(&self.ctx.config)),
            TabId::Git => self.switch_git_mode(self.git_mode.next()),
            TabId::Processes => self.switch_process_mode(self.process_mode.next()),
            _ => {}
        }
    }

    fn move_selection(&mut self, delta: isize) {
        if self.visible.is_empty() {
            return;
        }
        let max_idx = self.visible.len().saturating_sub(1) as isize;
        let next = (self.selected as isize + delta).clamp(0, max_idx) as usize;
        if next != self.selected {
            self.selected = next;
            let height = self.regions.list_area.height as usize;
            self.scroll_offset = compute_scroll_offset(
                self.selected,
                self.scroll_offset,
                height,
                self.visible.len(),
            );
            self.trigger_preview();
        }
    }

    fn scroll_preview(&mut self, delta: isize) {
        let base = self.preview_scroll.unwrap_or(self.regions.preview_scroll);
        let max_scroll = self.regions.preview_max_scroll;
        let next = (base as isize + delta).clamp(0, max_scroll as isize) as u16;
        self.preview_scroll = Some(next);
    }

    fn open_actions_modal(&mut self) {
        let Some(item) = self.selected_item() else {
            return;
        };
        self.all_actions = actions_for_item(item, &self.ctx.config);
        self.action_query.clear();
        self.filtered_actions = self.all_actions.clone();
        self.action_selected = 0;
        self.actions_open = true;
    }

    fn filter_actions(&mut self) {
        let q = self.action_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            self.filtered_actions = self.all_actions.clone();
        } else {
            self.filtered_actions = self
                .all_actions
                .iter()
                .filter(|a| a.label.to_ascii_lowercase().contains(&q))
                .cloned()
                .collect();
        }
        self.action_selected = 0;
    }

    fn run_default_action(&mut self) {
        if !self.marked_ids.is_empty() {
            let marked: Vec<&LauncherItem> = self
                .items
                .iter()
                .filter(|i| self.marked_ids.contains(&i.id))
                .collect();
            if !marked.is_empty() {
                if self.active_tab == TabId::Git
                    && let Some(cmd) = batch_hunk_diff_command(&self.ctx, &marked)
                {
                    self.pending_terminal_cmd = Some(cmd);
                    self.should_quit = true;
                    return;
                }
                match execute_batch_default(&self.ctx, &marked) {
                    Ok(ExecOutcome::CloseLauncher) => self.should_quit = true,
                    Ok(ExecOutcome::RunInCurrentTerminal(cmd)) => {
                        self.pending_terminal_cmd = Some(cmd);
                        self.should_quit = true;
                    }
                    Ok(ExecOutcome::StayOpen) => {
                        self.marked_ids.clear();
                        self.cache.remove(&self.current_cache_key());
                        self.activate_current_tab();
                    }
                    Err(err) => {
                        self.status_message = Some(format!("Error: {err}"));
                    }
                }
                return;
            }
        }

        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        let default_kind = actions_for_item(&item, &self.ctx.config)
            .into_iter()
            .find(|a| a.is_default)
            .map(|a| a.kind);
        if let Some(kind) = default_kind {
            self.run_specific_action(kind);
        }
    }

    fn open_prompt_modal(&mut self) {
        let mut pane_ids: Vec<String> = if self.marked_ids.is_empty() {
            Vec::new()
        } else {
            self.items
                .iter()
                .filter(|it| self.marked_ids.contains(&it.id))
                .filter_map(|it| match &it.payload {
                    ItemPayload::Pane { pane_id, .. } => Some(pane_id.clone()),
                    _ => None,
                })
                .collect()
        };
        if pane_ids.is_empty()
            && let Some(item) = self.selected_item()
            && let ItemPayload::Pane { pane_id, .. } = &item.payload
        {
            pane_ids.push(pane_id.clone());
        }
        if pane_ids.is_empty() {
            self.status_message = Some("Select or mark pane(s) to send a prompt".to_string());
            return;
        }
        let title = if pane_ids.len() == 1 {
            format!("Prompt pane {}", pane_ids[0])
        } else {
            format!("Broadcast prompt to {} panes", pane_ids.len())
        };
        self.input_modal = Some(InputModal::AgentPrompt {
            title,
            hint: "Type prompt and press Enter to send (Esc to cancel)".to_string(),
            pane_ids,
            input: String::new(),
        });
    }

    fn open_spawn_agent_modal(&mut self, item: &LauncherItem, target: LaunchTarget) {
        let (cwd, workspace_id) = match &item.payload {
            ItemPayload::Dir { path, .. } | ItemPayload::GitWorktree { path, .. } => {
                (path.clone(), None)
            }
            ItemPayload::Workspace { workspace_id, cwd } => {
                (cwd.clone(), Some(workspace_id.clone()))
            }
            ItemPayload::Tab {
                workspace_id, cwd, ..
            } => (
                cwd.clone().unwrap_or_else(|| self.ctx.cwd.clone()),
                Some(workspace_id.clone()),
            ),
            _ => (self.ctx.cwd.clone(), None),
        };
        let where_label = match target {
            LaunchTarget::Tab => "new tab",
            LaunchTarget::Pane | LaunchTarget::Popup => "new pane",
        };
        self.input_modal = Some(InputModal::SpawnAgent {
            title: format!("Spawn AI Agent ({where_label})"),
            hint: "Enter <kind> [name] (e.g. claude, codex, gemini, agy, opencode)".to_string(),
            cwd,
            target,
            workspace_id,
            input: "claude".to_string(),
        });
    }

    fn handle_input_modal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.input_modal = None;
            }
            KeyCode::Backspace => {
                if let Some(
                    InputModal::AgentPrompt { input, .. } | InputModal::SpawnAgent { input, .. },
                ) = &mut self.input_modal
                {
                    input.pop();
                }
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input_modal = None;
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                if let Some(
                    InputModal::AgentPrompt { input, .. } | InputModal::SpawnAgent { input, .. },
                ) = &mut self.input_modal
                {
                    input.push(c);
                }
            }
            KeyCode::Enter => {
                let Some(modal) = self.input_modal.take() else {
                    return;
                };
                match modal {
                    InputModal::AgentPrompt {
                        pane_ids, input, ..
                    } => {
                        let trimmed = input.trim();
                        if trimmed.is_empty() {
                            return;
                        }
                        let mut sent = 0usize;
                        for pid in &pane_ids {
                            if self.ctx.client.send_prompt_to_pane(pid, trimmed).is_ok() {
                                sent += 1;
                            }
                        }
                        self.marked_ids.clear();
                        self.status_message = Some(format!("Sent prompt to {sent} pane(s)"));
                    }
                    InputModal::SpawnAgent {
                        cwd,
                        target,
                        workspace_id,
                        input,
                        ..
                    } => {
                        match crate::actions::spawn_agent_at(
                            &self.ctx,
                            target,
                            &cwd,
                            workspace_id.as_deref(),
                            &input,
                        ) {
                            Ok(()) => {
                                self.should_quit = true;
                            }
                            Err(e) => {
                                self.status_message = Some(format!("Spawn failed: {e}"));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn run_quick_action(&mut self, kind: ActionKind) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        let resolved = match (kind, &item.payload) {
            (
                ActionKind::CreateTabInDir,
                ItemPayload::File { .. } | ItemPayload::SearchMatch { .. },
            ) => ActionKind::OpenEditorIn(LaunchTarget::Tab),
            (ActionKind::CreateTabInDir, ItemPayload::GitFile { .. }) => {
                ActionKind::OpenHunkFileDiffIn(LaunchTarget::Tab)
            }
            (ActionKind::CreateTabInDir, ItemPayload::GitBranch { .. }) => {
                ActionKind::CompareWithHunkIn(LaunchTarget::Tab)
            }
            (ActionKind::CreateTabInDir, ItemPayload::GitCommit { .. }) => {
                ActionKind::OpenHunkCommitShowIn(LaunchTarget::Tab)
            }
            (ActionKind::OpenEditorIn(_), ItemPayload::Dir { .. }) => {
                ActionKind::OpenBrowserIn(self.ctx.config.launch.browser_target)
            }
            (ActionKind::OpenEditorIn(_), ItemPayload::Command { .. }) => {
                ActionKind::RunCommandInNewPane
            }
            _ => kind,
        };
        self.run_specific_action(resolved);
    }

    fn run_specific_action(&mut self, kind: ActionKind) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        if kind == ActionKind::ToggleCollapse {
            if let Some(key) = item.tree_key {
                if !self.collapsed_keys.remove(&key) {
                    self.collapsed_keys.insert(key);
                }
                self.refilter();
            }
            return;
        }
        if kind == ActionKind::PromptAgent {
            self.open_prompt_modal();
            return;
        }
        if let ActionKind::SpawnAgent(target) = kind {
            self.open_spawn_agent_modal(&item, target);
            return;
        }
        if kind == ActionKind::CloseTarget {
            match &item.payload {
                ItemPayload::Tab { tab_id, .. } => {
                    self.close_confirm = Some(CloseConfirm {
                        target_id: tab_id.clone(),
                        is_tab: true,
                        label: item.title.clone(),
                    });
                    return;
                }
                ItemPayload::Pane { pane_id, .. } => {
                    self.close_confirm = Some(CloseConfirm {
                        target_id: pane_id.clone(),
                        is_tab: false,
                        label: item.title.clone(),
                    });
                    return;
                }
                _ => {}
            }
        }
        if self.ctx.config.features.mru_ranking {
            self.mru.record(&item.id);
        }
        match execute_action(&self.ctx, &item, kind) {
            Ok(ExecOutcome::CloseLauncher) => self.should_quit = true,
            Ok(ExecOutcome::RunInCurrentTerminal(cmd)) => {
                self.pending_terminal_cmd = Some(cmd);
                self.should_quit = true;
            }
            Ok(ExecOutcome::StayOpen) => {
                self.cache.remove(&self.current_cache_key());
                self.activate_current_tab();
            }
            Err(err) => {
                self.status_message = Some(format!("Error: {err}"));
            }
        }
    }
}

fn rect_contains(r: ratatui::layout::Rect, col: u16, row: u16) -> bool {
    col >= r.x && col < r.right() && row >= r.y && row < r.bottom()
}

impl App {
    fn start_inline_rename(&mut self) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        match &item.payload {
            ItemPayload::Tab { tab_id, .. } => {
                self.rename_state = Some(RenameState {
                    target_id: tab_id.clone(),
                    is_tab: true,
                    input: item.title,
                });
            }
            ItemPayload::Pane { pane_id, .. } => {
                self.rename_state = Some(RenameState {
                    target_id: pane_id.clone(),
                    is_tab: false,
                    input: item.title,
                });
            }
            _ => {}
        }
    }

    fn handle_rename_key(&mut self, key: KeyEvent) {
        let Some(mut ren) = self.rename_state.take() else {
            return;
        };
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Enter => {
                let name = ren.input.trim();
                if !name.is_empty() {
                    let res = if ren.is_tab {
                        self.ctx.client.tab_rename(&ren.target_id, name)
                    } else {
                        self.ctx.client.pane_rename(&ren.target_id, name)
                    };
                    if let Err(err) = res {
                        self.status_message = Some(format!("Rename error: {err}"));
                    } else {
                        self.cache.remove(&self.current_cache_key());
                        self.activate_current_tab();
                    }
                }
            }
            KeyCode::Backspace => {
                ren.input.pop();
                self.rename_state = Some(ren);
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {}
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                ren.input.push(c);
                self.rename_state = Some(ren);
            }
            _ => {
                self.rename_state = Some(ren);
            }
        }
    }

    fn handle_close_confirm_key(&mut self, key: KeyEvent) {
        let Some(cc) = self.close_confirm.take() else {
            return;
        };
        match key.code {
            KeyCode::Enter | KeyCode::Char('y' | 'Y') => {
                let res = if cc.is_tab {
                    self.ctx.client.tab_close(&cc.target_id)
                } else {
                    self.ctx.client.pane_close(&cc.target_id)
                };
                if let Err(err) = res {
                    self.status_message = Some(format!("Close error: {err}"));
                } else {
                    self.cache.remove(&self.current_cache_key());
                    self.activate_current_tab();
                }
            }
            KeyCode::Esc | KeyCode::Char('n' | 'N') => {}
            _ => {
                self.close_confirm = Some(cc);
            }
        }
    }
}

/// Parse an optional `:line` suffix from a Files query (`src/main.rs:42` -> `("src/main.rs", Some(42))`).
#[must_use]
pub fn parse_file_line_query(query: &str) -> (&str, Option<usize>) {
    if let Some((head, tail)) = query.trim().rsplit_once(':')
        && !head.is_empty()
        && !tail.is_empty()
        && let Ok(ln) = tail.parse::<usize>()
    {
        return (head, Some(ln));
    }
    (query, None)
}

/// Detect whether a Git tab query looks like a git diff expression (`HEAD..main`, `HEAD~3`, etc.).
#[must_use]
pub fn looks_like_git_diff_expr(query: &str) -> bool {
    let q = query.trim();
    q.contains("..")
        || q.contains('~')
        || q.contains('^')
        || q.contains(" --")
        || q.starts_with('-')
        || q.starts_with("HEAD")
        || q.split_whitespace().count() >= 2
}

/// Pick the first non-focused `Blocked`/`Done` agent, or first non-focused `Agent`/`Pane`.
#[must_use]
pub fn pick_smart_default_index(items: &[LauncherItem], visible: &[VisibleRow]) -> usize {
    if let Some(pos) = visible.iter().position(|r| {
        let it = &items[r.item_idx];
        !it.is_focused
            && matches!(it.kind, ItemKind::Agent)
            && matches!(it.status_tone, StatusTone::Blocked | StatusTone::Done)
    }) {
        return pos;
    }
    if let Some(pos) = visible.iter().position(|r| {
        let it = &items[r.item_idx];
        !it.is_focused && matches!(it.kind, ItemKind::Agent | ItemKind::Pane)
    }) {
        return pos;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn smart_default_prefers_unfocused_blocked_or_done_agent() {
        let items = vec![
            dummy_agent("p1", true, StatusTone::Working),
            dummy_agent("p2", false, StatusTone::Idle),
            dummy_agent("p3", false, StatusTone::Blocked),
        ];
        let visible: Vec<VisibleRow> = (0..3)
            .map(|i| VisibleRow {
                item_idx: i,
                match_indices: Vec::new(),
            })
            .collect();
        assert_eq!(pick_smart_default_index(&items, &visible), 2);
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
                query_line: None,
            },
            theme: Theme::from_name("herdr-dark"),
            fuzzy: FuzzyEngine::new(),
            mru: MruStore::default(),
            active_tab: initial_tab,
            file_mode: FileSubMode::Files,
            git_mode: GitSubMode::All,
            process_mode: ProcessSubMode::All,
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
            pending_search_at: None,
            search_gen: 0,
            load_tx,
            load_rx,
            show_preview: false,
            preview: PreviewContent::default(),
            preview_scroll: None,
            preview_gen: 0,
            preview_cache: HashMap::new(),
            preview_tx,
            preview_rx,
            actions_open: false,
            action_query: String::new(),
            all_actions: Vec::new(),
            filtered_actions: Vec::new(),
            action_selected: 0,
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
            key: CacheKey::Search,
            items: Arc::new(vec![dummy_agent("stale", false, StatusTone::Idle)]),
            is_live_refresh: false,
            search_gen: Some(4),
        };
        app.load_tx.send(stale).unwrap();
        app.drain_background();
        assert!(app.items.is_empty());

        let fresh = LoadResult {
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
        assert!(app.query.is_empty());
        assert!(app.items.is_empty());
        assert!(app.visible.is_empty());

        // Pending search debounce is cleared on tab switch.
        app.pending_search_at = Instant::now().checked_sub(Duration::from_secs(1));
        app.cache.insert(CacheKey::Git(GitSubMode::All), Arc::new(vec![dummy_agent("g1", false, StatusTone::Idle)]));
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
        assert!(app.query.is_empty());

        // Mouse clicks while input_modal is open do nothing.
        app.input_modal = Some(InputModal::AgentPrompt {
            title: "Prompt".into(),
            hint: "Hint".into(),
            pane_ids: vec!["p1".into()],
            input: String::new(),
        });
        app.regions.tabs.push((ratatui::layout::Rect::new(0, 0, 10, 1), TabId::All));
        app.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 2,
            row: 0,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.active_tab, TabId::Git);
    }
}

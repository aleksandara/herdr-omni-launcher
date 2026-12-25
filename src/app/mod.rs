//! Application state, background worker orchestration, and event loop.

mod input;
mod modals;
#[cfg(test)]
mod tests;

use self::modals::{CloseConfirm, InputModal, RenameState};
use crate::fuzzy::FuzzyEngine;
use crate::model::{
    ActionEntry, AppContext, FileSubMode, GitSubMode, ItemKind, ItemPayload, LauncherItem,
    ProcessSubMode, ScopeFilter, StatusTone, TabId,
};
use crate::mru::MruStore;
use crate::preview::{PreviewContent, load_preview};
use crate::providers;
use crate::theme::Theme;
use crate::ui::{self, PreviewSelection, UiRegions, UiState, VisibleRow};
use anyhow::Result;
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::collections::{HashMap, HashSet};
use std::io;
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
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
    Sources(usize),
}

struct LoadResult {
    epoch: u64,
    key: CacheKey,
    items: Arc<Vec<LauncherItem>>,
    is_live_refresh: bool,
    search_gen: Option<u64>,
}

struct LiveRefreshGuard(Arc<AtomicBool>);

impl Drop for LiveRefreshGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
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
    source_idx: usize,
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
    load_epoch: u64,
    live_refresh_in_flight: Arc<AtomicBool>,
    pending_search_at: Option<Instant>,
    search_gen: u64,
    home_search_gen: Arc<AtomicU64>,
    active_home_child: Arc<Mutex<Option<(u64, Child)>>>,
    load_tx: Sender<LoadResult>,
    load_rx: Receiver<LoadResult>,

    show_preview: bool,
    preview: PreviewContent,
    preview_scroll: Option<u16>,
    preview_selection: Option<PreviewSelection>,
    preview_gen: u64,
    preview_cache: HashMap<String, PreviewContent>,
    preview_tx: Sender<PreviewResult>,
    preview_rx: Receiver<PreviewResult>,

    actions_open: bool,
    action_query: String,
    all_actions: Vec<ActionEntry>,
    filtered_actions: Vec<ActionEntry>,
    action_selected: usize,
    action_submenu: Option<(String, Vec<ActionEntry>, usize)>,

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

impl App {
    #[must_use]
    pub fn new(
        initial_tab: Option<TabId>,
        initial_file_mode: FileSubMode,
        show_preview: bool,
    ) -> Self {
        let ctx = AppContext::discover();
        let theme = Theme::load();
        let (load_tx, load_rx) = mpsc::channel();
        let (preview_tx, preview_rx) = mpsc::channel();

        let requested_tab = initial_tab.unwrap_or_else(|| TabId::default_tab(&ctx.config));
        let active_tab = if requested_tab.is_enabled(&ctx.config) {
            requested_tab
        } else {
            TabId::default_tab(&ctx.config)
        };
        let file_mode = if initial_file_mode.is_enabled(&ctx.config, &ctx.tools) {
            initial_file_mode
        } else {
            FileSubMode::Files
        };
        let initial_warning = ctx.config.load_warning.clone();

        let mut app = Self {
            ctx,
            theme,
            fuzzy: FuzzyEngine::new(),
            mru: MruStore::load_default(),
            active_tab,
            file_mode,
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
            home_search_gen: Arc::new(AtomicU64::new(0)),
            active_home_child: Arc::new(Mutex::new(None)),
            load_tx,
            load_rx,
            show_preview,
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
            status_message: initial_warning,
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
                let _ = execute!(
                    out,
                    LeaveAlternateScreen,
                    DisableMouseCapture,
                    crossterm::cursor::Show
                );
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

    fn event_loop(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        while !self.should_quit {
            self.drain_background();
            self.maybe_live_refresh();
            self.maybe_fire_debounced_search();

            if self.needs_redraw {
                let dynamic_status = self.active_footer_prompt();
                let status_ref = dynamic_status.as_deref().or(self.status_message.as_deref());
                let enabled_tabs = TabId::enabled_tabs(&self.ctx.config);
                let enabled_file_modes =
                    FileSubMode::enabled_modes(&self.ctx.config, &self.ctx.tools);
                let enabled_git_modes = GitSubMode::enabled_modes(&self.ctx.tools);
                let enabled_process_modes = ProcessSubMode::enabled_modes(&self.ctx.tools);
                let custom_source_names: Vec<String> = self
                    .ctx
                    .config
                    .custom_sources
                    .iter()
                    .map(|s| s.name.clone())
                    .collect();
                let state = UiState {
                    theme: &self.theme,
                    active_tab: self.active_tab,
                    enabled_tabs: &enabled_tabs,
                    file_mode: self.file_mode,
                    enabled_file_modes: &enabled_file_modes,
                    git_mode: self.git_mode,
                    enabled_git_modes: &enabled_git_modes,
                    process_mode: self.process_mode,
                    enabled_process_modes: &enabled_process_modes,
                    source_idx: self.source_idx,
                    custom_source_names: &custom_source_names,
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
                    preview_selection: self.preview_selection,
                    actions_open: self.actions_open,
                    action_query: &self.action_query,
                    actions: &self.filtered_actions,
                    action_selected: self.action_selected,
                    action_submenu_title: self.action_submenu.as_ref().map(|(t, _, _)| t.as_str()),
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
            if res.epoch != self.load_epoch {
                continue;
            }
            if let Some(search_gen) = res.search_gen
                && search_gen != self.search_gen
            {
                continue;
            }
            let is_current = res.key == self.current_cache_key();
            if self.loading_key == Some(res.key) {
                self.loading_key = None;
            }
            if res.search_gen.is_none() {
                self.cache.insert(res.key, Arc::clone(&res.items));
            }
            if is_current {
                let prev_id = res
                    .is_live_refresh
                    .then(|| self.selected_item().map(|i| i.id.clone()))
                    .flatten();
                self.items = res.items;
                self.refilter();
                if let Some(pid) = prev_id
                    && let Some(pos) = self
                        .visible
                        .iter()
                        .position(|r| self.items[r.item_idx].id == pid)
                {
                    self.selected = pos;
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
            TabId::Sources => CacheKey::Sources(self.source_idx),
        }
    }

    fn is_live_home_search(&self) -> bool {
        self.active_tab == TabId::Files && self.file_mode == FileSubMode::Home
    }

    pub(super) fn cancel_home_search(&mut self) {
        self.home_search_gen.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut guard) = self.active_home_child.lock()
            && let Some((_, mut child)) = guard.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn activate_current_tab(&mut self) {
        if self.active_tab == TabId::Search {
            self.spawn_search_load();
            return;
        }
        if self.is_live_home_search() && self.query.trim().len() >= 2 {
            self.spawn_home_search_load();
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
        let source_idx = self.source_idx;
        let query = self.query.clone();
        let epoch = self.load_epoch;
        let tx = self.load_tx.clone();

        std::thread::spawn(move || {
            if tab == TabId::All {
                let ports_handle = ctx.config.features.processes.then(|| {
                    let ctx_ports = ctx.clone();
                    std::thread::spawn(move || {
                        providers::processes::load_processes(&ctx_ports, ProcessSubMode::Ports)
                    })
                });
                let mut fast_items = providers::load_all_fast(&ctx);
                let _ = tx.send(LoadResult {
                    epoch,
                    key,
                    items: Arc::new(fast_items.clone()),
                    is_live_refresh: false,
                    search_gen: None,
                });
                if let Some(handle) = ports_handle
                    && let Ok(ports) = handle.join()
                    && !ports.is_empty()
                {
                    fast_items.extend(ports);
                    let _ = tx.send(LoadResult {
                        epoch,
                        key,
                        items: Arc::new(fast_items),
                        is_live_refresh: true,
                        search_gen: None,
                    });
                }
                return;
            }
            let items = Arc::new(providers::load_tab(
                &ctx,
                tab,
                file_mode,
                git_mode,
                process_mode,
                source_idx,
                &query,
            ));
            let _ = tx.send(LoadResult {
                epoch,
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
            || self.live_refresh_in_flight.load(Ordering::Acquire)
            || self.actions_open
            || self.rename_state.is_some()
            || self.close_confirm.is_some()
            || self.input_modal.is_some()
            || self.last_refresh.elapsed() < Duration::from_millis(1500)
        {
            return;
        }
        self.live_refresh_in_flight.store(true, Ordering::Release);
        self.last_refresh = Instant::now();
        let epoch = self.load_epoch;
        let in_flight = Arc::clone(&self.live_refresh_in_flight);
        let key = self.current_cache_key();
        let ctx = self.ctx.clone();
        let tab = self.active_tab;
        let file_mode = self.file_mode;
        let git_mode = self.git_mode;
        let process_mode = self.process_mode;
        let source_idx = self.source_idx;
        let query = self.query.clone();
        let tx = self.load_tx.clone();
        std::thread::spawn(move || {
            let _guard = LiveRefreshGuard(in_flight);
            let items = Arc::new(providers::load_tab(
                &ctx,
                tab,
                file_mode,
                git_mode,
                process_mode,
                source_idx,
                &query,
            ));
            let _ = tx.send(LoadResult {
                epoch,
                key,
                items,
                is_live_refresh: true,
                search_gen: None,
            });
        });
    }

    fn maybe_fire_debounced_search(&mut self) {
        let is_search = self.active_tab == TabId::Search;
        let is_home = self.is_live_home_search();
        if !is_search && !is_home {
            self.pending_search_at = None;
            return;
        }
        if let Some(at) = self.pending_search_at
            && at.elapsed() >= Duration::from_millis(80)
        {
            self.pending_search_at = None;
            if is_search {
                self.spawn_search_load();
            } else {
                self.spawn_home_search_load();
            }
        }
    }

    fn spawn_home_search_load(&mut self) {
        self.cancel_home_search();
        self.search_gen = self.search_gen.wrapping_add(1);
        let generation = self.search_gen;
        let home_gen = self.home_search_gen.load(Ordering::Relaxed);
        let trimmed = self.query.trim();
        if trimmed.len() < 2 {
            let key = CacheKey::Files(FileSubMode::Home);
            if let Some(cached) = self.cache.get(&key) {
                self.items = Arc::clone(cached);
                self.loading_key = None;
                self.refilter();
                self.trigger_preview();
            } else {
                self.activate_current_tab();
            }
            return;
        }
        let key = CacheKey::Files(FileSubMode::Home);
        self.loading_key = Some(key);
        let epoch = self.load_epoch;
        let ctx = self.ctx.clone();
        let query = self.query.clone();
        let tx = self.load_tx.clone();
        let cancel_atom = Arc::clone(&self.home_search_gen);
        let active_child = Arc::clone(&self.active_home_child);
        std::thread::spawn(move || {
            let items = Arc::new(providers::files::load_home_query(
                &ctx,
                &query,
                &cancel_atom,
                home_gen,
                &active_child,
            ));
            let _ = tx.send(LoadResult {
                epoch,
                key,
                items,
                is_live_refresh: false,
                search_gen: Some(generation),
            });
        });
    }

    fn spawn_search_load(&mut self) {
        self.search_gen = self.search_gen.wrapping_add(1);
        let generation = self.search_gen;
        let trimmed = self.query.trim();
        if !trimmed.starts_with('%') && trimmed.len() < 2 {
            self.items = Arc::new(Vec::new());
            self.visible.clear();
            self.selected = 0;
            self.preview = PreviewContent::default();
            self.loading_key = None;
            return;
        }
        self.loading_key = Some(CacheKey::Search);
        let epoch = self.load_epoch;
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
                0,
                &query,
            ));
            let _ = tx.send(LoadResult {
                epoch,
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
                (
                    crate::providers::search::parse_search_query(&self.query).0,
                    None,
                )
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
            let diff_label = self.ctx.tools.diff_label();
            let expr_item = LauncherItem {
                id: format!("git_diff_expr:{trimmed}"),
                kind: ItemKind::GitDiffExpr,
                title: format!("{diff_label} {trimmed}"),
                subtitle: format!("Compare custom git diff expression in {diff_label}"),
                meta: diff_label.to_string(),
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
        self.selected = 0;
        self.scroll_offset = 0;
    }

    pub(super) fn refilter_preserving_selection(&mut self) {
        let prev_id = self.selected_item().map(|i| i.id.clone());
        self.refilter();
        if let Some(pid) = prev_id
            && let Some(pos) = self
                .visible
                .iter()
                .position(|r| self.items[r.item_idx].id == pid)
        {
            self.selected = pos;
        }
    }

    fn trigger_preview(&mut self) {
        if !self.show_preview {
            return;
        }
        self.preview_gen = self.preview_gen.wrapping_add(1);
        let generation = self.preview_gen;
        self.preview_scroll = None;
        self.preview_selection = None;
        let Some(item) = self.selected_item().cloned() else {
            self.preview = PreviewContent::default();
            return;
        };
        let cacheable = !matches!(item.payload, ItemPayload::Pane { .. });
        if cacheable && let Some(cached) = self.preview_cache.get(&item.id) {
            self.preview = cached.clone();
            return;
        }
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

    pub(super) fn pivot_cwd(&mut self, dir: &std::path::Path) {
        self.cancel_home_search();
        self.load_epoch = self.load_epoch.wrapping_add(1);
        self.search_gen = self.search_gen.wrapping_add(1);
        self.preview_gen = self.preview_gen.wrapping_add(1);
        self.loading_key = None;
        self.ctx.cwd = dir.to_path_buf();
        self.ctx.git_root = crate::model::find_git_root(dir);
        self.cache.clear();
        self.preview_cache.clear();
        self.query.clear();
        self.marked_ids.clear();
        self.scope_filter = ScopeFilter::None;
        self.pending_search_at = None;
        self.status_message = Some(format!("Browsing {}", dir.display()));
        if !matches!(self.active_tab, TabId::Git | TabId::Search) {
            self.active_tab = TabId::Files;
            self.file_mode = FileSubMode::Files;
        }
        self.activate_current_tab();
    }

    fn selected_item(&self) -> Option<&LauncherItem> {
        self.visible
            .get(self.selected)
            .and_then(|r| self.items.get(r.item_idx))
    }
}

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

impl Drop for App {
    fn drop(&mut self) {
        self.cancel_home_search();
    }
}

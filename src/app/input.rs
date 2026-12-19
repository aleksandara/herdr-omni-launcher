//! Keyboard and mouse input handling and tab/list navigation for [`App`].

use super::App;
use crate::model::{
    ActionKind, FileSubMode, GitSubMode, ItemPayload, ProcessSubMode, ScopeFilter, TabId,
};
use crate::ui::{PreviewSelection, compute_scroll_offset, extract_preview_selection};
use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use std::time::Instant;

impl App {
    pub(super) fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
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

        // Alt+1..9,0 jumps to visible tabs by position; Alt+Up/Down scrolls preview
        if key.modifiers.contains(KeyModifiers::ALT) {
            match key.code {
                KeyCode::Up => return self.scroll_preview(-4),
                KeyCode::Down => return self.scroll_preview(4),
                KeyCode::Char(c @ ('1'..='9' | '0')) => {
                    let idx = if c == '0' {
                        9
                    } else {
                        (c as usize) - ('1' as usize)
                    };
                    let tabs = TabId::enabled_tabs(&self.ctx.config);
                    if let Some(&tab) = tabs.get(idx) {
                        self.switch_tab(tab);
                    }
                    return;
                }
                KeyCode::Char('a') if matches!(self.active_tab, TabId::Agents | TabId::All) => {
                    return self.run_specific_action(ActionKind::ApproveAgent);
                }
                KeyCode::Char('d') if matches!(self.active_tab, TabId::Agents | TabId::All) => {
                    return self.run_specific_action(ActionKind::DenyAgent);
                }
                KeyCode::Char('n') if matches!(self.active_tab, TabId::Agents | TabId::All) => {
                    return self.jump_to_next_blocked_agent();
                }
                KeyCode::Enter => return self.open_actions_modal(),
                _ => {}
            }
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Enter => {
                    self.run_specific_action(ActionKind::PivotCwd);
                    return;
                }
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
                    } else if self.is_live_home_search() {
                        self.pending_search_at = None;
                        self.spawn_home_search_load();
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
                        self.ctx.config.launch.editor.default_target(),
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
                            ItemPayload::Container { .. } => {
                                self.run_specific_action(ActionKind::DockerToggle {
                                    restart: false,
                                });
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
                    if self.is_live_home_search() {
                        self.pending_search_at = Some(Instant::now());
                    }
                }
            }
            KeyCode::Backspace
                if self.query.is_empty() && self.scope_filter != ScopeFilter::None =>
            {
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
                    if self.is_live_home_search() {
                        self.pending_search_at = Some(Instant::now());
                    }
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
                    self.action_submenu = None;
                    return;
                }
                KeyCode::Char('c') => {
                    self.actions_open = false;
                    self.action_submenu = None;
                    self.should_quit = true;
                    return;
                }
                _ => return,
            }
        }
        match key.code {
            KeyCode::Esc if !self.pop_action_submenu() => {
                self.actions_open = false;
            }
            KeyCode::Left if self.action_query.is_empty() => {
                self.pop_action_submenu();
            }
            KeyCode::Right
                if self.action_query.is_empty()
                    && self
                        .filtered_actions
                        .get(self.action_selected)
                        .is_some_and(crate::model::ActionEntry::is_group) =>
            {
                self.activate_selected_action_entry();
            }
            KeyCode::Up => {
                self.action_selected = self.action_selected.saturating_sub(1);
            }
            KeyCode::Down if self.action_selected + 1 < self.filtered_actions.len() => {
                self.action_selected += 1;
            }
            KeyCode::Enter => {
                self.activate_selected_action_entry();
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

    pub(super) fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.input_modal.is_some() || self.rename_state.is_some() || self.close_confirm.is_some()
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
                if !self.actions_open
                    && self.show_preview
                    && self.regions.preview_inner_area.width > 0
                    && self.regions.preview_inner_area.height > 0
                    && rect_contains(self.regions.preview_inner_area, col, row)
                {
                    self.preview_selection = Some(PreviewSelection {
                        anchor: (col, row),
                        head: (col, row),
                        active: true,
                    });
                    self.status_message = None;
                    return;
                }
                self.preview_selection = None;
                if self.actions_open {
                    if rect_contains(self.regions.action_list_area, col, row) {
                        let idx = self.regions.action_scroll_offset
                            + (row - self.regions.action_list_area.y) as usize;
                        if idx < self.filtered_actions.len() {
                            self.action_selected = idx;
                            self.activate_selected_action_entry();
                        }
                    } else if !rect_contains(self.regions.action_modal_area, col, row) {
                        self.actions_open = false;
                        self.action_submenu = None;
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
                for &(rect, idx) in &self.regions.source_sub_tabs.clone() {
                    if rect_contains(rect, col, row) {
                        self.switch_source_idx(idx);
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
                    let idx =
                        self.regions.list_scroll_offset + (row - self.regions.list_area.y) as usize;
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
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(sel) = &mut self.preview_selection
                    && sel.active
                    && self.regions.preview_inner_area.width > 0
                    && self.regions.preview_inner_area.height > 0
                {
                    sel.head = clamp_to_rect(self.regions.preview_inner_area, col, row);
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                if let Some(mut sel) = self.preview_selection
                    && sel.active
                {
                    if self.regions.preview_inner_area.width > 0
                        && self.regions.preview_inner_area.height > 0
                    {
                        sel.head = clamp_to_rect(self.regions.preview_inner_area, col, row);
                    }
                    sel.active = false;
                    if sel.anchor == sel.head {
                        self.preview_selection = None;
                    } else {
                        let text = extract_preview_selection(
                            &self.regions.preview_rows,
                            self.regions.preview_inner_area,
                            sel,
                        );
                        if text.is_empty() {
                            self.preview_selection = None;
                        } else {
                            crate::actions::copy_to_clipboard(&text);
                            let chars = text.chars().count();
                            let lines = text.lines().count();
                            self.status_message = Some(if lines > 1 {
                                format!("Copied {lines} lines ({chars} chars)")
                            } else {
                                format!("Copied {chars} chars")
                            });
                            self.preview_selection = Some(sel);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn switch_tab(&mut self, tab: TabId) {
        if self.active_tab == tab || !tab.is_enabled(&self.ctx.config) {
            return;
        }
        self.cancel_home_search();
        self.pending_search_at = None;
        self.active_tab = tab;
        self.actions_open = false;
        self.scope_filter = ScopeFilter::None;
        self.preview_selection = None;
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

    pub(super) fn switch_file_mode(&mut self, mode: FileSubMode) {
        if self.file_mode == mode || !mode.is_enabled(&self.ctx.config, &self.ctx.tools) {
            return;
        }
        self.cancel_home_search();
        self.file_mode = mode;
        self.activate_current_tab();
    }

    fn switch_git_mode(&mut self, mode: GitSubMode) {
        if self.git_mode == mode || !mode.is_enabled(&self.ctx.tools) {
            return;
        }
        self.git_mode = mode;
        self.activate_current_tab();
    }

    fn switch_process_mode(&mut self, mode: ProcessSubMode) {
        if self.process_mode == mode || !mode.is_enabled(&self.ctx.tools) {
            return;
        }
        self.process_mode = mode;
        self.activate_current_tab();
    }

    fn switch_source_idx(&mut self, idx: usize) {
        let len = self.ctx.config.custom_sources.len();
        if len == 0 || idx >= len || self.source_idx == idx {
            return;
        }
        self.source_idx = idx;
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
                    self.refilter_preserving_selection();
                }
            }
            TabId::Files => self.switch_file_mode(
                self.file_mode
                    .prev_enabled(&self.ctx.config, &self.ctx.tools),
            ),
            TabId::Git => self.switch_git_mode(self.git_mode.prev_enabled(&self.ctx.tools)),
            TabId::Processes => {
                self.switch_process_mode(self.process_mode.prev_enabled(&self.ctx.tools));
            }
            TabId::Sources => {
                let len = self.ctx.config.custom_sources.len();
                if len > 0 {
                    let prev = if self.source_idx == 0 {
                        len - 1
                    } else {
                        self.source_idx - 1
                    };
                    self.switch_source_idx(prev);
                }
            }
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
                    self.refilter_preserving_selection();
                }
            }
            TabId::Files => self.switch_file_mode(
                self.file_mode
                    .next_enabled(&self.ctx.config, &self.ctx.tools),
            ),
            TabId::Git => self.switch_git_mode(self.git_mode.next_enabled(&self.ctx.tools)),
            TabId::Processes => {
                self.switch_process_mode(self.process_mode.next_enabled(&self.ctx.tools));
            }
            TabId::Sources => {
                let len = self.ctx.config.custom_sources.len();
                if len > 0 {
                    self.switch_source_idx((self.source_idx + 1) % len);
                }
            }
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

    pub(super) fn scroll_preview(&mut self, delta: isize) {
        let base = self.preview_scroll.unwrap_or(self.regions.preview_scroll);
        let max_scroll = self.regions.preview_max_scroll;
        let next = (base as isize + delta).clamp(0, max_scroll as isize) as u16;
        self.preview_scroll = Some(next);
        self.preview_selection = None;
    }
}

fn clamp_to_rect(r: ratatui::layout::Rect, col: u16, row: u16) -> (u16, u16) {
    let x = col.clamp(r.x, r.right().saturating_sub(1));
    let y = row.clamp(r.y, r.bottom().saturating_sub(1));
    (x, y)
}

fn rect_contains(r: ratatui::layout::Rect, col: u16, row: u16) -> bool {
    col >= r.x && col < r.right() && row >= r.y && row < r.bottom()
}

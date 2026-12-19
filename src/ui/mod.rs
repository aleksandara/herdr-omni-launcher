//! Ratatui UI renderer and hit-test regions for mouse interaction.

mod body;
mod modals;

use crate::model::{
    ActionEntry, FileSubMode, GitSubMode, LauncherItem, ProcessSubMode, ScopeFilter, TabId,
};
use crate::preview::PreviewContent;
use crate::theme::Theme;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use std::collections::HashSet;

pub use body::extract_preview_selection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewSelection {
    pub anchor: (u16, u16),
    pub head: (u16, u16),
    pub active: bool,
}

impl PreviewSelection {
    /// Return `(start, end)` ordered top-to-bottom, left-to-right.
    #[must_use]
    pub fn normalized(self) -> ((u16, u16), (u16, u16)) {
        if (self.anchor.1, self.anchor.0) <= (self.head.1, self.head.0) {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }
}

#[derive(Clone, Debug)]
pub struct VisibleRow {
    pub item_idx: usize,
    pub match_indices: Vec<u32>,
}

/// Interactive mouse hit-test rectangles recorded during each render pass.
#[derive(Clone, Debug, Default)]
pub struct UiRegions {
    pub tabs: Vec<(Rect, TabId)>,
    pub file_sub_tabs: Vec<(Rect, FileSubMode)>,
    pub git_sub_tabs: Vec<(Rect, GitSubMode)>,
    pub process_sub_tabs: Vec<(Rect, ProcessSubMode)>,
    pub source_sub_tabs: Vec<(Rect, usize)>,
    pub list_area: Rect,
    pub list_scroll_offset: usize,
    pub preview_area: Rect,
    pub preview_inner_area: Rect,
    pub preview_rows: Vec<Vec<Option<String>>>,
    pub preview_scroll: u16,
    pub preview_max_scroll: u16,
    pub preview_toggle: Rect,
    pub actions_button: Rect,
    pub action_modal_area: Rect,
    pub action_list_area: Rect,
    pub action_scroll_offset: usize,
}

/// Snapshot of UI state passed to [`draw`].
pub struct UiState<'a> {
    pub theme: &'a Theme,
    pub active_tab: TabId,
    pub enabled_tabs: &'a [TabId],
    pub file_mode: FileSubMode,
    pub enabled_file_modes: &'a [FileSubMode],
    pub git_mode: GitSubMode,
    pub enabled_git_modes: &'a [GitSubMode],
    pub process_mode: ProcessSubMode,
    pub enabled_process_modes: &'a [ProcessSubMode],
    pub source_idx: usize,
    pub custom_source_names: &'a [String],
    pub scope_filter: ScopeFilter,
    pub query: &'a str,
    pub is_loading: bool,
    pub is_agent_pane: bool,
    pub items: &'a [LauncherItem],
    pub visible: &'a [VisibleRow],
    pub selected: usize,
    pub scroll_offset: usize,
    pub collapsed_keys: &'a HashSet<String>,
    pub marked_ids: &'a HashSet<String>,
    pub show_preview: bool,
    pub preview: &'a PreviewContent,
    pub preview_scroll: Option<u16>,
    pub preview_selection: Option<PreviewSelection>,
    pub actions_open: bool,
    pub action_query: &'a str,
    pub actions: &'a [ActionEntry],
    pub action_selected: usize,
    pub action_submenu_title: Option<&'a str>,
    pub input_modal: Option<(&'a str, &'a str, &'a str)>,
    pub status_message: Option<&'a str>,
}

pub fn draw(frame: &mut Frame<'_>, state: &UiState<'_>, regions: &mut UiRegions) {
    *regions = UiRegions::default();
    let area = frame.area();
    let t = state.theme;

    frame.render_widget(
        Block::default().style(Style::default().bg(t.panel_bg)),
        area,
    );

    let has_sub_bar = matches!(
        state.active_tab,
        TabId::Files | TabId::Git | TabId::Processes | TabId::Sources
    );
    let constraints = if has_sub_bar {
        vec![
            Constraint::Length(1), // Top tab bar
            Constraint::Length(1), // Sub-bar
            Constraint::Length(3), // Search input
            Constraint::Min(4),    // List + Preview
            Constraint::Length(1), // Footer
        ]
    } else {
        vec![
            Constraint::Length(1), // Top tab bar
            Constraint::Length(3), // Search input
            Constraint::Min(4),    // List + Preview
            Constraint::Length(1), // Footer
        ]
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(area);

    let (tab_area, sub_area, search_area, body_area, footer_area) = if has_sub_bar {
        (chunks[0], Some(chunks[1]), chunks[2], chunks[3], chunks[4])
    } else {
        (chunks[0], None, chunks[1], chunks[2], chunks[3])
    };

    render_tab_bar(frame, tab_area, state, regions);
    if let Some(sub) = sub_area {
        render_sub_bar(frame, sub, state, regions);
    }
    render_search_box(frame, search_area, state);
    body::render_body(frame, body_area, state, regions);
    render_footer(frame, footer_area, state, regions);

    if state.actions_open {
        modals::render_actions_modal(frame, area, state, regions);
    }
    if let Some((title, hint, input)) = state.input_modal {
        modals::render_input_modal(frame, area, state.theme, title, hint, input);
    }
}

fn render_tab_bar(frame: &mut Frame<'_>, area: Rect, state: &UiState<'_>, regions: &mut UiRegions) {
    let t = state.theme;
    let mut spans = Vec::new();
    let mut x = area.x;

    for &tab in state.enabled_tabs {
        let active = tab == state.active_tab;
        let text = format!(" {} {} ", tab.icon(), tab.label());
        let width = Span::raw(&text).width() as u16;
        let rect = Rect::new(x, area.y, width.min(area.right().saturating_sub(x)), 1);
        regions.tabs.push((rect, tab));
        x = x.saturating_add(width + 1);

        let style = if active {
            Style::default()
                .bg(t.accent)
                .fg(t.panel_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(t.surface_dim).fg(t.subtext0)
        };
        spans.push(Span::styled(text, style));
        spans.push(Span::styled(" ", Style::default().bg(t.panel_bg)));
    }

    let preview_label = if state.show_preview {
        " Preview:ON ^P "
    } else {
        " Preview:OFF ^P "
    };
    let count_label = format!(" {} items ", state.visible.len());
    let right_width = (preview_label.len() + count_label.len()) as u16;
    if area.width > x.saturating_sub(area.x) + right_width + 2 {
        let pad = area.width - (x - area.x) - right_width;
        spans.push(Span::styled(
            " ".repeat(pad as usize),
            Style::default().bg(t.panel_bg),
        ));
        spans.push(Span::styled(
            count_label,
            Style::default().bg(t.panel_bg).fg(t.overlay1),
        ));
        let p_rect = Rect::new(
            area.right().saturating_sub(preview_label.len() as u16),
            area.y,
            preview_label.len() as u16,
            1,
        );
        regions.preview_toggle = p_rect;
        spans.push(Span::styled(
            preview_label,
            Style::default().bg(t.surface0).fg(t.text),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_sub_bar(frame: &mut Frame<'_>, area: Rect, state: &UiState<'_>, regions: &mut UiRegions) {
    let t = state.theme;
    let mut spans = vec![Span::styled(" ", Style::default().bg(t.surface_dim))];
    let mut x = area.x + 1;

    match state.active_tab {
        TabId::Files => {
            for &mode in state.enabled_file_modes {
                let active = mode == state.file_mode;
                let text = format!(" {} {} ", mode.label(), mode.shortcut_hint());
                let width = text.chars().count() as u16;
                let rect = Rect::new(x, area.y, width.min(area.right().saturating_sub(x)), 1);
                regions.file_sub_tabs.push((rect, mode));
                x = x.saturating_add(width + 1);

                let style = if active {
                    Style::default()
                        .bg(t.surface1)
                        .fg(t.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().bg(t.surface_dim).fg(t.overlay1)
                };
                spans.push(Span::styled(text, style));
                spans.push(Span::styled(" ", Style::default().bg(t.surface_dim)));
            }
        }
        TabId::Git => {
            for &mode in state.enabled_git_modes {
                let active = mode == state.git_mode;
                let text = format!(" {} ", mode.label());
                let width = text.chars().count() as u16;
                let rect = Rect::new(x, area.y, width.min(area.right().saturating_sub(x)), 1);
                regions.git_sub_tabs.push((rect, mode));
                x = x.saturating_add(width + 1);

                let style = if active {
                    Style::default()
                        .bg(t.surface1)
                        .fg(t.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().bg(t.surface_dim).fg(t.overlay1)
                };
                spans.push(Span::styled(text, style));
                spans.push(Span::styled(" ", Style::default().bg(t.surface_dim)));
            }
        }
        TabId::Processes => {
            for &mode in state.enabled_process_modes {
                let active = mode == state.process_mode;
                let text = format!(" {} ", mode.label());
                let width = Span::raw(&text).width() as u16;
                let rect = Rect::new(x, area.y, width.min(area.right().saturating_sub(x)), 1);
                regions.process_sub_tabs.push((rect, mode));
                x = x.saturating_add(width + 1);

                let style = if active {
                    Style::default()
                        .bg(t.surface1)
                        .fg(t.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().bg(t.surface_dim).fg(t.overlay1)
                };
                spans.push(Span::styled(text, style));
                spans.push(Span::styled(" ", Style::default().bg(t.surface_dim)));
            }
        }
        TabId::Sources => {
            for (idx, name) in state.custom_source_names.iter().enumerate() {
                let active = idx == state.source_idx;
                let text = format!(" {name} ");
                let width = Span::raw(&text).width() as u16;
                let rect = Rect::new(x, area.y, width.min(area.right().saturating_sub(x)), 1);
                regions.source_sub_tabs.push((rect, idx));
                x = x.saturating_add(width + 1);

                let style = if active {
                    Style::default()
                        .bg(t.surface1)
                        .fg(t.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().bg(t.surface_dim).fg(t.overlay1)
                };
                spans.push(Span::styled(text, style));
                spans.push(Span::styled(" ", Style::default().bg(t.surface_dim)));
            }
        }
        _ => {}
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.surface_dim)),
        area,
    );
}

fn render_search_box(frame: &mut Frame<'_>, area: Rect, state: &UiState<'_>) {
    let t = state.theme;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(t.accent))
        .style(Style::default().bg(t.panel_bg));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut spans = vec![Span::styled(
        " ❯ ",
        Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
    )];

    if let Some(badge) = state.scope_filter.badge() {
        spans.push(Span::styled(
            format!(" {badge} "),
            Style::default()
                .bg(t.surface0)
                .fg(t.accent)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::raw(" "));
    }

    spans.push(Span::styled(state.query, Style::default().fg(t.text)));
    spans.push(Span::styled("▏", Style::default().fg(t.accent)));

    if !state.marked_ids.is_empty() {
        spans.push(Span::styled(
            format!("  [{} marked]", state.marked_ids.len()),
            Style::default().fg(t.green).add_modifier(Modifier::BOLD),
        ));
    } else if state.is_loading {
        spans.push(Span::styled("  ⟳ loading…", Style::default().fg(t.yellow)));
    } else if state.query.is_empty() {
        let hint = match (state.active_tab, state.scope_filter) {
            (_, s) if s != ScopeFilter::None => "  Backspace clears filter · Type to search",
            (TabId::All, _) => "  @ agents · ! blocked · % panes · > cmds · Tab switch",
            (TabId::Agents, _) => "  @ agents · ! needs you · % panes · $ shells",
            (TabId::Commands, _) => "  Filter commands · Enter run · ^E new pane",
            (TabId::Files, _) if state.is_agent_pane => {
                "  ^f files · ^d dirs · ^g git · ^x zoxide · ^o home · @agent"
            }
            (TabId::Files, _) => "  ^f files · ^d dirs · ^g git · ^x zoxide · ^o home",
            (TabId::Search, _) => "  Grep code (2+ chars) · % panes",
            (TabId::History, _) => "  Filter history · Enter paste",
            (TabId::Git, _) => "  + staged · ~ unstaged · Enter diff · ^K actions",
            (TabId::Hosts, _) => "  Filter hosts · Enter attach",
            (TabId::Processes, _) => "  Filter processes · ←/→ mode · ^X stop",
            (TabId::Sources, _) => "  Filter source · ←/→ switch · Enter run",
        };
        spans.push(Span::styled(hint, Style::default().fg(t.overlay0)));
    } else if state.is_agent_pane && state.active_tab == TabId::Files {
        spans.push(Span::styled(
            "  [@agent paste]",
            Style::default().fg(t.mauve),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

fn render_footer(frame: &mut Frame<'_>, area: Rect, state: &UiState<'_>, regions: &mut UiRegions) {
    let t = state.theme;
    let hints = if let Some(msg) = state.status_message {
        format!(" {msg}")
    } else if let Some(row) = state.visible.get(state.selected)
        && let Some(item) = state.items.get(row.item_idx)
        && !item.subtitle.is_empty()
    {
        format!(
            " {}  ·  Tab: switch · Enter: run · ^P: preview",
            item.subtitle
        )
    } else {
        " Tab: switch · ↑↓: nav · Enter: run · ^K: actions · ^P: preview · Esc: close".to_string()
    };

    let action_btn = " Actions ^K ";
    let btn_len = action_btn.len() as u16;
    let mut spans = Vec::new();

    if area.width > btn_len + 10 {
        let max_hint_cols = area.width.saturating_sub(btn_len + 1) as usize;
        let truncated = truncate_to_width(&hints, max_hint_cols);
        let used = Span::raw(&truncated).width() as u16;
        spans.push(Span::styled(truncated, Style::default().fg(t.overlay1)));
        let pad = area.width.saturating_sub(used + btn_len);
        if pad > 0 {
            spans.push(Span::styled(" ".repeat(pad as usize), Style::default()));
        }
        regions.actions_button =
            Rect::new(area.right().saturating_sub(btn_len), area.y, btn_len, 1);
        spans.push(Span::styled(
            action_btn,
            Style::default()
                .bg(t.surface0)
                .fg(t.accent)
                .add_modifier(Modifier::BOLD),
        ));
    } else {
        spans.push(Span::styled(hints, Style::default().fg(t.overlay1)));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.panel_bg)),
        area,
    );
}

fn truncate_to_width(text: &str, max_width: usize) -> String {
    if Span::raw(text).width() <= max_width {
        return text.to_string();
    }
    if max_width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut width = 0usize;
    let budget = max_width.saturating_sub(1);
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        let s: &str = ch.encode_utf8(&mut buf);
        let cw = Span::raw(s).width();
        if width + cw > budget {
            break;
        }
        out.push(ch);
        width += cw;
    }
    out.push('…');
    out
}

#[must_use]
pub fn compute_scroll_offset(
    selected: usize,
    current: usize,
    height: usize,
    total: usize,
) -> usize {
    if total == 0 || height == 0 {
        return 0;
    }
    let mut offset = current.min(total.saturating_sub(1));
    if selected < offset {
        offset = selected;
    } else if selected >= offset + height {
        offset = selected + 1 - height;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn scroll_offset_tracks_selection_bounds() {
        assert_eq!(compute_scroll_offset(0, 0, 10, 0), 0);
        assert_eq!(compute_scroll_offset(2, 5, 10, 20), 2);
        assert_eq!(compute_scroll_offset(15, 0, 10, 20), 6);
        assert_eq!(compute_scroll_offset(7, 5, 10, 20), 5);
    }

    #[test]
    fn draw_renders_without_panicking() {
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        let theme = Theme::catppuccin_latte();
        let preview = PreviewContent::default();
        let collapsed = HashSet::new();
        let state = UiState {
            theme: &theme,
            active_tab: TabId::Files,
            enabled_tabs: &TabId::ALL,
            file_mode: FileSubMode::Files,
            enabled_file_modes: &FileSubMode::ALL,
            git_mode: GitSubMode::All,
            enabled_git_modes: &GitSubMode::ALL,
            process_mode: ProcessSubMode::All,
            enabled_process_modes: &ProcessSubMode::ALL,
            source_idx: 0,
            custom_source_names: &[],
            scope_filter: ScopeFilter::None,
            query: "",
            is_loading: false,
            is_agent_pane: false,
            items: &[],
            visible: &[],
            selected: 0,
            scroll_offset: 0,
            collapsed_keys: &collapsed,
            marked_ids: &collapsed,
            show_preview: true,
            preview: &preview,
            preview_scroll: None,
            preview_selection: None,
            actions_open: false,
            action_query: "",
            actions: &[],
            action_selected: 0,
            action_submenu_title: None,
            input_modal: None,
            status_message: None,
        };
        let mut regions = UiRegions::default();
        terminal.draw(|f| draw(f, &state, &mut regions)).unwrap();
        assert_eq!(regions.tabs.len(), TabId::ALL.len());
        assert_eq!(regions.file_sub_tabs.len(), FileSubMode::ALL.len());
    }

    #[test]
    fn narrow_and_short_modals_do_not_panic() {
        use crate::model::ActionKind;

        let theme = Theme::catppuccin_latte();
        let preview = PreviewContent::default();
        let collapsed = HashSet::new();
        let actions: Vec<ActionEntry> = (0..15)
            .map(|i| {
                ActionEntry::leaf(
                    ActionKind::CopyPath,
                    format!("Action {i}"),
                    "Enter",
                    "",
                    i == 0,
                )
            })
            .collect();

        for (w, h) in [(20, 5), (30, 8), (10, 4)] {
            let backend = TestBackend::new(w, h);
            let mut terminal = Terminal::new(backend).unwrap();
            let state = UiState {
                theme: &theme,
                active_tab: TabId::Files,
                enabled_tabs: &TabId::ALL,
                file_mode: FileSubMode::Files,
                enabled_file_modes: &FileSubMode::ALL,
                git_mode: GitSubMode::All,
                enabled_git_modes: &GitSubMode::ALL,
                process_mode: ProcessSubMode::All,
                enabled_process_modes: &ProcessSubMode::ALL,
                source_idx: 0,
                custom_source_names: &[],
                scope_filter: ScopeFilter::None,
                query: "",
                is_loading: false,
                is_agent_pane: false,
                items: &[],
                visible: &[],
                selected: 0,
                scroll_offset: 0,
                collapsed_keys: &collapsed,
                marked_ids: &collapsed,
                show_preview: false,
                preview: &preview,
                preview_scroll: None,
                preview_selection: None,
                actions_open: true,
                action_query: "",
                actions: &actions,
                action_selected: 12,
                action_submenu_title: None,
                input_modal: Some(("Prompt", "Enter text", "hello")),
                status_message: Some(
                    "A very long status message that should truncate before the actions button",
                ),
            };
            let mut regions = UiRegions::default();
            terminal.draw(|f| draw(f, &state, &mut regions)).unwrap();
            assert!(regions.action_modal_area.right() <= w);
            assert!(regions.action_modal_area.bottom() <= h);
        }
    }

    #[test]
    fn emoji_tab_widths_and_preview_highlight_scroll() {
        let backend = TestBackend::new(120, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let theme = Theme::catppuccin_latte();
        let preview = PreviewContent {
            title: "test.rs".to_string(),
            lines: (0..60).map(|i| Line::from(format!("line {i}"))).collect(),
            highlight_line: Some(30),
            tail_to_bottom: false,
        };
        let collapsed = HashSet::new();
        let state = UiState {
            theme: &theme,
            active_tab: TabId::Agents,
            enabled_tabs: &TabId::ALL,
            file_mode: FileSubMode::Files,
            enabled_file_modes: &FileSubMode::ALL,
            git_mode: GitSubMode::All,
            enabled_git_modes: &GitSubMode::ALL,
            process_mode: ProcessSubMode::All,
            enabled_process_modes: &ProcessSubMode::ALL,
            source_idx: 0,
            custom_source_names: &[],
            scope_filter: ScopeFilter::None,
            query: "",
            is_loading: false,
            is_agent_pane: false,
            items: &[],
            visible: &[],
            selected: 0,
            scroll_offset: 0,
            collapsed_keys: &collapsed,
            marked_ids: &collapsed,
            show_preview: true,
            preview: &preview,
            preview_scroll: None,
            preview_selection: None,
            actions_open: false,
            action_query: "",
            actions: &[],
            action_selected: 0,
            action_submenu_title: None,
            input_modal: None,
            status_message: None,
        };
        let mut regions = UiRegions::default();
        terminal.draw(|f| draw(f, &state, &mut regions)).unwrap();

        // Tab with emoji (" 🤖 Agents ") has display width 11, not char count 10.
        let agents_rect = regions
            .tabs
            .iter()
            .find(|(_, t)| *t == TabId::Agents)
            .map(|(r, _)| *r)
            .unwrap();
        assert_eq!(agents_rect.width, 11);
        // Highlighted line 30 should auto-scroll into view.
        assert!(regions.preview_scroll > 0);
        assert!(regions.preview_max_scroll > 0);
    }
}

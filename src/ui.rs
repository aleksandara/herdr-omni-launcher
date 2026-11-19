//! Ratatui UI renderer and hit-test regions for mouse interaction.

use crate::model::{
    ActionEntry, FileSubMode, GitSubMode, ItemKind, LauncherItem, ProcessSubMode, ScopeFilter,
    StatusTone, TabId,
};
use crate::preview::PreviewContent;
use crate::theme::Theme;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use std::collections::HashSet;

/// A filtered/visible row referencing an index in `items`.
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
    pub list_area: Rect,
    pub list_scroll_offset: usize,
    pub preview_area: Rect,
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
    pub process_mode: ProcessSubMode,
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
    pub actions_open: bool,
    pub action_query: &'a str,
    pub actions: &'a [ActionEntry],
    pub action_selected: usize,
    pub input_modal: Option<(&'a str, &'a str, &'a str)>,
    pub status_message: Option<&'a str>,
}

pub fn draw(frame: &mut Frame<'_>, state: &UiState<'_>, regions: &mut UiRegions) {
    *regions = UiRegions::default();
    let area = frame.area();
    let t = state.theme;

    frame.render_widget(Block::default().style(Style::default().bg(t.panel_bg)), area);

    let has_sub_bar = matches!(
        state.active_tab,
        TabId::Files | TabId::Git | TabId::Processes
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
    render_body(frame, body_area, state, regions);
    render_footer(frame, footer_area, state, regions);

    if state.actions_open {
        render_actions_modal(frame, area, state, regions);
    }
    if let Some((title, hint, input)) = state.input_modal {
        render_input_modal(frame, area, state.theme, title, hint, input);
    }
}

fn render_input_modal(
    frame: &mut Frame<'_>,
    area: Rect,
    t: &Theme,
    title: &str,
    hint: &str,
    input: &str,
) {
    let width = area.width.min(72);
    let height = 6u16.min(area.height.saturating_sub(2).max(1)).min(area.height);
    if width == 0 || height == 0 {
        return;
    }
    let pos_x = area.x + (area.width.saturating_sub(width)) / 2;
    let pos_y = area.y + (area.height.saturating_sub(height)) / 2;
    let modal = Rect::new(pos_x, pos_y, width, height);

    frame.render_widget(Clear, modal);

    let block = Block::default()
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(t.accent))
        .style(Style::default().bg(t.surface_dim));

    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(inner);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {hint}"),
            Style::default().fg(t.subtext0),
        ))),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new("─".repeat(chunks[1].width as usize)).style(Style::default().fg(t.border)),
        chunks[1],
    );
    let input_line = Line::from(vec![
        Span::styled(" ❯ ", Style::default().fg(t.accent)),
        Span::styled(input, Style::default().fg(t.text)),
        Span::styled("▏", Style::default().fg(t.accent)),
    ]);
    frame.render_widget(Paragraph::new(input_line), chunks[2]);
}

fn render_tab_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &UiState<'_>,
    regions: &mut UiRegions,
) {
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

fn render_sub_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &UiState<'_>,
    regions: &mut UiRegions,
) {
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
            for mode in GitSubMode::ALL {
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
            for mode in ProcessSubMode::ALL {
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
        spans.push(Span::styled(
            "  ⟳ loading…",
            Style::default().fg(t.yellow),
        ));
    } else if state.query.is_empty() {
        let hint = match (state.active_tab, state.scope_filter) {
            (_, s) if s != ScopeFilter::None => "  Backspace clears filter · Type to search",
            (TabId::All, _) => "  @ agents · ! blocked · % panes · > cmds · Tab switch",
            (TabId::Agents, _) => "  @ agents · ! needs you · % panes · $ shells",
            (TabId::Commands, _) => "  Type to filter · Enter run · ^E new pane",
            (TabId::Files, _) if state.is_agent_pane => {
                "  ^f files · ^d dirs · ^g git · ^x zoxide · ^o home · @agent"
            }
            (TabId::Files, _) => "  ^f files · ^d dirs · ^g git · ^x zoxide · ^o home",
            (TabId::Search, _) => "  Type 2+ chars to grep with rg",
            (TabId::History, _) => "  Type to filter shell history · Enter paste",
            (TabId::Git, _) => "  + staged · ~ unstaged · Enter hunk · ^K actions",
            (TabId::Hosts, _) => "  Type to filter remote hosts · Enter attach",
            (TabId::Processes, _) => "  Filter ports & processes · ←/→ sub-mode · ^X terminate",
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

fn render_body(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &UiState<'_>,
    regions: &mut UiRegions,
) {
    let show_split = state.show_preview && area.width >= 90;
    let (list_area, preview_area) = if show_split {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(area);
        (cols[0], Some(cols[1]))
    } else {
        (area, None)
    };

    render_list(frame, list_area, state, regions);
    if let Some(p_area) = preview_area {
        regions.preview_area = p_area;
        render_preview(frame, p_area, state, regions);
    }
}

fn render_list(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &UiState<'_>,
    regions: &mut UiRegions,
) {
    let t = state.theme;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(t.border))
        .style(Style::default().bg(t.panel_bg));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    regions.list_area = inner;

    let height = inner.height as usize;
    if height == 0 {
        return;
    }

    let offset = compute_scroll_offset(state.selected, state.scroll_offset, height, state.visible.len());
    regions.list_scroll_offset = offset;

    if state.visible.is_empty() {
        let msg = if state.is_loading {
            "  Scanning…"
        } else {
            "  No matching items"
        };
        frame.render_widget(
            Paragraph::new(msg).style(Style::default().fg(t.overlay1)),
            inner,
        );
        return;
    }

    let rows: Vec<ListItem<'_>> = state
        .visible
        .iter()
        .enumerate()
        .skip(offset)
        .take(height)
        .map(|(vis_idx, row)| {
            let item = &state.items[row.item_idx];
            let is_selected = vis_idx == state.selected;
            build_list_item(item, &row.match_indices, is_selected, inner.width, state)
        })
        .collect();

    frame.render_widget(List::new(rows), inner);
}

fn build_list_item<'a>(
    item: &'a LauncherItem,
    match_indices: &[u32],
    is_selected: bool,
    width: u16,
    state: &UiState<'_>,
) -> ListItem<'a> {
    let t = state.theme;
    let row_bg = if is_selected { t.surface0 } else { t.panel_bg };

    let mut spans = Vec::new();
    let is_marked = state.marked_ids.contains(&item.id);
    let sel_bar = if is_selected {
        "▌"
    } else if is_marked {
        "┃"
    } else {
        " "
    };
    spans.push(Span::styled(
        sel_bar,
        Style::default()
            .bg(row_bg)
            .fg(if is_marked { t.green } else { t.accent }),
    ));
    if is_marked {
        spans.push(Span::styled(
            "✓ ",
            Style::default()
                .bg(row_bg)
                .fg(t.green)
                .add_modifier(Modifier::BOLD),
        ));
    }

    // Indentation (used by `C-b g` Agents tree)
    if item.indent > 0 {
        spans.push(Span::styled(
            "  ".repeat(item.indent as usize),
            Style::default().bg(row_bg),
        ));
    }

    // Collapse/expand chevron for tree group nodes
    if item.has_children {
        let collapsed = item
            .tree_key
            .as_ref()
            .is_some_and(|k| state.collapsed_keys.contains(k));
        let chevron = if collapsed { "▸ " } else { "▾ " };
        spans.push(Span::styled(
            chevron,
            Style::default().bg(row_bg).fg(t.overlay1),
        ));
    }

    // Status glyph (Agents / Git)
    if let Some(glyph) = item.status_glyph {
        let color = tone_color(item.status_tone, t);
        spans.push(Span::styled(
            format!("{glyph} "),
            Style::default().bg(row_bg).fg(color),
        ));
    }

    // Item icon
    let icon_fg = item
        .icon_color
        .map_or_else(|| tone_color(item.status_tone, t), |(r, g, b)| Color::Rgb(r, g, b));
    spans.push(Span::styled(
        format!("{} ", item.icon),
        Style::default().bg(row_bg).fg(icon_fg),
    ));

    // Title with fuzzy-match character highlights
    let title_style = if is_selected || item.is_focused {
        Style::default()
            .bg(row_bg)
            .fg(t.text)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().bg(row_bg).fg(t.text)
    };
    let hl_style = Style::default()
        .bg(row_bg)
        .fg(t.accent)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);

    append_highlighted_spans(&mut spans, &item.title, match_indices, title_style, hl_style);

    // Subtitle / meta
    if !item.subtitle.is_empty() && item.kind != ItemKind::Workspace {
        spans.push(Span::styled(
            format!("  {}", item.subtitle),
            Style::default().bg(row_bg).fg(t.overlay1),
        ));
    }

    // Right-hand metadata (shortcut or meta)
    let right_text = item
        .shortcut
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| (!item.meta.is_empty()).then_some(item.meta.as_str()));

    if let Some(rt) = right_text {
        let used: usize = spans.iter().map(Span::width).sum();
        let rt_len = Span::raw(rt).width() + 2;
        if (width as usize) > used + rt_len + 2 {
            let pad = (width as usize) - used - rt_len;
            spans.push(Span::styled(
                " ".repeat(pad),
                Style::default().bg(row_bg),
            ));
            spans.push(Span::styled(
                format!(" {rt} "),
                Style::default().bg(row_bg).fg(t.mauve),
            ));
        }
    }

    ListItem::new(Line::from(spans)).style(Style::default().bg(row_bg))
}

fn render_preview(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &UiState<'_>,
    regions: &mut UiRegions,
) {
    let t = state.theme;
    let title = if state.preview.title.is_empty() {
        " Preview ".to_string()
    } else {
        format!(" {} ", state.preview.title)
    };

    let block = Block::default()
        .title(Span::styled(title, Style::default().fg(t.accent).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(t.border))
        .style(Style::default().bg(t.panel_bg));

    let inner_width = area.width.saturating_sub(2).max(1) as usize;
    let inner_height = area.height.saturating_sub(2) as usize;
    let mut visual_rows: usize = 0;
    let mut highlight_visual_row: Option<usize> = None;
    for (idx, line) in state.preview.lines.iter().enumerate() {
        if state.preview.highlight_line == Some(idx) {
            highlight_visual_row = Some(visual_rows);
        }
        let w = line.width();
        visual_rows += if w == 0 { 1 } else { w.div_ceil(inner_width) };
    }
    let max_scroll = visual_rows.saturating_sub(inner_height).min(u16::MAX as usize) as u16;
    let scroll_y = match state.preview_scroll {
        Some(s) => s.min(max_scroll),
        None if state.preview.tail_to_bottom && inner_height > 0 => max_scroll,
        None => {
            if let Some(hl_row) = highlight_visual_row
                && inner_height > 0
            {
                let centered = hl_row.saturating_sub(inner_height / 2);
                centered.min(max_scroll as usize) as u16
            } else {
                0
            }
        }
    };
    regions.preview_scroll = scroll_y;
    regions.preview_max_scroll = max_scroll;

    let lines: Vec<Line<'static>> = if let Some(hl_idx) = state.preview.highlight_line {
        state
            .preview
            .lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                if i == hl_idx {
                    let mut styled = line.clone();
                    styled.style = Style::default()
                        .bg(t.surface0)
                        .fg(t.text)
                        .add_modifier(Modifier::BOLD);
                    for s in &mut styled.spans {
                        s.style = s.style.bg(t.surface0).fg(t.text);
                    }
                    styled
                } else {
                    line.clone()
                }
            })
            .collect()
    } else {
        state.preview.lines.clone()
    };

    let para = Paragraph::new(lines)
        .block(block)
        .style(Style::default().fg(t.text).bg(t.panel_bg))
        .scroll((scroll_y, 0))
        .wrap(Wrap { trim: false });

    frame.render_widget(para, area);
}

fn render_footer(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &UiState<'_>,
    regions: &mut UiRegions,
) {
    let t = state.theme;
    let hints = if let Some(msg) = state.status_message {
        format!(" {msg}")
    } else if let Some(row) = state.visible.get(state.selected)
        && let Some(item) = state.items.get(row.item_idx)
        && !item.subtitle.is_empty()
    {
        format!(" {}  ·  Tab: switch · Enter: run · ^P: preview", item.subtitle)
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
        regions.actions_button = Rect::new(
            area.right().saturating_sub(btn_len),
            area.y,
            btn_len,
            1,
        );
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

fn render_actions_modal(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &UiState<'_>,
    regions: &mut UiRegions,
) {
    let t = state.theme;
    let width = area.width.min(54);
    let desired_h = (state.actions.len() as u16).saturating_add(5).max(6);
    let height = desired_h
        .min(area.height.saturating_sub(2).max(1))
        .min(area.height);
    if width == 0 || height == 0 {
        return;
    }
    let pos_x = area.right().saturating_sub(width + 2).max(area.x);
    let pos_y = area.bottom().saturating_sub(height + 2).max(area.y);
    let modal = Rect::new(pos_x, pos_y, width, height);
    regions.action_modal_area = modal;

    frame.render_widget(Clear, modal);

    let block = Block::default()
        .title(Span::styled(
            " Actions ",
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(t.accent))
        .style(Style::default().bg(t.surface_dim));

    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1), Constraint::Min(1)])
        .split(inner);

    let filter_line = Line::from(vec![
        Span::styled(" ❯ ", Style::default().fg(t.accent)),
        Span::styled(state.action_query, Style::default().fg(t.text)),
        Span::styled("▏", Style::default().fg(t.accent)),
    ]);
    frame.render_widget(Paragraph::new(filter_line), chunks[0]);
    frame.render_widget(
        Paragraph::new("─".repeat(chunks[1].width as usize)).style(Style::default().fg(t.border)),
        chunks[1],
    );

    regions.action_list_area = chunks[2];
    let list_height = chunks[2].height as usize;
    let offset = compute_scroll_offset(state.action_selected, 0, list_height, state.actions.len());
    regions.action_scroll_offset = offset;
    let rows: Vec<ListItem<'_>> = state
        .actions
        .iter()
        .enumerate()
        .skip(offset)
        .take(list_height)
        .map(|(idx, act)| {
            let sel = idx == state.action_selected;
            let bg = if sel { t.surface0 } else { t.surface_dim };
            let mut spans = vec![
                Span::styled(
                    if sel { "▌ " } else { "  " },
                    Style::default().bg(bg).fg(t.accent),
                ),
                Span::styled(
                    act.label.as_str(),
                    Style::default().bg(bg).fg(t.text).add_modifier(if sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
            ];
            if !act.shortcut.is_empty() {
                let used: usize = spans.iter().map(Span::width).sum();
                let sc_len = Span::raw(act.shortcut).width() + 2;
                if (chunks[2].width as usize) > used + sc_len {
                    let pad = (chunks[2].width as usize) - used - sc_len;
                    spans.push(Span::styled(" ".repeat(pad), Style::default().bg(bg)));
                    spans.push(Span::styled(
                        format!(" {} ", act.shortcut),
                        Style::default().bg(bg).fg(t.mauve),
                    ));
                }
            }
            ListItem::new(Line::from(spans)).style(Style::default().bg(bg))
        })
        .collect();

    frame.render_widget(List::new(rows), chunks[2]);
}

fn append_highlighted_spans<'a>(
    spans: &mut Vec<Span<'a>>,
    text: &'a str,
    indices: &[u32],
    normal: Style,
    highlight: Style,
) {
    if indices.is_empty() {
        spans.push(Span::styled(text, normal));
        return;
    }

    let mut idx_pos = 0;
    let mut byte_start = 0;
    let mut current_hl = false;

    for (char_idx, (b_idx, ch)) in text.char_indices().enumerate() {
        while idx_pos < indices.len() && (indices[idx_pos] as usize) < char_idx {
            idx_pos += 1;
        }
        let is_hl = idx_pos < indices.len() && (indices[idx_pos] as usize) == char_idx;
        if char_idx > 0 && is_hl != current_hl {
            let slice = &text[byte_start..b_idx];
            spans.push(Span::styled(slice, if current_hl { highlight } else { normal }));
            byte_start = b_idx;
        }
        current_hl = is_hl;
        let _ = ch;
    }

    if byte_start < text.len() {
        spans.push(Span::styled(
            &text[byte_start..],
            if current_hl { highlight } else { normal },
        ));
    }
}

fn tone_color(tone: StatusTone, t: &Theme) -> Color {
    match tone {
        StatusTone::Normal => t.text,
        StatusTone::Blocked => t.red,
        StatusTone::Working => t.yellow,
        StatusTone::Done => t.green,
        StatusTone::Idle => t.teal,
        StatusTone::Accent => t.accent,
        StatusTone::Muted => t.overlay1,
    }
}

#[must_use]
pub fn compute_scroll_offset(selected: usize, current: usize, height: usize, total: usize) -> usize {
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
            process_mode: ProcessSubMode::All,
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
            actions_open: false,
            action_query: "",
            actions: &[],
            action_selected: 0,
            input_modal: None,
            status_message: None,
        };
        let mut regions = UiRegions::default();
        terminal
            .draw(|f| draw(f, &state, &mut regions))
            .unwrap();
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
            .map(|i| ActionEntry {
                kind: ActionKind::CopyPath,
                label: format!("Action {i}"),
                shortcut: "Enter",
                icon: "",
                is_default: i == 0,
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
                process_mode: ProcessSubMode::All,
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
                actions_open: true,
                action_query: "",
                actions: &actions,
                action_selected: 12,
                input_modal: Some(("Prompt", "Enter text", "hello")),
                status_message: Some("A very long status message that should truncate before the actions button"),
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
            process_mode: ProcessSubMode::All,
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
            actions_open: false,
            action_query: "",
            actions: &[],
            action_selected: 0,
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

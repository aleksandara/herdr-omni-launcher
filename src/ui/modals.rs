//! Modal overlay renderers (Actions popover and text input modals).

use super::{UiRegions, UiState, compute_scroll_offset};
use crate::theme::Theme;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph};

pub(super) fn render_input_modal(
    frame: &mut Frame<'_>,
    area: Rect,
    t: &Theme,
    title: &str,
    hint: &str,
    input: &str,
) {
    let width = area.width.min(72);
    let height = 6u16
        .min(area.height.saturating_sub(2).max(1))
        .min(area.height);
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

pub(super) fn render_actions_modal(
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

    let title = match state.action_submenu_title {
        Some(sub) => format!(" ← {sub} "),
        None => " Actions ".to_string(),
    };
    let block = Block::default()
        .title(Span::styled(
            title,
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
            Constraint::Min(1),
        ])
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
            let is_group = act.is_group();
            let right_text = match (act.shortcut.is_empty(), is_group) {
                (false, true) => format!(" {} › ", act.shortcut),
                (false, false) => format!(" {} ", act.shortcut),
                (true, true) => " › ".to_string(),
                (true, false) => String::new(),
            };
            if !right_text.is_empty() {
                let used: usize = spans.iter().map(Span::width).sum();
                let sc_len = Span::raw(&right_text).width();
                if (chunks[2].width as usize) > used + sc_len {
                    let pad = (chunks[2].width as usize) - used - sc_len;
                    spans.push(Span::styled(" ".repeat(pad), Style::default().bg(bg)));
                    let color = if is_group && act.shortcut.is_empty() {
                        t.accent
                    } else {
                        t.mauve
                    };
                    spans.push(Span::styled(right_text, Style::default().bg(bg).fg(color)));
                }
            }
            ListItem::new(Line::from(spans)).style(Style::default().bg(bg))
        })
        .collect();

    frame.render_widget(List::new(rows), chunks[2]);
}

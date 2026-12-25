//! Main split-pane body renderer (item list + live preview).

use super::{PreviewSelection, UiRegions, UiState, compute_scroll_offset};
use crate::model::{ItemKind, LauncherItem, StatusTone};
use crate::theme::Theme;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};

pub(super) fn render_body(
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

fn render_list(frame: &mut Frame<'_>, area: Rect, state: &UiState<'_>, regions: &mut UiRegions) {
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

    let offset = compute_scroll_offset(
        state.selected,
        state.scroll_offset,
        height,
        state.visible.len(),
    );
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
    let icon_fg = item.icon_color.map_or_else(
        || tone_color(item.status_tone, t),
        |(r, g, b)| Color::Rgb(r, g, b),
    );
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

    append_highlighted_spans(
        &mut spans,
        &item.title,
        match_indices,
        title_style,
        hl_style,
    );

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
            spans.push(Span::styled(" ".repeat(pad), Style::default().bg(row_bg)));
            spans.push(Span::styled(
                format!(" {rt} "),
                Style::default().bg(row_bg).fg(t.mauve),
            ));
        }
    }

    ListItem::new(Line::from(spans)).style(Style::default().bg(row_bg))
}

fn render_preview(frame: &mut Frame<'_>, area: Rect, state: &UiState<'_>, regions: &mut UiRegions) {
    let t = state.theme;
    let title = if state.preview.title.is_empty() {
        " Preview ".to_string()
    } else {
        format!(" {} ", state.preview.title)
    };

    let block = Block::default()
        .title(Span::styled(
            title,
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(t.border))
        .style(Style::default().bg(t.panel_bg));

    let inner_width = area.width.saturating_sub(2).max(1);
    let inner_height = area.height.saturating_sub(2) as usize;
    let (scroll_y, max_scroll) = compute_preview_scroll(
        &state.preview.lines,
        inner_width,
        inner_height,
        state.preview.highlight_line,
        state.preview.tail_to_bottom,
        state.preview_scroll,
    );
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

    let inner = block.inner(area);
    let para = Paragraph::new(lines)
        .block(block)
        .style(Style::default().fg(t.text).bg(t.panel_bg))
        .scroll((scroll_y, 0))
        .wrap(Wrap { trim: false });

    frame.render_widget(para, area);

    regions.preview_inner_area = inner;
    let buf = frame.buffer_mut();
    regions.preview_rows.clear();
    for y in inner.y..inner.bottom() {
        let mut row_cells = Vec::with_capacity(inner.width as usize);
        for x in inner.x..inner.right() {
            if let Some(cell) = buf.cell((x, y)) {
                if cell.symbol().is_empty() {
                    row_cells.push(None);
                } else {
                    row_cells.push(Some(cell.symbol().to_string()));
                }
            } else {
                row_cells.push(None);
            }
        }
        regions.preview_rows.push(row_cells);
    }

    if let Some(sel) = state.preview_selection {
        let (start, end) = sel.normalized();
        if start != end && inner.width > 0 && inner.height > 0 {
            let max_x = inner.right().saturating_sub(1);
            for y in inner.y..inner.bottom() {
                if y < start.1 || y > end.1 {
                    continue;
                }
                let x_start = if y == start.1 {
                    start.0.max(inner.x)
                } else {
                    inner.x
                };
                let x_end = if y == end.1 { end.0.min(max_x) } else { max_x };
                for x in x_start..=x_end {
                    if let Some(cell) = buf.cell_mut((x, y)) {
                        cell.set_bg(t.accent).set_fg(t.panel_bg);
                    }
                }
            }
        }
    }
}

fn char_display_width(ch: char) -> usize {
    if ch.is_ascii() && !ch.is_ascii_control() {
        return 1;
    }
    let mut buf = [0_u8; 4];
    Span::raw(&*ch.encode_utf8(&mut buf)).width()
}

/// Count visual rows produced by `ratatui::widgets::Wrap { trim: false }` for a single line.
fn wrapped_line_rows(line: &Line<'_>, max_width: usize) -> usize {
    if max_width == 0 {
        return 1;
    }
    let mut rows = 1_usize;
    let mut col = 0_usize;
    let mut pending_ws = 0_usize;
    let mut word_w = 0_usize;
    let mut word_chars: Vec<usize> = Vec::new();
    let mut saw_any = false;

    let flush_word = |rows: &mut usize,
                      col: &mut usize,
                      pending_ws: &mut usize,
                      word_w: &mut usize,
                      word_chars: &mut Vec<usize>| {
        if *word_w == 0 {
            return;
        }
        if *col + *pending_ws + *word_w <= max_width {
            *col += *pending_ws + *word_w;
        } else {
            if *col > 0 {
                *rows += 1;
                *col = 0;
            }
            if *word_w <= max_width {
                *col = *word_w;
            } else {
                for &cw in word_chars.iter() {
                    if cw == 0 {
                        continue;
                    }
                    if *col > 0 && *col + cw > max_width {
                        *rows += 1;
                        *col = cw.min(max_width);
                    } else {
                        *col += cw;
                    }
                }
            }
        }
        *pending_ws = 0;
        *word_w = 0;
        word_chars.clear();
    };

    for span in &line.spans {
        for ch in span.content.chars() {
            saw_any = true;
            let cw = char_display_width(ch);
            if ch.is_whitespace() {
                flush_word(&mut rows, &mut col, &mut pending_ws, &mut word_w, &mut word_chars);
                if col == 0 {
                    // Preserve leading whitespace when `trim: false`.
                    if col + cw > max_width {
                        rows += 1;
                        col = cw.min(max_width);
                    } else {
                        col += cw;
                    }
                } else {
                    pending_ws += cw;
                    if col + pending_ws > max_width {
                        rows += 1;
                        col = 0;
                        pending_ws = 0;
                    }
                }
            } else {
                word_w += cw;
                word_chars.push(cw);
            }
        }
    }
    flush_word(&mut rows, &mut col, &mut pending_ws, &mut word_w, &mut word_chars);
    if saw_any { rows } else { 1 }
}

fn compute_preview_scroll(
    lines: &[Line<'static>],
    inner_width: u16,
    inner_height: usize,
    highlight_line: Option<usize>,
    tail_to_bottom: bool,
    explicit_scroll: Option<u16>,
) -> (u16, u16) {
    let width = inner_width.max(1) as usize;
    let mut visual_rows: usize = 0;
    let mut highlight_visual_row: Option<usize> = None;
    for (idx, line) in lines.iter().enumerate() {
        if highlight_line == Some(idx) {
            highlight_visual_row = Some(visual_rows);
        }
        visual_rows += wrapped_line_rows(line, width);
    }
    let max_scroll = visual_rows
        .saturating_sub(inner_height)
        .min(u16::MAX as usize) as u16;
    let scroll_y = match explicit_scroll {
        Some(s) => s.min(max_scroll),
        None if tail_to_bottom && inner_height > 0 => max_scroll,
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
    (scroll_y, max_scroll)
}

/// Extract selected text from the rendered preview cell grid.
#[must_use]
pub fn extract_preview_selection(
    rows: &[Vec<Option<String>>],
    inner: Rect,
    sel: PreviewSelection,
) -> String {
    let (start, end) = sel.normalized();
    if start == end || rows.is_empty() || inner.width == 0 || inner.height == 0 {
        return String::new();
    }
    let start_row = start.1.saturating_sub(inner.y) as usize;
    let end_row = (end.1.saturating_sub(inner.y) as usize).min(rows.len().saturating_sub(1));
    if start_row >= rows.len() {
        return String::new();
    }

    let mut out_lines = Vec::with_capacity(end_row - start_row + 1);
    for (r_idx, row_cells) in rows.iter().enumerate().take(end_row + 1).skip(start_row) {
        if row_cells.is_empty() {
            out_lines.push(String::new());
            continue;
        }
        let max_col = row_cells.len().saturating_sub(1);
        let col_start = if r_idx == start_row {
            (start.0.saturating_sub(inner.x) as usize).min(max_col)
        } else {
            0
        };
        let col_end = if r_idx == end_row {
            (end.0.saturating_sub(inner.x) as usize).min(max_col)
        } else {
            max_col
        };
        if col_start > col_end {
            out_lines.push(String::new());
            continue;
        }
        let mut line = String::new();
        for sym in row_cells[col_start..=col_end].iter().flatten() {
            line.push_str(sym);
        }
        out_lines.push(line.trim_end().to_string());
    }
    out_lines.join("\n")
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
            spans.push(Span::styled(
                slice,
                if current_hl { highlight } else { normal },
            ));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn row_from_str(s: &str, width: usize) -> Vec<Option<String>> {
        let mut out: Vec<Option<String>> = s.chars().map(|c| Some(c.to_string())).collect();
        while out.len() < width {
            out.push(Some(" ".to_string()));
        }
        out
    }

    #[test]
    fn extract_preview_selection_single_and_multiline() {
        let inner = Rect::new(10, 5, 20, 3);
        let rows = vec![
            row_from_str("hello world", 20),
            row_from_str("second line", 20),
            row_from_str("third line", 20),
        ];

        // Single-line forward selection: "world"
        let sel = PreviewSelection {
            anchor: (16, 5),
            head: (20, 5),
            active: false,
        };
        assert_eq!(extract_preview_selection(&rows, inner, sel), "world");

        // Backward (right-to-left, bottom-to-top) multi-line selection
        let sel_rev = PreviewSelection {
            anchor: (15, 6),
            head: (16, 5),
            active: false,
        };
        assert_eq!(
            extract_preview_selection(&rows, inner, sel_rev),
            "world\nsecond"
        );

        // Click without drag returns empty
        let click = PreviewSelection {
            anchor: (12, 5),
            head: (12, 5),
            active: false,
        };
        assert_eq!(extract_preview_selection(&rows, inner, click), "");
    }

    #[test]
    fn compute_preview_scroll_matches_word_wrapping() {
        // Width 10, "abcd efghijklmno" has len 16:
        // char-width div_ceil(16, 10) gives 2 rows, whereas word wrap puts:
        // row 1: "abcd " (5), row 2: "efghijklmn" (10), row 3: "o" (1) => 3 rows.
        let lines = vec![
            Line::from("abcd efghijklmno"),
            Line::from("abcd efghijklmno"),
            Line::from("TARGET"),
            Line::from("tail"),
        ];
        // Under word wrap: line 0 = 3 rows, line 1 = 3 rows, line 2 = 1 row, line 3 = 1 row => 8 rows total.
        // Under ceil(w/10): 2 + 2 + 1 + 1 = 6 rows total.
        let (scroll_hl, max_scroll) = compute_preview_scroll(&lines, 10, 4, Some(2), false, None);
        assert_eq!(max_scroll, 4); // 8 - 4
        // highlight_visual_row = 6, centered = 6 - 2 = 4.
        assert_eq!(scroll_hl, 4);

        // tail_to_bottom uses exact word-wrap max_scroll.
        let (scroll_tail, max_scroll_tail) =
            compute_preview_scroll(&lines, 10, 4, None, true, None);
        assert_eq!(max_scroll_tail, 4);
        assert_eq!(scroll_tail, 4);

        // Explicit scroll is clamped to word-wrap max_scroll.
        let (scroll_clamped, _) = compute_preview_scroll(&lines, 10, 4, None, false, Some(99));
        assert_eq!(scroll_clamped, 4);
    }
}

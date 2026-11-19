//! ANSI SGR escape sequence parser converting styled terminal text into `ratatui` Lines.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// Parse a single line containing ANSI SGR sequences into a styled `ratatui::text::Line`.
#[cfg(test)]
#[must_use]
pub fn parse_ansi_line(input: &str) -> Line<'static> {
    let mut style = Style::default();
    parse_ansi_line_with_style(input, &mut style)
}

fn parse_ansi_line_with_style(input: &str, style: &mut Style) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut buf = String::new();

    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    let _ = chars.next();
                    let mut seq = String::new();
                    let mut final_ch = None;
                    for nc in chars.by_ref() {
                        if ('@'..='~').contains(&nc) {
                            final_ch = Some(nc);
                            break;
                        }
                        seq.push(nc);
                    }
                    if final_ch == Some('m') {
                        if !buf.is_empty() {
                            spans.push(Span::styled(std::mem::take(&mut buf), *style));
                        }
                        apply_sgr(&seq, style);
                    }
                }
                Some(']' | 'P' | '_' | '^' | 'X') => {
                    // OSC / DCS / APC / PM / SOS: skip until BEL (\x07) or ST (\x1b\\)
                    let _ = chars.next();
                    while let Some(nc) = chars.next() {
                        if nc == '\x07' {
                            break;
                        }
                        if nc == '\x1b' && chars.peek() == Some(&'\\') {
                            let _ = chars.next();
                            break;
                        }
                    }
                }
                Some('(' | ')' | '*' | '+' | '#' | ' ') => {
                    // 3-byte ESC sequence (e.g. \x1b(B charset designation)
                    let _ = chars.next();
                    let _ = chars.next();
                }
                Some(_) => {
                    // 2-byte ESC sequence (e.g. \x1b=, \x1bM)
                    let _ = chars.next();
                }
                None => {}
            }
            continue;
        }
        if c == '\r' {
            continue;
        }
        if c == '\t' {
            buf.push_str("    ");
        } else if c >= ' ' {
            buf.push(c);
        }
    }

    if !buf.is_empty() {
        spans.push(Span::styled(buf, *style));
    }

    Line::from(spans)
}

/// Parse multi-line ANSI text into `Vec<Line<'static>>`, preserving active SGR state across lines.
#[must_use]
pub fn parse_ansi_lines(input: &str) -> Vec<Line<'static>> {
    let mut style = Style::default();
    input
        .lines()
        .map(|line| parse_ansi_line_with_style(line, &mut style))
        .collect()
}

fn apply_sgr(seq: &str, style: &mut Style) {
    if seq.is_empty() {
        *style = Style::default();
        return;
    }

    let raw_parts: Vec<&str> = seq.split(';').collect();
    let mut i = 0;
    while i < raw_parts.len() {
        let part = raw_parts[i];
        if part.contains(':') {
            apply_colon_sgr(part, style);
            i += 1;
            continue;
        }
        let code = if part.is_empty() {
            0
        } else if let Ok(n) = part.parse::<u16>() {
            n
        } else {
            i += 1;
            continue;
        };

        match code {
            0 => *style = Style::default(),
            1 => *style = style.add_modifier(Modifier::BOLD),
            2 => *style = style.add_modifier(Modifier::DIM),
            3 => *style = style.add_modifier(Modifier::ITALIC),
            4 => *style = style.add_modifier(Modifier::UNDERLINED),
            7 => *style = style.add_modifier(Modifier::REVERSED),
            22 => *style = style.remove_modifier(Modifier::BOLD | Modifier::DIM),
            23 => *style = style.remove_modifier(Modifier::ITALIC),
            24 => *style = style.remove_modifier(Modifier::UNDERLINED),
            27 => *style = style.remove_modifier(Modifier::REVERSED),
            30..=37 => *style = style.fg(Color::Indexed((code - 30) as u8)),
            38 => {
                if let Some((color, consumed)) = parse_extended_color_strs(&raw_parts[i + 1..]) {
                    *style = style.fg(color);
                    i += consumed;
                } else {
                    break;
                }
            }
            39 => *style = style.fg(Color::Reset),
            40..=47 => *style = style.bg(Color::Indexed((code - 40) as u8)),
            48 => {
                if let Some((color, consumed)) = parse_extended_color_strs(&raw_parts[i + 1..]) {
                    *style = style.bg(color);
                    i += consumed;
                } else {
                    break;
                }
            }
            49 => *style = style.bg(Color::Reset),
            90..=97 => *style = style.fg(Color::Indexed((code - 90 + 8) as u8)),
            100..=107 => *style = style.bg(Color::Indexed((code - 100 + 8) as u8)),
            _ => {}
        }
        i += 1;
    }
}

fn apply_colon_sgr(part: &str, style: &mut Style) {
    let subs: Vec<Option<u16>> = part.split(':').map(|s| s.parse::<u16>().ok()).collect();
    match subs.first().copied().flatten() {
        Some(4) => {
            if matches!(subs.get(1).copied().flatten(), Some(0)) {
                *style = style.remove_modifier(Modifier::UNDERLINED);
            } else {
                *style = style.add_modifier(Modifier::UNDERLINED);
            }
        }
        Some(code @ (38 | 48)) => {
            let color = match subs.get(1).copied().flatten() {
                Some(5) => subs
                    .get(2)
                    .copied()
                    .flatten()
                    .map(|idx| Color::Indexed(idx as u8)),
                Some(2) => {
                    // ITU T.416 allows `38:2:cs:R:G:B` (len >= 6) or shorthand `38:2:R:G:B` (len == 5)
                    let (r, g, b) = if subs.len() >= 6 {
                        (
                            subs.get(3).copied().flatten(),
                            subs.get(4).copied().flatten(),
                            subs.get(5).copied().flatten(),
                        )
                    } else {
                        (
                            subs.get(2).copied().flatten(),
                            subs.get(3).copied().flatten(),
                            subs.get(4).copied().flatten(),
                        )
                    };
                    match (r, g, b) {
                        (Some(r), Some(g), Some(b)) => Some(Color::Rgb(r as u8, g as u8, b as u8)),
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(c) = color {
                if code == 38 {
                    *style = style.fg(c);
                } else {
                    *style = style.bg(c);
                }
            }
        }
        _ => {}
    }
}

fn parse_extended_color_strs(rest: &[&str]) -> Option<(Color, usize)> {
    match rest.first().and_then(|s| s.parse::<u16>().ok()) {
        Some(5) => rest
            .get(1)
            .and_then(|s| s.parse::<u16>().ok())
            .map(|idx| (Color::Indexed(idx as u8), 2)),
        Some(2) if rest.len() >= 4 => {
            let r = rest[1].parse::<u16>().ok()?;
            let g = rest[2].parse::<u16>().ok()?;
            let b = rest[3].parse::<u16>().ok()?;
            Some((Color::Rgb(r as u8, g as u8, b as u8), 4))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sgr_colors_and_reset() {
        let line = parse_ansi_line("\x1b[1;38;5;2m24k\x1b[0m plain");
        assert_eq!(line.spans.len(), 2);
        assert_eq!(line.spans[0].content, "24k");
        assert_eq!(line.spans[0].style.fg, Some(Color::Indexed(2)));
        assert!(line.spans[0].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(line.spans[1].content, " plain");
    }

    #[test]
    fn parses_truecolor_rgb() {
        let line = parse_ansi_line("\x1b[38;2;9;105;218mblue\x1b[0m");
        assert_eq!(line.spans[0].style.fg, Some(Color::Rgb(9, 105, 218)));
    }

    #[test]
    fn preserves_style_across_lines_and_handles_colon_sgr_and_esc() {
        let lines = parse_ansi_lines("\x1b[38:2::10:20:30mfirst\nsecond\x1b[0m\n\x1b(Bclean\tok");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].spans[0].style.fg, Some(Color::Rgb(10, 20, 30)));
        assert_eq!(lines[1].spans[0].style.fg, Some(Color::Rgb(10, 20, 30)));
        assert_eq!(lines[2].spans[0].content, "clean    ok");
    }
}

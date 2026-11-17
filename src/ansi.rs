//! ANSI SGR escape sequence parser converting styled terminal text into `ratatui` Lines.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// Parse a single line containing ANSI SGR sequences into a styled `ratatui::text::Line`.
#[must_use]
pub fn parse_ansi_line(input: &str) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut style = Style::default();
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
                            spans.push(Span::styled(std::mem::take(&mut buf), style));
                        }
                        apply_sgr(&seq, &mut style);
                    }
                }
                Some(']') => {
                    // OSC sequence: skip until BEL (\x07) or ST (\x1b\\)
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
                _ => {}
            }
            continue;
        }
        if c == '\r' {
            continue;
        }
        if c >= ' ' || c == '\t' {
            buf.push(c);
        }
    }

    if !buf.is_empty() {
        spans.push(Span::styled(buf, style));
    }

    Line::from(spans)
}

/// Parse multi-line ANSI text into `Vec<Line<'static>>`.
#[must_use]
pub fn parse_ansi_lines(input: &str) -> Vec<Line<'static>> {
    input.lines().map(parse_ansi_line).collect()
}

fn apply_sgr(seq: &str, style: &mut Style) {
    if seq.is_empty() {
        *style = Style::default();
        return;
    }

    let params: Vec<u16> = seq
        .split(';')
        .map(|s| s.parse::<u16>().unwrap_or(0))
        .collect();

    let mut i = 0;
    while i < params.len() {
        match params[i] {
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
            30..=37 => *style = style.fg(Color::Indexed((params[i] - 30) as u8)),
            38 => {
                if let Some((color, consumed)) = parse_extended_color(&params[i + 1..]) {
                    *style = style.fg(color);
                    i += consumed;
                }
            }
            39 => *style = style.fg(Color::Reset),
            40..=47 => *style = style.bg(Color::Indexed((params[i] - 40) as u8)),
            48 => {
                if let Some((color, consumed)) = parse_extended_color(&params[i + 1..]) {
                    *style = style.bg(color);
                    i += consumed;
                }
            }
            49 => *style = style.bg(Color::Reset),
            90..=97 => *style = style.fg(Color::Indexed((params[i] - 90 + 8) as u8)),
            100..=107 => *style = style.bg(Color::Indexed((params[i] - 100 + 8) as u8)),
            _ => {}
        }
        i += 1;
    }
}

fn parse_extended_color(rest: &[u16]) -> Option<(Color, usize)> {
    match rest.first().copied() {
        Some(5) => rest
            .get(1)
            .map(|&idx| (Color::Indexed(idx as u8), 2)),
        Some(2) if rest.len() >= 4 => {
            Some((Color::Rgb(rest[1] as u8, rest[2] as u8, rest[3] as u8), 4))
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
}

use std::ops::Range;

use ratatui::style::Style;
use ratatui::text::{Line, Span};

/// Ajuste por palabras a `width` columnas; una palabra más larga que la línea se corta.
pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out: Vec<String> = vec![];
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut chars: Vec<char> = word.chars().collect();
        let used = line.chars().count();
        if used > 0 && used + 1 + chars.len() <= width {
            line.push(' ');
            line.extend(chars);
            continue;
        }
        if used > 0 {
            out.push(std::mem::take(&mut line));
        }
        while chars.len() > width {
            out.push(chars.drain(..width).collect());
        }
        line = chars.into_iter().collect();
    }
    out.push(line);
    out
}

/// Corta en trozos de `width` caracteres sin tocar los espacios (para el visor de archivos).
pub(super) fn chunks(text: &str, width: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars.chunks(width.max(1)).map(|c| c.iter().collect()).collect()
}

pub(super) fn wrap_code(text: &str, width: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    breaks(&chars, width).into_iter().map(|(pad, r)| " ".repeat(pad) + &chars[r].iter().collect::<String>()).collect()
}

pub(super) fn wrap_line(line: &Line, width: usize) -> Vec<Line<'static>> {
    let cells: Vec<(char, Style)> =
        line.spans.iter().flat_map(|s| s.content.chars().map(move |c| (c, line.style.patch(s.style)))).collect();
    let chars: Vec<char> = cells.iter().map(|&(c, _)| c).collect();
    breaks(&chars, width)
        .into_iter()
        .map(|(pad, r)| {
            let mut spans = vec![Span::raw(" ".repeat(pad))];
            for chunk in cells[r].chunk_by(|a, b| a.1 == b.1) {
                spans.push(Span::styled(chunk.iter().map(|&(c, _)| c).collect::<String>(), chunk[0].1));
            }
            Line::from(spans)
        })
        .collect()
}

fn breaks(chars: &[char], width: usize) -> Vec<(usize, Range<usize>)> {
    let width = width.max(1);
    let indent = chars.iter().position(|c| c.is_alphanumeric()).unwrap_or(0).min(width / 2);
    let mut out = vec![];
    let mut start = 0;
    let mut room = width;
    let mut min_break = indent;
    let mut pad = 0;
    while chars.len() - start > room {
        let take = chars[start..=start + room].iter().rposition(|&c| c == ' ').filter(|&p| p > min_break).unwrap_or(room);
        let end = chars[start..start + take].iter().rposition(|c| !c.is_whitespace()).map_or(start, |p| start + p + 1);
        out.push((pad, start..end));
        start += take;
        while chars.get(start) == Some(&' ') {
            start += 1;
        }
        room = width - indent;
        min_break = 0;
        pad = indent;
    }
    if out.is_empty() || start < chars.len() {
        out.push((pad, start..chars.len()));
    }
    out
}

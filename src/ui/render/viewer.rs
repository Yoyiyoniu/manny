use std::borrow::Cow;
use std::fs;
use std::path::Path;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use tui_markdown::{Options, from_str_with_options};

use super::super::text::{wrap_code, wrap_line};
use super::super::theme::{BOLD, BORDER, CODE_FENCE, FG_FAINT, MUTED, MarkdownStyle, OVERLAY, RED, TEXT};
use super::super::{App, ViewerKey};

const BOX_SIDES: [&str; 2] = ["│ ", " │"];
const CODE_SIDES: [&str; 2] = [" ", " "];
const UNLABELED_SHELL: &str = ".bash_profile";
const FENCE_ALIASES: &[(&str, &str)] = &[
    ("typescript", "javascript"),
    ("ts", "javascript"),
    ("tsx", "javascript"),
    ("jsx", "javascript"),
    ("mts", "javascript"),
    ("cts", "javascript"),
    ("jsonc", "json"),
    ("json5", "json"),
];

impl App {
    /// Visor tipo blob de GitHub: markdown renderizado, o con `r` el archivo crudo con números de línea.
    pub(super) fn viewer(&self, file: &Path, w: usize) -> Vec<Line<'static>> {
        let key = ViewerKey {
            file: file.to_path_buf(),
            width: w,
            raw: self.raw_markdown,
            modified: fs::metadata(file).and_then(|m| Ok((m.modified()?, m.len()))).ok(),
        };
        if let Some((cached, lines)) = self.viewer_cache.borrow().as_ref()
            && *cached == key
        {
            return lines.clone();
        }
        let lines = self.render_viewer(file, w);
        *self.viewer_cache.borrow_mut() = Some((key, lines.clone()));
        lines
    }

    fn render_viewer(&self, file: &Path, w: usize) -> Vec<Line<'static>> {
        let border = Style::new().fg(BORDER);
        let text = match fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) => return vec![Line::styled(format!("{}: {e}", self.path_text(file)), Style::new().fg(RED))],
        };
        let lines: Vec<&str> = text.lines().collect();
        let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let title = format!(" {name} · {} lines ", lines.len());
        // "╭─" y "╮" ocupan 3 columnas fuera del título.
        let fill = w.saturating_sub(title.chars().count() + 3);
        let mut out = vec![Line::from(vec![
            Span::styled("╭─", border),
            Span::styled(title, BOLD),
            Span::styled(format!("{}╮", "─".repeat(fill)), border),
        ])];
        if !self.raw_markdown && file.extension().is_some_and(|e| e == "md") {
            out.extend(markdown_body(&text, w));
        } else {
            out.extend(raw_body(&lines, w));
        }
        out.push(Line::styled(format!("╰{}╯", "─".repeat(w.saturating_sub(2))), border));
        out
    }
}

fn markdown_body(text: &str, w: usize) -> Vec<Line<'static>> {
    let text_w = w.saturating_sub(4).max(1);
    let code_w = text_w.saturating_sub(2).max(1);
    let card = Style::new().fg(BORDER).bg(OVERLAY);
    let options = Options::new(MarkdownStyle).table_width(u16::try_from(text_w).unwrap_or(u16::MAX));
    let text = known_fences(text);
    let mut body = vec![];
    let mut in_code = false;
    for line in from_str_with_options(&text, &options).lines {
        if line.spans.iter().any(|s| s.content.contains(CODE_FENCE)) {
            let line_text = line.to_string();
            let lang = line_text.split_once(CODE_FENCE).map_or("", |(_, lang)| lang);
            body.push(if in_code { card_bottom(text_w, card) } else { card_top(lang, text_w, card) });
            in_code = !in_code;
        } else if in_code {
            body.extend(wrap_line(&line, code_w).into_iter().map(|l| framed(l, text_w, card, CODE_SIDES)));
        } else {
            body.extend(wrap_line(&line, text_w));
        }
    }
    body.into_iter().map(|l| framed(l, w, Style::new().fg(BORDER), BOX_SIDES)).collect()
}

fn framed(line: Line<'static>, w: usize, style: Style, [left, right]: [&'static str; 2]) -> Line<'static> {
    let fill = style.bg.map_or(Style::new(), |bg| Style::new().bg(bg));
    let pad = w.saturating_sub(line.width() + left.chars().count() + right.chars().count());
    let mut spans = vec![Span::styled(left, style)];
    spans.extend(line.spans.into_iter().map(|s| {
        let style = fill.patch(s.style);
        s.style(style)
    }));
    spans.push(Span::styled(" ".repeat(pad), fill));
    spans.push(Span::styled(right, style));
    Line::from(spans)
}

fn card_top(lang: &str, w: usize, card: Style) -> Line<'static> {
    let label = if lang.is_empty() || lang == UNLABELED_SHELL { String::new() } else { format!(" {lang} ") };
    let fill = w.saturating_sub(label.chars().count() + 3);
    Line::from(vec![Span::styled("╭─", card), Span::styled(label, MUTED.bg(OVERLAY)), Span::styled(format!("{}╮", "─".repeat(fill)), card)])
}

fn card_bottom(w: usize, card: Style) -> Line<'static> {
    Line::from(Span::styled(format!("╰{}╯", "─".repeat(w.saturating_sub(2))), card))
}

fn raw_body(lines: &[&str], w: usize) -> Vec<Line<'static>> {
    let border = Style::new().fg(BORDER);
    let mut out = vec![];
    let gutter = lines.len().to_string().len();
    // El texto ocupa lo que dejan "│ ", el número, "  " y " │".
    let text_w = w.saturating_sub(gutter + 6).max(1);
    // Frontmatter YAML: el bloque entre dos `---` de la primera línea se atenúa.
    let mut in_frontmatter = lines.first().is_some_and(|l| l.trim_end() == "---");
    for (i, l) in lines.iter().enumerate() {
        let style = if in_frontmatter { MUTED } else { TEXT };
        if i > 0 && in_frontmatter && l.trim_end() == "---" {
            in_frontmatter = false;
        }
        for (n, part) in wrap_code(l, text_w).into_iter().enumerate() {
            let num = if n == 0 { format!("{:>gutter$}", i + 1) } else { " ".repeat(gutter) };
            let pad = text_w.saturating_sub(part.chars().count());
            out.push(Line::from(vec![
                Span::styled("│ ", border),
                Span::styled(num, Style::new().fg(FG_FAINT)),
                Span::raw("  "),
                Span::styled(part, style),
                Span::raw(" ".repeat(pad)),
                Span::styled(" │", border),
            ]));
        }
    }
    out
}

fn known_fences(text: &str) -> String {
    let mut open: Option<(char, usize)> = None;
    text.split_inclusive('\n')
        .map(|line| {
            let body = line.trim_start();
            let mark = body.chars().next().filter(|c| matches!(c, '`' | '~'));
            let run = mark.map_or(0, |m| body.chars().take_while(|&c| c == m).count());
            let rest = body[run..].trim();
            match (open, mark) {
                (Some((c, n)), Some(m)) if m == c && run >= n && rest.is_empty() => {
                    open = None;
                    Cow::Borrowed(line)
                }
                (None, Some(m)) if run >= 3 && !(m == '`' && rest.contains('`')) => {
                    open = Some((m, run));
                    let lang = rest.split_whitespace().next().unwrap_or_default();
                    match FENCE_ALIASES.iter().find(|(from, _)| from.eq_ignore_ascii_case(lang)) {
                        Some((_, to)) => Cow::Owned(line.replacen(lang, to, 1)),
                        None if lang.is_empty() => {
                            let content = line.trim_end();
                            Cow::Owned(format!("{content}{UNLABELED_SHELL}{}", &line[content.len()..]))
                        }
                        None => Cow::Borrowed(line),
                    }
                }
                _ => Cow::Borrowed(line),
            }
        })
        .collect()
}

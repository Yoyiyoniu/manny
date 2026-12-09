use std::fs;
use std::path::Path;

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::super::App;
use super::super::text::wrap_code;
use super::super::theme::{BOLD, BORDER, FG_FAINT, MUTED, RED, TEXT};

impl App {
    /// Visor tipo blob de GitHub: cabecera con nombre y líneas, números de línea y frontmatter atenuado.
    pub(super) fn viewer(&self, file: &Path, w: usize) -> Vec<Line<'static>> {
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
        out.push(Line::styled(format!("╰{}╯", "─".repeat(w.saturating_sub(2))), border));
        out
    }
}

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;
use tui_markdown::StyleSheet;

use crate::agents::Registry;
use crate::model::Agent;

// Paleta GitHub Dark (Primer). Las superficies son neutras; el color va en estado y foco.
pub(super) const CANVAS: Color = Color::Rgb(13, 17, 23); // #0d1117
pub(super) const OVERLAY: Color = Color::Rgb(22, 27, 34); // #161b22 diálogos
pub(super) const RAISED: Color = Color::Rgb(33, 38, 45); // #21262d teclas, etiquetas, selección
pub(super) const BORDER: Color = Color::Rgb(48, 54, 61); // #30363d
pub(super) const FG: Color = Color::Rgb(230, 237, 243); // #e6edf3
pub(super) const FG_MUTED: Color = Color::Rgb(145, 152, 161); // #9198a1
pub(super) const FG_FAINT: Color = Color::Rgb(110, 118, 129); // #6e7681
pub(super) const ACCENT: Color = Color::Rgb(47, 129, 247); // #2f81f7 foco, selección, enlaces
pub(super) const GREEN: Color = Color::Rgb(63, 185, 80); // #3fb950
pub(super) const GREEN_BG: Color = Color::Rgb(35, 134, 54); // #238636
pub(super) const RED: Color = Color::Rgb(248, 81, 73); // #f85149
pub(super) const RED_BG: Color = Color::Rgb(218, 54, 51); // #da3633
pub(super) const YELLOW: Color = Color::Rgb(210, 153, 34); // #d29922
pub(super) const WHITE: Color = Color::Rgb(255, 255, 255);

pub(super) fn agent_color(registry: &Registry, agent: Agent) -> Color {
    registry.color(agent).and_then(hex_color).unwrap_or(WHITE)
}

fn hex_color(text: &str) -> Option<Color> {
    let hex = text.trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some(Color::Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

pub(super) const MUTED: Style = Style::new().fg(FG_MUTED);
pub(super) const DIMMED: Style = Style::new().fg(FG_FAINT).add_modifier(Modifier::DIM);
pub(super) const BOLD: Style = Style::new().fg(FG).add_modifier(Modifier::BOLD);
pub(super) const TEXT: Style = Style::new().fg(FG);
/// Ancho de la columna de claves en el detalle.
pub(super) const KEY_W: usize = 13;
pub(super) const CODE_FENCE: &str = "\u{E000}";

#[derive(Clone)]
pub(super) struct MarkdownStyle;

impl StyleSheet for MarkdownStyle {
    fn heading(&self, level: u8) -> Style {
        match level {
            1 => BOLD.fg(ACCENT).add_modifier(Modifier::UNDERLINED),
            2 => BOLD.fg(ACCENT),
            _ => BOLD,
        }
    }

    fn heading_marker(&self, _level: u8) -> &str {
        ""
    }

    fn code_block_fence(&self) -> &str {
        CODE_FENCE
    }

    fn code(&self) -> Style {
        TEXT.bg(RAISED)
    }

    fn link(&self) -> Style {
        Style::new().fg(ACCENT).add_modifier(Modifier::UNDERLINED)
    }

    fn blockquote(&self) -> Style {
        MUTED
    }

    fn metadata_block(&self) -> Style {
        MUTED
    }

    fn table_header(&self) -> Style {
        BOLD
    }

    fn table_cell(&self) -> Style {
        TEXT
    }

    fn table_border(&self) -> Style {
        Style::new().fg(BORDER)
    }

    fn list_marker(&self) -> Style {
        Style::new().fg(ACCENT)
    }
}

/// Texto con relleno de un espacio a cada lado sobre un fondo: contadores, etiquetas y teclas.
pub(super) fn pill(text: impl std::fmt::Display, bg: Color, fg: Color) -> Span<'static> {
    Span::styled(format!(" {text} "), Style::new().bg(bg).fg(fg))
}

pub(super) fn counter(n: usize) -> Span<'static> {
    pill(n, BORDER, FG)
}

pub(super) fn key(k: &str) -> Span<'static> {
    pill(k, RAISED, FG)
}

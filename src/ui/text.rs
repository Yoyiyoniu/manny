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
    let width = width.max(1);
    let chars: Vec<char> = text.chars().collect();
    let indent = chars.iter().position(|c| c.is_alphanumeric()).unwrap_or(0).min(width / 2);
    let mut out = vec![];
    let mut rest = &chars[..];
    let mut room = width;
    let mut min_break = indent;
    let mut pad = String::new();
    while rest.len() > room {
        let take = rest[..=room].iter().rposition(|&c| c == ' ').filter(|&p| p > min_break).unwrap_or(room);
        out.push(pad.clone() + rest[..take].iter().collect::<String>().trim_end());
        rest = &rest[take..];
        while rest.first() == Some(&' ') {
            rest = &rest[1..];
        }
        room = width - indent;
        min_break = 0;
        pad = " ".repeat(indent);
    }
    if out.is_empty() || !rest.is_empty() {
        out.push(pad + &rest.iter().collect::<String>());
    }
    out
}

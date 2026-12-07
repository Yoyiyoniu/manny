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

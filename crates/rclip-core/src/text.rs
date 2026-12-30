//! Utilidades de texto: conversión a texto plano ("pegar sin formato").

/// Convierte contenido posiblemente enriquecido (HTML pegado desde
/// navegadores/ofimáticas) a texto plano legible:
/// - Elimina etiquetas HTML (`<b>`, `<div>`, `<br>`, etc.).
/// - Decodifica las entidades HTML más comunes.
/// - Convierte `<br>`/`</p>`/`</div>`/`</li>` en saltos de línea antes de
///   quitar las etiquetas (no perder la estructura de párrafos).
/// - Si el texto no contiene marcado HTML, se devuelve recortado de
///   espacios al final sin tocar el contenido (código incluido).
pub fn to_plain_text(text: &str) -> String {
    if !looks_like_html(text) {
        // Sin etiquetas pero puede tener entidades (`&amp;`, `&nbsp;`).
        return decode_entities(text.trim_end());
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_tag = false;
    while let Some(c) = chars.next() {
        match c {
            '<' => {
                // ¿Es una etiqueta real? `<` seguido de letra, '/', '!', '?'
                if matches!(
                    chars.peek(),
                    Some('a'..='z') | Some('A'..='Z') | Some('/') | Some('!') | Some('?')
                ) {
                    in_tag = true;
                    // Saltos de línea semánticos antes de descartar la etiqueta.
                    let mut tag = String::from("<");
                    while let Some(&n) = chars.peek() {
                        if n == '>' {
                            chars.next();
                            break;
                        }
                        tag.push(n);
                        chars.next();
                    }
                    let t = tag.to_ascii_lowercase();
                    if t.starts_with("<br")
                        || t.starts_with("</p")
                        || t.starts_with("</div")
                        || t.starts_with("</li")
                        || t.starts_with("</tr")
                        || t.starts_with("</h")
                    {
                        out.push('\n');
                    }
                } else {
                    out.push(c);
                }
            }
            _ => out.push(c),
        }
        let _ = in_tag;
    }
    decode_entities(&out)
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Heurística barata: ¿el texto parece contener marcado HTML?
fn looks_like_html(text: &str) -> bool {
    // Busca `<tag ...>` o `</tag>` o `<!--`; evita falsos positivos de
    // comparaciones en código (`a < b > c` no forma `<b>` seguido de attrs).
    let bytes = text.as_bytes();
    for i in 0..bytes.len().saturating_sub(2) {
        if bytes[i] == b'<'
            && (bytes[i + 1].is_ascii_alphabetic()
                || bytes[i + 1] == b'/'
                || (i + 3 < bytes.len() && &bytes[i..i + 4] == b"<!--"))
        {
            // Debe existir un '>' de cierre razonablemente cerca.
            if text[i..].find('>').map(|d| d < 512).unwrap_or(false) {
                return true;
            }
        }
    }
    false
}

/// Decodifica entidades HTML numéricas y las nombradas más comunes.
fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        if let Some(end) = after.find(';') {
            if end <= 10 {
                let ent = &after[1..end];
                let decoded = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" | "#39" => Some('\''),
                    "nbsp" => Some(' '),
                    _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                        u32::from_str_radix(&ent[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                    }
                    _ if ent.starts_with('#') => {
                        ent[1..].parse::<u32>().ok().and_then(char::from_u32)
                    }
                    _ => None,
                };
                if let Some(ch) = decoded {
                    out.push(ch);
                    rest = &after[end + 1..];
                    continue;
                }
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::to_plain_text;

    #[test]
    fn plain_text_unchanged() {
        let code = "fn main() {\n    println!(\"hi\");\n}\n";
        assert_eq!(to_plain_text(code), code.trim_end());
    }

    #[test]
    fn strips_html_tags() {
        let html = "<p>Hola <b>mundo</b></p><div>línea2</div>";
        assert_eq!(to_plain_text(html), "Hola mundo\nlínea2");
    }

    #[test]
    fn br_becomes_newline() {
        assert_eq!(to_plain_text("a<br>b<br/>c"), "a\nb\nc");
    }

    #[test]
    fn decodes_entities() {
        assert_eq!(to_plain_text("a &amp; b &lt;tag&gt;"), "a & b <tag>");
        assert_eq!(to_plain_text("x&nbsp;y"), "x y");
    }

    #[test]
    fn comparison_not_html() {
        // `a < b > c` no es HTML: no hay `<letra...>`.
        assert_eq!(
            to_plain_text("if a < b && c > d { ok }"),
            "if a < b && c > d { ok }"
        );
    }
}

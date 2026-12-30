//! Clasificación heurística ligera de contenido de texto (FR-006).
//! Se calcula en lectura — nunca se persiste en SQLite.
//! Falsos positivos aceptables; nunca oculta el ítem de "Todo".

/// Tipo de contenido derivado de `text_content` (solo ítems `item_type=Text`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    /// Texto plano genérico.
    Text,
    /// Probable código/comandos (multi-línea con densidad de símbolos o keywords).
    Code,
    /// Probable URL/enlace (una línea con patrón de URL).
    Url,
}

/// Clasifica `text` como Url > Code > Text (orden de prioridad).
pub fn classify(text: &str) -> ContentKind {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return ContentKind::Text;
    }
    if looks_like_url(trimmed) {
        return ContentKind::Url;
    }
    if looks_like_code(trimmed) {
        return ContentKind::Code;
    }
    ContentKind::Text
}

/// ¿La línea parece una URL? Sin espacios, con esquema o TLD conocido.
fn looks_like_url(s: &str) -> bool {
    // Una sola línea (las URLs no llevan saltos).
    if s.contains('\n') {
        return false;
    }
    let lower = s.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
        return true;
    }
    // Patrón dominio.tld/path — sin espacios, TLD alfabético ≥2.
    let host = lower.split(['/', '?', '#']).next().unwrap_or("");
    let mut parts = host.rsplitn(2, '.');
    let (Some(tld), Some(domain)) = (parts.next(), parts.next()) else {
        return false;
    };
    !domain.is_empty()
        && tld.len() >= 2
        && tld.len() <= 10
        && tld.chars().all(|c| c.is_ascii_alphabetic())
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

/// ¿El contenido parece código? Heurísticas baratas, sin regex.
fn looks_like_code(s: &str) -> bool {
    let lines: Vec<&str> = s.lines().collect();
    if lines.is_empty() {
        return false;
    }

    // JSON: objeto/array con pares "clave": valor — una línea suelta no
    // llega a la densidad de símbolos del bloque multi-línea.
    let t = s.trim();
    if (t.starts_with('{') || t.starts_with('[')) && t.contains(':') {
        return true;
    }

    // Shebang o declaración de lenguaje al inicio.
    let first = lines[0].trim_start();
    if first.starts_with("#!")
        || first.starts_with("import ")
        || first.starts_with("use ")
        || first.starts_with("package ")
        || first.starts_with("fn ")
        || first.starts_with("function ")
        || first.starts_with("SELECT ")
        || first.starts_with("select ")
    {
        return true;
    }

    // Multi-línea con densidad alta de símbolos de código.
    if lines.len() >= 2 {
        let symbol_count = s
            .chars()
            .filter(|c| matches!(c, '{' | '}' | '(' | ')' | '[' | ']' | ';' | '=' | '<' | '>'))
            .count();
        let ratio = symbol_count as f32 / s.chars().count().max(1) as f32;
        if ratio > 0.04 && s.contains('{') {
            return true;
        }
        // Keywords de lenguaje distribuidos en varias líneas.
        let keywords = [
            "fn ", "let ", "const ", "var ", "def ", "class ", "struct ", "=>", "->", "&&", "||",
            "::", "pub ", "async ", "await ",
        ];
        let hits = keywords.iter().filter(|k| s.contains(**k)).count();
        if hits >= 2 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(classify("https://example.com"), ContentKind::Url);
        assert_eq!(classify("http://foo.bar/path?q=1"), ContentKind::Url);
        assert_eq!(classify("www.ejemplo.com"), ContentKind::Url);
        assert_eq!(classify("docs.rs/crate"), ContentKind::Url);
    }

    #[test]
    fn code_multiline() {
        let rust = "fn main() {\n    let x = 1;\n    println!(\"{}\", x);\n}";
        assert_eq!(classify(rust), ContentKind::Code);
        let js = "function foo() {\n  const a = 1;\n  return a => a * 2;\n}";
        assert_eq!(classify(js), ContentKind::Code);
    }

    #[test]
    fn json_is_code() {
        assert_eq!(classify("{\"a\": 1}"), ContentKind::Code);
        assert_eq!(
            classify("{\n  \"name\": \"x\",\n  \"ok\": true\n}"),
            ContentKind::Code
        );
        // Array JSON simple sin pares clave:valor → Text.
        assert_eq!(classify("[1, 2, 3]"), ContentKind::Text);
    }

    #[test]
    fn plain_text() {
        assert_eq!(classify("hola mundo"), ContentKind::Text);
        assert_eq!(classify("comprar leche y pan"), ContentKind::Text);
        assert_eq!(classify("una sola palabra"), ContentKind::Text);
        // Una línea con puntos pero sin TLD válido → Text.
        assert_eq!(classify("versión 1.2.3"), ContentKind::Text);
        assert_eq!(classify(""), ContentKind::Text);
        assert_eq!(classify("   \n  "), ContentKind::Text);
    }
}

//! Resaltado de sintaxis ligero para el panel de preview.
//!
//! Sin dependencias externas: detección heurística del lenguaje y un
//! tokenizador por línea con estado de comentarios/cadenas multilínea.
//! Lenguajes: js/ts, python, bash/sh, markdown, html, css, json + genérico.

use iced::Color;

use crate::theme as t;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lang {
    Js,
    Python,
    Bash,
    Markdown,
    Html,
    Css,
    Json,
}

/// Detecta el lenguaje por heurísticas sobre las primeras líneas.
/// Devuelve `None` si el contenido no es código (texto/URL).
pub(crate) fn detect_lang(code: &str) -> Option<Lang> {
    let sample: String = code.lines().take(30).collect::<Vec<_>>().join("\n");
    if sample.trim().is_empty() {
        return None;
    }
    let scores: [(Lang, usize); 7] = [
        (Lang::Json, score_json(&sample)),
        (Lang::Html, score_html(&sample)),
        (Lang::Css, score_css(&sample)),
        (Lang::Markdown, score_markdown(&sample)),
        (Lang::Python, score_python(&sample)),
        (Lang::Bash, score_bash(&sample)),
        (Lang::Js, score_js(&sample)),
    ];
    let (lang, score) = scores.into_iter().max_by_key(|(_, s)| *s).unwrap();
    (score > 0).then_some(lang)
}

fn count(hay: &str, needles: &[&str]) -> usize {
    needles.iter().map(|n| hay.matches(n).count()).sum()
}

/// JSON: empieza por `{`/`[` y tiene pares `"clave":`. La puntuación
/// estructural desambigua de JS/CSS (que no empiezan así normalmente).
fn score_json(s: &str) -> usize {
    let t = s.trim_start();
    if !(t.starts_with('{') || t.starts_with('[')) {
        return 0;
    }
    let pairs = s
        .as_bytes()
        .windows(2)
        .filter(|w| *w == *b"\":")
        .count();
    let structural = s
        .as_bytes()
        .iter()
        .filter(|b| matches!(b, b'{' | b'}' | b'[' | b']'))
        .count();
    if pairs == 0 {
        return 0;
    }
    10 + pairs * 3 + structural
}

fn score_html(s: &str) -> usize {
    let tags = [
        "</", "<!", "<html", "<div", "<span", "<p>", "<a ", "<script", "<style",
    ];
    let mut n = count(s, &tags);
    // Pares <tag>...</tag> también cuentan.
    n += s.matches("</").count();
    n
}

fn score_css(s: &str) -> usize {
    let braces = s.matches('{').count().min(s.matches('}').count());
    let props = count(
        s,
        &[
            "color:",
            "margin",
            "padding",
            "display:",
            "font-",
            "background",
            "width:",
            "height:",
            "border",
            "flex",
            "@media",
            "px;",
            "em;",
        ],
    );
    if braces >= 2 {
        braces * 3 + props
    } else {
        props / 3
    }
}

fn score_markdown(s: &str) -> usize {
    s.lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("# ")
                || t.starts_with("## ")
                || t.starts_with("- ")
                || t.starts_with("* ")
                || t.starts_with("> ")
                || t.starts_with("```")
                || t.contains("**")
                || t.contains("](")
        })
        .count()
}

fn score_python(s: &str) -> usize {
    count(
        s,
        &[
            "def ", "class ", "import ", "from ", "elif ", "print(", "self.", "return ", "lambda ",
            "None", "True", "False", "except:", "try:", "__init__",
            "    ", // indentación python
        ],
    )
}

fn score_bash(s: &str) -> usize {
    count(
        s,
        &[
            "#!/", "sudo ", "apt ", "cd ", "ls ", "echo ", "export ", "chmod ", "mkdir ", "rm -",
            "cp ", "mv ", "$HOME", "&&", "||", "2>&1", "$(", "fi\n", "done", "then", "else",
        ],
    )
}

fn score_js(s: &str) -> usize {
    count(
        s,
        &[
            "function",
            "=>",
            "const ",
            "let ",
            "var ",
            "console.",
            ".push(",
            ".map(",
            ".filter(",
            "document.",
            "window.",
            "import ",
            "export ",
            "new ",
            "async ",
            "await ",
        ],
    )
}

/// Tokeniza `code` en líneas de spans `(texto, color)`.
/// Mantiene estado de comentarios/cadenas de bloque entre líneas.
pub(crate) fn highlight(code: &str) -> Vec<Vec<(String, Color)>> {
    match detect_lang(code) {
        Some(Lang::Markdown) => highlight_markdown(code),
        Some(lang) => {
            let spec = spec_for(lang);
            let mut state = ScanState::default();
            code.lines()
                .map(|line| tokenize_line(line, &spec, &mut state))
                .collect()
        }
        None => code
            .lines()
            .map(|l| vec![(l.to_string(), t::TEXT)])
            .collect(),
    }
}

// ---------- Tokenizer genérico ----------

struct LangSpec {
    /// Prefijo de comentario de línea ("//", "#", "").
    line_comment: &'static str,
    /// Comentario de bloque (inicio, fin).
    block_comment: Option<(&'static str, &'static str)>,
    /// Delimitadores de cadena.
    strings: &'static [&'static str],
    /// Palabras clave → PRIMARY.
    keywords: &'static [&'static str],
    /// Segundo set de palabras → SECONDARY (builtins/comandos).
    builtins: &'static [&'static str],
    /// HTML: `<tag>` → SECONDARY.
    html_tags: bool,
    /// CSS: selectores `xxx {` → línea entera SECONDARY; propiedades con
    /// guion (`margin-top`) matchean por su primer segmento.
    css: bool,
}

fn spec_for(lang: Lang) -> LangSpec {
    match lang {
        Lang::Js => LangSpec {
            line_comment: "//",
            block_comment: Some(("/*", "*/")),
            strings: &["\"", "'", "`"],
            keywords: &[
                "function",
                "return",
                "const",
                "let",
                "var",
                "if",
                "else",
                "for",
                "while",
                "do",
                "switch",
                "case",
                "break",
                "continue",
                "new",
                "delete",
                "typeof",
                "instanceof",
                "in",
                "of",
                "class",
                "extends",
                "super",
                "this",
                "null",
                "undefined",
                "true",
                "false",
                "async",
                "await",
                "try",
                "catch",
                "finally",
                "throw",
                "import",
                "export",
                "from",
                "default",
                "static",
                "get",
                "set",
                "yield",
            ],
            builtins: &[
                "console",
                "document",
                "window",
                "Math",
                "JSON",
                "Array",
                "Object",
                "String",
                "Number",
                "Promise",
                "setTimeout",
                "fetch",
            ],
            html_tags: false,
            css: false,
        },
        Lang::Python => LangSpec {
            line_comment: "#",
            block_comment: Some(("\"\"\"", "\"\"\"")),
            strings: &["\"", "'"],
            keywords: &[
                "def", "class", "return", "if", "elif", "else", "for", "while", "try", "except",
                "finally", "with", "as", "import", "from", "lambda", "pass", "break", "continue",
                "global", "nonlocal", "assert", "yield", "raise", "del", "in", "is", "not", "and",
                "or", "None", "True", "False", "async", "await", "match", "case",
            ],
            builtins: &[
                "self",
                "print",
                "len",
                "range",
                "str",
                "int",
                "float",
                "list",
                "dict",
                "set",
                "tuple",
                "open",
                "type",
                "isinstance",
                "super",
                "property",
                "staticmethod",
                "classmethod",
            ],
            html_tags: false,
            css: false,
        },
        Lang::Bash => LangSpec {
            line_comment: "#",
            block_comment: None,
            strings: &["\"", "'"],
            keywords: &[
                "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case",
                "esac", "function", "in", "select", "time", "coproc", "!",
            ],
            builtins: &[
                "echo",
                "cd",
                "ls",
                "pwd",
                "export",
                "source",
                "chmod",
                "mkdir",
                "rm",
                "cp",
                "mv",
                "cat",
                "grep",
                "sed",
                "awk",
                "find",
                "sudo",
                "apt",
                "git",
                "curl",
                "wget",
                "tar",
                "ssh",
                "scp",
                "kill",
                "ps",
                "top",
                "df",
                "du",
                "mount",
                "systemctl",
                "pip",
                "python",
                "node",
                "npm",
                "cargo",
                "alias",
                "unalias",
                "which",
                "env",
                "read",
                "local",
                "declare",
                "typeset",
                "shift",
                "exit",
                "return",
                "true",
                "false",
                "test",
                "[",
            ],
            html_tags: false,
            css: false,
        },
        Lang::Html => LangSpec {
            line_comment: "",
            block_comment: Some(("<!--", "-->")),
            strings: &["\"", "'"],
            keywords: &[],
            builtins: &[],
            html_tags: true,
            css: false,
        },
        Lang::Css => LangSpec {
            line_comment: "",
            block_comment: Some(("/*", "*/")),
            strings: &["\"", "'"],
            keywords: &[
                "color",
                "background",
                "margin",
                "padding",
                "border",
                "display",
                "font",
                "width",
                "height",
                "flex",
                "grid",
                "position",
                "top",
                "left",
                "right",
                "bottom",
                "overflow",
                "opacity",
                "transform",
                "transition",
                "animation",
                "media",
                "import",
                "keyframes",
                "important",
                "inherit",
                "none",
                "auto",
                "solid",
                "hidden",
                "relative",
                "absolute",
                "fixed",
                "center",
                "pointer",
                "block",
                "inline",
                "inline-block",
                "flex-start",
                "space-between",
            ],
            builtins: &[],
            html_tags: false,
            css: true,
        },
        Lang::Json => LangSpec {
            line_comment: "",
            block_comment: None,
            strings: &["\""],
            keywords: &["true", "false", "null"],
            builtins: &[],
            html_tags: false,
            css: false,
        },
        // Markdown tiene su propio renderer; esta spec solo cubre el caso
        // de que se use el tokenizador genérico como fallback.
        Lang::Markdown => LangSpec {
            line_comment: "",
            block_comment: None,
            strings: &["\"", "'"],
            keywords: &[],
            builtins: &[],
            html_tags: false,
            css: false,
        },
    }
}

/// Estado de escaneo que persiste entre líneas.
#[derive(Default)]
struct ScanState {
    /// Dentro de un comentario de bloque:Some((resto_del_delimitador_fin)).
    in_block_comment: bool,
    /// Dentro de una cadena triple (python `"""`): guardamos el delimitador.
    in_string: Option<String>,
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}
fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || c == '-'
}

/// Empuja un token fusionándolo con el anterior si tiene el mismo color.
fn push(tokens: &mut Vec<(String, Color)>, text: &str, color: Color) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = tokens.last_mut() {
        if last.1 == color {
            last.0.push_str(text);
            return;
        }
    }
    tokens.push((text.to_string(), color));
}

fn tokenize_line(line: &str, spec: &LangSpec, state: &mut ScanState) -> Vec<(String, Color)> {
    // CSS: línea de selector (`... {`) → todo SECONDARY.
    if spec.css && line.trim_end().ends_with('{') && !line.contains(':') {
        // Selectores css (sin declaraciones) en una línea.
        if !line.trim().is_empty() {
            return vec![(line.to_string(), t::SECONDARY)];
        }
    }

    let mut tokens: Vec<(String, Color)> = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();

        // 1. Dentro de comentario de bloque.
        if state.in_block_comment {
            if let Some((_, end)) = spec.block_comment {
                if let Some(pos) = rest.find(end) {
                    let byte_end = pos + end.len();
                    push(&mut tokens, &rest[..byte_end], t::TEXT_DIM);
                    i += rest[..byte_end].chars().count();
                    state.in_block_comment = false;
                } else {
                    push(&mut tokens, &rest, t::TEXT_DIM);
                    break;
                }
                continue;
            }
            state.in_block_comment = false;
        }

        // 2. Dentro de cadena multilínea (python """ ''').
        if let Some(delim) = state.in_string.clone() {
            if let Some(pos) = rest.find(delim.as_str()) {
                let dl = delim.len();
                let byte_end = pos + dl;
                push(&mut tokens, &rest[..byte_end], t::SUCCESS);
                i += rest[..byte_end].chars().count();
                state.in_string = None;
            } else {
                push(&mut tokens, &rest, t::SUCCESS);
                break;
            }
            continue;
        }

        // 3. Inicio de comentario de bloque.
        if let Some((start, _)) = spec.block_comment {
            if rest.starts_with(start) {
                state.in_block_comment = true;
                push(&mut tokens, start, t::TEXT_DIM);
                i += start.chars().count();
                continue;
            }
        }

        // 4. Comentario de línea.
        if !spec.line_comment.is_empty() && rest.starts_with(spec.line_comment) {
            // '#' en python/bjs puede ser string format — aceptable.
            push(&mut tokens, &rest, t::TEXT_DIM);
            break;
        }

        // 5. Cadenas: delimitador largo primero (""" / ''').
        let mut matched_string = false;
        for s in spec.strings {
            if rest.starts_with(*s) {
                // Triple-quote python → estado multilínea.
                let triple = s.len() == 1
                    && rest.len() >= 3
                    && rest[1..].starts_with(*s)
                    && rest[2..].starts_with(*s);
                if triple && (*s == "\"" || *s == "'") {
                    let delim3 = format!("{s}{s}{s}");
                    if let Some(end) = rest[3..].find(&delim3) {
                        let byte_end = 3 + end + 3;
                        push(&mut tokens, &rest[..byte_end], t::SUCCESS);
                        i += rest[..byte_end].chars().count();
                    } else {
                        state.in_string = Some(delim3);
                        push(&mut tokens, &rest, t::SUCCESS);
                        i = chars.len();
                    }
                    matched_string = true;
                    break;
                }
                // Cadena normal: buscar cierre respetando escapes.
                let q = s.chars().next().unwrap();
                let mut j = s.len();
                let mut closed = false;
                while j < chars.len() - i {
                    let c = chars[i + j];
                    if c == '\\' {
                        j += 2;
                        continue;
                    }
                    if c == q {
                        closed = true;
                        j += 1;
                        break;
                    }
                    j += 1;
                }
                let end = if closed { j } else { chars.len() - i };
                let text: String = chars[i..i + end].iter().collect();
                push(&mut tokens, &text, t::SUCCESS);
                i += end;
                matched_string = true;
                break;
            }
        }
        if matched_string {
            continue;
        }

        // 6. HTML: tag <...> completo → SECONDARY.
        if spec.html_tags
            && rest.starts_with('<')
            && chars
                .get(i + 1)
                .is_some_and(|c| c.is_alphabetic() || *c == '/' || *c == '!' || *c == '?')
        {
            if let Some(pos) = rest.find('>') {
                let byte_end = pos + 1;
                push(&mut tokens, &rest[..byte_end], t::SECONDARY);
                i += rest[..byte_end].chars().count();
                continue;
            }
        }

        // 7. Números.
        if chars[i].is_ascii_digit()
            || (chars[i] == '.' && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()))
        {
            let mut j = i;
            while j < chars.len()
                && (chars[j].is_ascii_alphanumeric() || matches!(chars[j], '.' | '_' | 'x' | 'X'))
            {
                j += 1;
            }
            push(
                &mut tokens,
                &chars[i..j].iter().collect::<String>(),
                t::WARNING,
            );
            i = j;
            continue;
        }

        // 8. Identificadores / palabras clave.
        if is_ident_start(chars[i]) {
            let mut j = i;
            while j < chars.len() && is_ident(chars[j]) {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            let lw = word.to_ascii_lowercase();
            let kw_hit = spec.keywords.contains(&lw.as_str())
                || (spec.css
                    && lw
                        .split('-')
                        .next()
                        .is_some_and(|p| spec.keywords.contains(&p)));
            let color = if kw_hit {
                t::PRIMARY
            } else if spec.builtins.contains(&lw.as_str()) {
                t::SECONDARY
            } else {
                t::TEXT
            };
            push(&mut tokens, &word, color);
            i = j;
            continue;
        }

        // 9. Resto: acumular carácter a carácter como texto plano.
        let mut j = i;
        while j < chars.len() {
            let c = chars[j];
            let rest_j: String = chars[j..].iter().collect();
            if !spec.line_comment.is_empty() && rest_j.starts_with(spec.line_comment) {
                break;
            }
            if let Some((s, _)) = spec.block_comment {
                if rest_j.starts_with(s) {
                    break;
                }
            }
            if spec.strings.iter().any(|s| rest_j.starts_with(*s)) {
                break;
            }
            if spec.html_tags && c == '<' {
                break;
            }
            if c.is_ascii_digit() || is_ident_start(c) {
                break;
            }
            j += 1;
        }
        push(
            &mut tokens,
            &chars[i..j].iter().collect::<String>(),
            t::TEXT,
        );
        i = j;
    }

    tokens
}

// ---------- Markdown ----------

fn highlight_markdown(code: &str) -> Vec<Vec<(String, Color)>> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for line in code.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            out.push(vec![(line.to_string(), t::SECONDARY)]);
            continue;
        }
        if in_fence {
            out.push(vec![(line.to_string(), t::TEXT)]);
            continue;
        }
        // Encabezados: '#'s en SECONDARY, resto TEXT.
        if trimmed.starts_with('#') {
            let hashes = trimmed.chars().take_while(|c| *c == '#').count();
            let mut tokens = vec![(trimmed[..hashes].to_string(), t::SECONDARY)];
            tokens.push((trimmed[hashes..].to_string(), t::TEXT));
            // Preservar indentación inicial.
            let indent = &line[..line.len() - trimmed.len()];
            let mut res = vec![(indent.to_string(), t::TEXT)];
            res.extend(tokens);
            out.push(res);
            continue;
        }
        // Marcadores de lista al inicio.
        let mut tokens: Vec<(String, Color)> = Vec::new();
        let mut rest = line;
        let indent_len = rest.len() - rest.trim_start().len();
        let indent = &rest[..indent_len];
        rest = rest.trim_start();
        if let Some(stripped) = rest
            .strip_prefix("- ")
            .or_else(|| rest.strip_prefix("* "))
            .or_else(|| rest.strip_prefix("+ "))
        {
            push(&mut tokens, indent, t::TEXT);
            push(&mut tokens, &rest[..2], t::PRIMARY);
            rest = stripped;
        } else {
            push(&mut tokens, indent, t::TEXT);
        }
        // Inline: `code` → SUCCESS, [t](u) → SECONDARY, **b** → WARNING.
        // Escaneo por índices sobre Vec<char> (permite lookahead sin borrow).
        let chars: Vec<char> = rest.chars().collect();
        let mut buf = String::new();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c == '`' {
                push(&mut tokens, &buf, t::TEXT);
                buf.clear();
                let mut j = i + 1;
                while j < chars.len() && chars[j] != '`' {
                    j += 1;
                }
                let span: String = chars[i..=j.min(chars.len() - 1)].iter().collect();
                push(&mut tokens, &span, t::SUCCESS);
                i = (j + 1).min(chars.len());
                continue;
            }
            if c == '[' {
                let mut j = i + 1;
                while j < chars.len() && chars[j] != ']' {
                    j += 1;
                }
                if j < chars.len() {
                    let span: String = chars[i..=j].iter().collect();
                    push(&mut tokens, &buf, t::TEXT);
                    buf.clear();
                    push(&mut tokens, &span, t::SECONDARY);
                    i = j + 1;
                    continue;
                }
            }
            if c == '*' && chars.get(i + 1) == Some(&'*') {
                // Buscar cierre '**'.
                let mut j = i + 2;
                while j + 1 < chars.len() && !(chars[j] == '*' && chars[j + 1] == '*') {
                    j += 1;
                }
                if j + 1 < chars.len() {
                    let span: String = chars[i..=j + 1].iter().collect();
                    push(&mut tokens, &buf, t::TEXT);
                    buf.clear();
                    push(&mut tokens, &span, t::WARNING);
                    i = j + 2;
                    continue;
                }
            }
            buf.push(c);
            i += 1;
        }
        push(&mut tokens, &buf, t::TEXT);
        out.push(tokens);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_js() {
        let code = "function foo() {\n  const x = () => x + 1;\n  console.log(x);\n}";
        assert_eq!(detect_lang(code), Some(Lang::Js));
    }

    #[test]
    fn detects_python() {
        let code = "def foo():\n    import os\n    return os.path.join(a, b)\n";
        assert_eq!(detect_lang(code), Some(Lang::Python));
    }

    #[test]
    fn detects_bash() {
        let code = "#!/bin/bash\nsudo apt update && apt install -y foo\ncd /tmp\n";
        assert_eq!(detect_lang(code), Some(Lang::Bash));
    }

    #[test]
    fn detects_html() {
        let code = "<!DOCTYPE html>\n<html><body><div class=\"x\">hi</div></body></html>";
        assert_eq!(detect_lang(code), Some(Lang::Html));
    }

    #[test]
    fn detects_css() {
        let code = ".foo {\n  color: red;\n  margin: 0 auto;\n}\n#bar { padding: 4px; }";
        assert_eq!(detect_lang(code), Some(Lang::Css));
    }

    #[test]
    fn detects_json() {
        let code = "{\n  \"name\": \"rclip\",\n  \"version\": 1,\n  \"ok\": true\n}";
        assert_eq!(detect_lang(code), Some(Lang::Json));
        assert_eq!(detect_lang("{\"a\": 1}"), Some(Lang::Json));
        assert_eq!(detect_lang("[1, 2]"), None); // array sin pares "k":v
    }

    #[test]
    fn detects_markdown() {
        let code = "# Título\n\n- item uno\n- item dos\n\n**negrita** y `codigo`\n";
        assert_eq!(detect_lang(code), Some(Lang::Markdown));
    }

    #[test]
    fn plain_text_is_none() {
        assert_eq!(detect_lang("solo un texto normal sin nada especial"), None);
        assert_eq!(detect_lang(""), None);
    }

    #[test]
    fn js_keywords_colored() {
        let code = "const x = 42; // comentario";
        let lines = highlight(code);
        let kw = lines[0].iter().find(|(s, _)| s.contains("const"));
        assert!(kw.is_some());
        assert_eq!(kw.unwrap().1, t::PRIMARY);
        assert!(lines[0]
            .iter()
            .any(|(s, c)| s.contains("comentario") && *c == t::TEXT_DIM));
    }

    #[test]
    fn python_comment_colored() {
        let code = "def f():\n    pass  # nota";
        let lines = highlight(code);
        assert!(lines[1]
            .iter()
            .any(|(s, c)| s.contains("nota") && *c == t::TEXT_DIM));
    }

    #[test]
    fn js_line_comment_colored() {
        let code = "let x = 1; // nota";
        let lines = highlight(code);
        assert!(lines[0]
            .iter()
            .any(|(s, c)| s.contains("nota") && *c == t::TEXT_DIM));
    }

    #[test]
    fn multibyte_inside_string_does_not_panic() {
        // Regresión: 'i' cuenta chars pero rest.find() devuelve bytes.
        // Contenido multibyte dentro de strings/comments/HTML debe tokenizar
        // sin panic y conservando el texto completo.
        let cases = [
            "const s = \"★ hola ✓\";",
            "{\"k\": \"café ★\", \"n\": 1}",
            "let x = 1; // nota ★ ü",
            "<p>★ texto</p>",
            "x = 'áéíóú' + 2",
        ];
        for code in cases {
            let lines = highlight(code);
            let joined: String = lines
                .iter()
                .flat_map(|l| l.iter().map(|(s, _)| s.as_str()))
                .collect();
            assert_eq!(joined, code, "token stream debe reconstruir la línea");
        }
    }
}

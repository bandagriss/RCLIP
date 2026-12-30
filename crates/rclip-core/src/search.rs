use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Matcher, Utf32Str};

use crate::models::{ItemSummary, ItemType, ParsedQuery};

/// Parsea la query de búsqueda: extrae `@img`, `#tag` y deja el resto como
/// texto fuzzy (FR-014, data-model.md → Search Query).
pub fn parse_query(raw: &str) -> ParsedQuery {
    let mut q = ParsedQuery::default();
    let mut rest: Vec<&str> = Vec::new();
    for tok in raw.split_whitespace() {
        if tok.eq_ignore_ascii_case("@img") {
            q.only_images = true;
        } else if let Some(tag) = tok.strip_prefix('#') {
            if !tag.is_empty() {
                q.tag = Some(tag.to_string());
            }
        } else {
            rest.push(tok);
        }
    }
    q.text = rest.join(" ");
    q
}

/// Entrada precomputada del índice de búsqueda (haystack UTF-32 listo para
/// `nucleo` sin asignaciones por pulsación).
struct Entry {
    /// "{note} {tags} {preview}" original para fuzzy match.
    haystack: String,
    /// Igual en minúsculas para bonus de coincidencia exacta.
    lower_haystack: String,
    item_type: ItemType,
    tags_lower: String,
    updated_at: i64,
    /// Posición en el slice original.
    idx: usize,
}

/// Índice de búsqueda sobre un snapshot de `ItemSummary`.
/// Construir una vez por snapshot; `search` es O(n) sin allocs por ítem.
pub struct SearchIndex {
    matcher: Matcher,
    /// Buffer scratch UTF-32 reutilizado entre scores (evita allocs).
    utf32_buf: Vec<char>,
    entries: Vec<Entry>,
}

impl SearchIndex {
    pub fn build(items: &[ItemSummary]) -> Self {
        Self {
            matcher: Matcher::new(nucleo_matcher::Config::DEFAULT),
            utf32_buf: Vec::new(),
            entries: items
                .iter()
                .enumerate()
                .map(|(idx, it)| {
                    let haystack = format!("{} {} {}", it.note, it.tags, it.preview);
                    Entry {
                        lower_haystack: haystack.to_lowercase(),
                        haystack,
                        item_type: it.item_type,
                        tags_lower: it.tags.to_lowercase(),
                        updated_at: it.updated_at,
                        idx,
                    }
                })
                .collect(),
        }
    }

    /// Filtra y ordena `items` según `raw_query`. Retorna índices ordenados
    /// (score desc, luego `updated_at` desc para recencia, FR-013).
    pub fn search(&mut self, _items: &[ItemSummary], raw_query: &str) -> Vec<usize> {
        let q = parse_query(raw_query);

        // Filtros duros primero (baratos): tipo y etiqueta.
        let mut candidates: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                if q.only_images && e.item_type != ItemType::Image {
                    return false;
                }
                if let Some(tag) = &q.tag {
                    let needle = tag.to_lowercase();
                    // match de etiqueta completa separada por comas
                    let hit = e.tags_lower.split(',').any(|t| t.trim() == needle);
                    if !hit {
                        return false;
                    }
                }
                true
            })
            .map(|(i, _)| i)
            .collect();

        if q.is_empty() || q.text.is_empty() {
            // Sin texto fuzzy: orden por recencia.
            candidates
                .sort_by(|&a, &b| self.entries[b].updated_at.cmp(&self.entries[a].updated_at));
            return candidates
                .into_iter()
                .map(|i| self.entries[i].idx)
                .collect();
        }

        // Fuzzy scoring con nucleo. Con muchos candidatos se paraleliza entre
        // hilos (cada uno con su Matcher scratch); bajo el umbral, secuencial.
        let needle_lower = q.text.to_lowercase();
        let pattern = Pattern::parse(&q.text, CaseMatching::Smart, Normalization::Smart);
        let mut scored: Vec<(u32, i64, usize)> = Vec::with_capacity(candidates.len());
        let n_threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(8);
        if candidates.len() >= 2048 && n_threads > 1 {
            let chunk_size = candidates.len().div_ceil(n_threads);
            let entries = &self.entries;
            let parts: Vec<Vec<(u32, i64, usize)>> = std::thread::scope(|s| {
                let handles: Vec<_> = candidates
                    .chunks(chunk_size)
                    .map(|chunk| {
                        s.spawn(|| {
                            let mut matcher = Matcher::new(nucleo_matcher::Config::DEFAULT);
                            let mut utf32_buf = Vec::new();
                            chunk
                                .iter()
                                .filter_map(|&ci| {
                                    let e = &entries[ci];
                                    let fuzzy = pattern.score(
                                        Utf32Str::new(&e.haystack, &mut utf32_buf),
                                        &mut matcher,
                                    );
                                    let exact_bonus: u32 =
                                        if e.lower_haystack.contains(&needle_lower) {
                                            1_000_000
                                        } else {
                                            0
                                        };
                                    // Sin match fuzzy NI substring → fuera.
                                    if fuzzy.is_none() && exact_bonus == 0 {
                                        return None;
                                    }
                                    Some((fuzzy.unwrap_or(0) + exact_bonus, e.updated_at, ci))
                                })
                                .collect()
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().unwrap_or_default())
                    .collect()
            });
            scored = parts.concat();
        } else {
            for ci in candidates {
                let e = &self.entries[ci];
                let fuzzy = pattern.score(
                    Utf32Str::new(&e.haystack, &mut self.utf32_buf),
                    &mut self.matcher,
                );
                // Bonus: coincidencia exacta substring (case-insensitive).
                let exact_bonus: u32 = if e.lower_haystack.contains(&needle_lower) {
                    1_000_000
                } else {
                    0
                };
                if fuzzy.is_none() && exact_bonus == 0 {
                    continue;
                }
                scored.push((fuzzy.unwrap_or(0) + exact_bonus, e.updated_at, ci));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        scored
            .into_iter()
            .map(|(_, _, ci)| self.entries[ci].idx)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ItemType;

    fn item(id: i64, text: &str, tags: &str, updated_at: i64) -> ItemSummary {
        ItemSummary {
            id,
            item_type: ItemType::Text,
            preview: text.to_string(),
            note: String::new(),
            tags: tags.to_string(),
            is_favorite: false,
            is_pinned: false,
            tab_ids: vec![],
            img_width: None,
            img_height: None,
            byte_size: text.len() as u64,
            thumb_path: None,
            updated_at,
            hash: format!("h{id}"),
        }
    }

    #[test]
    fn parses_prefixes() {
        let q = parse_query("@img #sql hello");
        assert!(q.only_images);
        assert_eq!(q.tag.as_deref(), Some("sql"));
        assert_eq!(q.text, "hello");
        let q2 = parse_query("plain text");
        assert!(!q2.only_images);
        assert!(q2.tag.is_none());
        assert_eq!(q2.text, "plain text");
    }

    #[test]
    fn img_prefix_filters_type() {
        let mut img = item(1, "cat", "", 1);
        img.item_type = ItemType::Image;
        let items = vec![img, item(2, "cat", "", 2)];
        let mut idx = SearchIndex::build(&items);
        let res = idx.search(&items, "@img");
        assert_eq!(res, vec![0]);
    }

    #[test]
    fn tag_prefix_matches_whole_tag() {
        let items = vec![item(1, "x", "sql,prod", 1), item(2, "y", "mysql", 2)];
        let mut idx = SearchIndex::build(&items);
        let res = idx.search(&items, "#sql");
        assert_eq!(res, vec![0]);
        // 'sql' no debe matchear dentro de 'mysql'
        let res2 = idx.search(&items, "#my");
        assert!(res2.is_empty());
    }

    #[test]
    fn fuzzy_finds_partial() {
        let items = vec![
            item(1, "cargo build release", "", 1),
            item(2, "unrelated", "", 2),
        ];
        let mut idx = SearchIndex::build(&items);
        let res = idx.search(&items, "cb r");
        assert!(!res.is_empty());
        assert_eq!(res[0], 0);
    }

    #[test]
    fn non_matching_query_returns_empty() {
        let items = vec![item(1, "hola mundo", "", 1), item(2, "otra cosa", "", 2)];
        let mut idx = SearchIndex::build(&items);
        // Sin match fuzzy ni substring → lista vacía (no devolver todo).
        assert!(idx.search(&items, "zzzzqx").is_empty());
        assert_eq!(idx.search(&items, "hola").len(), 1);
    }

    #[test]
    fn empty_query_returns_all_by_recency() {
        let items = vec![item(1, "a", "", 10), item(2, "b", "", 20)];
        let mut idx = SearchIndex::build(&items);
        let res = idx.search(&items, "");
        assert_eq!(res, vec![1, 0]);
    }
}

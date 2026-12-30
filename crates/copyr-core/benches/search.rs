use copyr_core::models::{ItemSummary, ItemType};
use copyr_core::search::SearchIndex;
use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn make_items(n: usize) -> Vec<ItemSummary> {
    (0..n)
        .map(|i| ItemSummary {
            id: i as i64,
            item_type: if i % 10 == 0 {
                ItemType::Image
            } else {
                ItemType::Text
            },
            preview: format!(
                "línea de texto de ejemplo número {i} con algo de contenido variado para fuzzy match",
            ),
            note: if i % 7 == 0 {
                format!("nota importante {i}")
            } else {
                String::new()
            },
            tags: if i % 5 == 0 {
                format!("tag{},work", i % 20)
            } else {
                String::new()
            },
            is_favorite: i % 50 == 0,
            is_pinned: false,
            tab_ids: vec![],
            img_width: None,
            img_height: None,
            byte_size: 64,
            thumb_path: None,
            updated_at: i as i64,
            hash: format!("hash-{i}"),
        })
        .collect()
}

fn bench_search_10k(c: &mut Criterion) {
    let items = make_items(10_000);
    let mut index = SearchIndex::build(&items);

    // Query fuzzy típica + query con prefijos.
    let queries = ["texto ejemplo", "#work algo", "@img tag3", ""];
    for q in queries {
        c.bench_function(&format!("search_10k/{q}"), |b| {
            b.iter(|| index.search(black_box(&items), black_box(q)))
        });
    }
}

criterion_group!(benches, bench_search_10k);
criterion_main!(benches);

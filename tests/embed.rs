use katalog::categorize::download;
use katalog::categorize::embed::{category_vectors, Embedder};

fn embedder() -> Embedder {
    Embedder::new(download::load_files().expect("model files")).expect("embedder")
}

fn cos(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[test]
#[ignore = "needs the embedding model (downloads ~133 MB on first run)"]
fn vectors_are_384_dim_and_unit_norm() {
    let e = embedder();
    let texts: Vec<String> = ["rust programming language", "chocolate cake recipe"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let vs = e.embed(&texts).unwrap();
    assert_eq!(vs.len(), 2);
    for v in &vs {
        assert_eq!(v.len(), 384);
        let norm = cos(v, v).sqrt();
        assert!((norm - 1.0).abs() < 1e-4, "norm {norm}");
    }
}

#[test]
#[ignore = "needs the embedding model (downloads ~133 MB on first run)"]
fn related_text_scores_higher() {
    let e = embedder();
    let texts: Vec<String> = [
        "rust programming language",
        "cargo crates compiler",
        "chocolate cake recipe",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let vs = e.embed(&texts).unwrap();
    let related = cos(&vs[0], &vs[1]);
    let unrelated = cos(&vs[0], &vs[2]);
    println!("cos(rust programming language, cargo crates compiler) = {related:.4}");
    println!("cos(rust programming language, chocolate cake recipe) = {unrelated:.4}");
    assert!(related > unrelated, "{related} <= {unrelated}");
}

#[test]
#[ignore = "needs the embedding model (downloads ~133 MB on first run)"]
fn empty_input_gives_empty_output() {
    let e = embedder();
    assert!(e.embed(&[]).unwrap().is_empty());
}

#[test]
#[ignore = "needs the embedding model (downloads ~133 MB on first run)"]
fn classify_picks_expected_categories() {
    use katalog::categorize::embed::classify;
    let e = embedder();
    let texts: Vec<String> = [
        "Rust programming language | rust-lang.org learn | Dev",
        "Chocolate cake recipe | recipes.example cake | Food",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let cats = category_vectors(&e).unwrap();
    let got = classify(&e, &cats, &texts, 0.0, 0.0).unwrap();
    assert_eq!(got, ["Development", "Food & Cooking"]);
}

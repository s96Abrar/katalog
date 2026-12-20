//! G-3 categorisation eval and NFR-PERF-1 timing. Both are `#[ignore]`d:
//! the eval reads the owner's private labelled set, the timing needs the model.
//! Run: `cargo test --release --test eval -- --ignored --nocapture`
//! Public set: `KATALOG_EVAL_TSV=tests/fixtures/eval/general-dev.tsv` (tune) or
//! `general-test.tsv` (held out; check once, never tune on it).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use katalog::categorize::{categorize, download, embed, rules, taxonomy};
use katalog::dedupe::dedupe;
use katalog::model::Bookmark;

const MIN_SCORES: [f32; 8] = [0.0, 0.40, 0.45, 0.50, 0.55, 0.60, 0.65, 0.70];
const MIN_MARGINS: [f32; 7] = [0.0, 0.01, 0.02, 0.03, 0.04, 0.05, 0.06];

struct Row {
    bm: Bookmark,
    /// Acceptable labels; the first one is the strict label.
    ok: Vec<String>,
}

/// `KATALOG_EVAL_TSV` or `.bookmarks/labeled.tsv`. `None` (with a notice) when absent.
fn load_rows() -> Option<Vec<Row>> {
    let path = std::env::var_os("KATALOG_EVAL_TSV")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".bookmarks/labeled.tsv")
        });
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("eval: {} not found, skipping", path.display());
        return None;
    };
    let mut rows = Vec::new();
    let mut bad = 0;
    for line in text.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        let cols: Vec<&str> = line.split('\t').collect();
        let [url, title, folder, expected] = cols.as_slice() else {
            bad += 1;
            continue;
        };
        let ok: Vec<String> = expected
            .split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        rows.push(Row {
            bm: Bookmark {
                url: url.to_string(),
                title: title.to_string(),
                folder: vec![folder.to_string()],
                ..Default::default()
            },
            ok,
        });
    }
    if bad > 0 {
        eprintln!("eval: {bad} malformed rows skipped");
    }
    Some(rows)
}

fn pct(n: usize, d: usize) -> f64 {
    100.0 * n as f64 / d.max(1) as f64
}

#[test]
#[ignore = "needs the embedding model and the private eval TSV"]
fn eval_accuracy() {
    let Some(rows) = load_rows() else { return };
    let n = rows.len();
    assert!(n > 0, "eval set is empty");

    // Rules first; only rule-less rows go to the model (as categorize() does).
    let rule: Vec<Option<&'static str>> =
        rows.iter().map(|r| rules::by_domain(&r.bm.url)).collect();
    let pending: Vec<usize> = (0..n).filter(|&i| rule[i].is_none()).collect();

    let e = embed::Embedder::new(download::load_files().expect("model files")).expect("embedder");
    let cats = embed::category_vectors(&e, taxonomy::CATEGORIES).expect("category vectors");
    // KATALOG_EVAL_FETCH=1 measures `--fetch` (network; public sets only).
    let descs: Vec<Option<String>> = if std::env::var_os("KATALOG_EVAL_FETCH").is_some() {
        let urls: Vec<&str> = pending.iter().map(|&i| rows[i].bm.url.as_str()).collect();
        let d = katalog::categorize::fetch::describe_all(&urls, None, |_| {});
        let got = d.iter().filter(|x| x.is_some()).count();
        println!("fetch: description for {got}/{} model rows", d.len());
        d
    } else {
        vec![None; pending.len()]
    };
    let texts: Vec<String> = pending
        .iter()
        .zip(&descs)
        .map(|(&i, d)| embed::bookmark_text(&rows[i].bm, d.as_deref()))
        .collect();
    let vecs = e.embed_queries(&texts).expect("embed eval texts");

    let mut scores: Vec<Option<Vec<f32>>> = vec![None; n];
    for (&i, v) in pending.iter().zip(&vecs) {
        scores[i] = Some(embed::scores(v, &cats));
    }

    // (lenient, strict) hit counts for a prediction per row.
    let count = |pred: &dyn Fn(usize) -> &'static str| -> (usize, usize) {
        let (mut lenient, mut strict) = (0, 0);
        for (i, r) in rows.iter().enumerate() {
            let p = pred(i);
            if r.ok.iter().any(|l| l == p) {
                lenient += 1;
            }
            if r.ok.first().is_some_and(|l| l == p) {
                strict += 1;
            }
        }
        (lenient, strict)
    };

    let rules_only = |i: usize| rule[i].unwrap_or(taxonomy::UNCATEGORIZED);
    let (base_l, base_s) = count(&rules_only);
    println!(
        "rows: {n} (rules cover {}, model gets {})",
        n - pending.len(),
        pending.len()
    );
    println!(
        "rules-only baseline: lenient {base_l}/{n} ({:.1}%), strict {base_s}/{n} ({:.1}%)",
        pct(base_l, n),
        pct(base_s, n)
    );

    // (min_score, min_margin, lenient, strict) for every grid point.
    let mut grid = Vec::new();
    for &s in &MIN_SCORES {
        for &m in &MIN_MARGINS {
            let pred = |i: usize| -> &'static str {
                if let Some(c) = rule[i] {
                    return c;
                }
                match scores[i].as_deref().and_then(|sc| embed::pick(sc, s, m)) {
                    Some(k) => taxonomy::CATEGORIES[k].0,
                    None => taxonomy::UNCATEGORIZED,
                }
            };
            let (l, st) = count(&pred);
            grid.push((s, m, l, st));
        }
    }
    // Best lenient; ties prefer higher margin, then higher score (more abstaining).
    grid.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| b.1.total_cmp(&a.1))
            .then_with(|| b.0.total_cmp(&a.0))
    });

    println!("top 5 grid points by lenient accuracy:");
    println!("  MIN_SCORE  MIN_MARGIN  lenient       strict");
    for &(s, m, l, st) in grid.iter().take(5) {
        println!(
            "  {s:9.2}  {m:10.2}  {l:3}/{n} {:5.1}%  {st:3}/{n} {:5.1}%",
            pct(l, n),
            pct(st, n)
        );
    }

    let (best_s, best_m, best_l, best_st) = grid[0];
    println!(
        "best: MIN_SCORE={best_s:.2} MIN_MARGIN={best_m:.2} lenient {:.1}% strict {:.1}%",
        pct(best_l, n),
        pct(best_st, n)
    );

    let best_pred = |i: usize| -> &'static str {
        if let Some(c) = rule[i] {
            return c;
        }
        match scores[i]
            .as_deref()
            .and_then(|sc| embed::pick(sc, best_s, best_m))
        {
            Some(k) => taxonomy::CATEGORIES[k].0,
            None => taxonomy::UNCATEGORIZED,
        }
    };
    println!("misses at best point (expected -> got: title):");
    for (i, r) in rows.iter().enumerate() {
        let p = best_pred(i);
        if !r.ok.iter().any(|l| l == p) {
            let title: String = r.bm.title.chars().take(60).collect();
            println!("  {} -> {p}: {title}", r.ok.join("|"));
        }
    }

    assert!(
        best_l * 100 >= n * 75,
        "best lenient {:.1}% < 75%",
        pct(best_l, n)
    );
}

/// Frozen fixture bookmarks (arrays, and the `bookmarks` field of dedupe.json),
/// minus javascript: and place: URLs.
fn fixture_pool() -> Vec<Bookmark> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/expected");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("expected dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let mut pool = Vec::new();
    for f in files {
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&f).expect("read fixture")).expect("json");
        let arr = match value {
            serde_json::Value::Object(mut o) => o.remove("bookmarks").unwrap_or_default(),
            other => other,
        };
        let list: Vec<Bookmark> = serde_json::from_value(arr).expect("Bookmark array");
        pool.extend(list);
    }
    pool.retain(|b| {
        let u = b.url.trim().to_ascii_lowercase();
        !(u.starts_with("javascript:") || u.starts_with("place:"))
    });
    pool
}

#[test]
#[ignore = "timing; run in release with the model cached"]
fn perf_10k() {
    let pool = fixture_pool();
    assert!(!pool.is_empty(), "no fixture bookmarks");
    let input: Vec<Bookmark> = (0..10_000)
        .map(|i| {
            let mut b = pool[i % pool.len()].clone();
            b.url = if b.url.contains('?') {
                format!("{}&n={i}", b.url)
            } else {
                format!("{}?n={i}", b.url)
            };
            b
        })
        .collect();

    let t = Instant::now();
    let d = dedupe(input);
    let dedupe_time = t.elapsed();
    println!(
        "dedupe 10k: {:.3} s (kept {}, merged {}, skipped {})",
        dedupe_time.as_secs_f64(),
        d.bookmarks.len(),
        d.merged,
        d.skipped
    );
    assert!(
        dedupe_time < Duration::from_secs(1),
        "dedupe took {dedupe_time:?}"
    );

    let mut v = d.bookmarks;
    let t = Instant::now();
    categorize(&mut v, true, false, None, &[]).expect("categorize");
    println!(
        "categorize 10k (end-to-end, model): {:.3} s",
        t.elapsed().as_secs_f64()
    );
}

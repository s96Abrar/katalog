use std::io::{IsTerminal, Write};

use crate::model::Bookmark;

pub mod custom;
pub mod download;
pub mod embed;
pub mod fetch;
pub mod rules;
pub mod taxonomy;

/// Sets `category` on every bookmark. A user rule (`rules`) wins: its category, and if
/// it lists subcategories and `use_model`, the model picks one into `subcategory`
/// (abstain → `Uncategorized`). Otherwise built-in rules, then, if `use_model`, the
/// model over the built-in taxonomy; without it the rest → `Uncategorized`.
/// `fetch` adds each model-bound page's meta description to the model input, through
/// `proxy` when given (else the standard proxy env vars).
pub fn categorize(
    v: &mut [Bookmark],
    use_model: bool,
    fetch: bool,
    proxy: Option<&ureq::Proxy>,
    rules: &[custom::Rule],
) -> anyhow::Result<()> {
    // groups[0]: built-in taxonomy → `category`; groups[1 + i]: rule i → `subcategory`.
    let mut groups: Vec<Vec<&mut Bookmark>> = (0..=rules.len()).map(|_| Vec::new()).collect();
    for b in v.iter_mut() {
        if let Some(i) = custom::find(rules, &b.url) {
            b.category = Some(rules[i].category.clone());
            if !rules[i].subcategories.is_empty() {
                groups[i + 1].push(b);
            }
        } else if let Some(cat) = rules::by_domain(&b.url) {
            b.category = Some(cat.to_string());
        } else {
            b.category = Some(taxonomy::UNCATEGORIZED.to_string());
            groups[0].push(b);
        }
    }
    let total: usize = groups.iter().map(Vec::len).sum();
    if !use_model || total == 0 {
        return Ok(());
    }
    let e = embed::Embedder::new(download::load_files()?)?;
    let tty = std::io::stderr().is_terminal();
    let mut descs = if fetch {
        let urls: Vec<&str> = groups.iter().flatten().map(|b| b.url.as_str()).collect();
        let d = fetch::describe_all(&urls, proxy, |n| {
            if tty {
                eprint!("\rfetching page info {n}/{total}");
                let _ = std::io::stderr().flush();
            }
        });
        if tty {
            eprint!("\r\x1b[K");
        }
        d
    } else {
        vec![None; total]
    }
    .into_iter();
    let mut done = 0;
    for (g, items) in groups
        .iter_mut()
        .enumerate()
        .filter(|(_, it)| !it.is_empty())
    {
        let cats: Vec<(&str, &str)> = match g {
            0 => taxonomy::CATEGORIES.to_vec(),
            _ => rules[g - 1]
                .subcategories
                .iter()
                .map(|(n, d)| (n.as_str(), d.as_str()))
                .collect(),
        };
        let vecs = embed::category_vectors(&e, &cats)?;
        let ds: Vec<Option<String>> = descs.by_ref().take(items.len()).collect();
        for (chunk, ds) in items.chunks_mut(64).zip(ds.chunks(64)) {
            let texts: Vec<String> = chunk
                .iter()
                .zip(ds)
                .map(|(b, d)| embed::bookmark_text(b, d.as_deref()))
                .collect();
            let picks = embed::classify(&e, &vecs, &texts, embed::MIN_SCORE, embed::MIN_MARGIN)?;
            for (b, pick) in chunk.iter_mut().zip(picks) {
                let name = pick
                    .map_or(taxonomy::UNCATEGORIZED, |i| cats[i].0)
                    .to_string();
                if g == 0 {
                    b.category = Some(name);
                } else {
                    b.subcategory = Some(name);
                }
            }
            done += chunk.len();
            if tty {
                eprint!("\rcategorising {done}/{total}");
                let _ = std::io::stderr().flush();
            }
        }
    }
    if tty {
        eprint!("\r\x1b[K");
    }
    Ok(())
}

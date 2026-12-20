use std::io::{IsTerminal, Write};

use crate::model::Bookmark;

pub mod download;
pub mod embed;
pub mod fetch;
pub mod rules;
pub mod taxonomy;

/// Sets `category` on every bookmark: rules first; then, if `use_model`, the model
/// for the rest (abstain → `Uncategorized`); without it the rest → `Uncategorized`.
/// `fetch` adds each rule-less page's meta description to the model input, through
/// `proxy` when given (else the standard proxy env vars).
pub fn categorize(
    v: &mut [Bookmark],
    use_model: bool,
    fetch: bool,
    proxy: Option<&ureq::Proxy>,
) -> anyhow::Result<()> {
    let mut pending = Vec::new();
    for b in v.iter_mut() {
        match rules::by_domain(&b.url) {
            Some(cat) => b.category = Some(cat.to_string()),
            None => {
                b.category = Some(taxonomy::UNCATEGORIZED.to_string());
                pending.push(b);
            }
        }
    }
    if !use_model || pending.is_empty() {
        return Ok(());
    }
    let e = embed::Embedder::new(download::load_files()?)?;
    let cats = embed::category_vectors(&e)?;
    let tty = std::io::stderr().is_terminal();
    let total = pending.len();
    let descs = if fetch {
        let urls: Vec<&str> = pending.iter().map(|b| b.url.as_str()).collect();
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
    };
    for (done, (chunk, ds)) in pending.chunks_mut(64).zip(descs.chunks(64)).enumerate() {
        let texts: Vec<String> = chunk
            .iter()
            .zip(ds)
            .map(|(b, d)| embed::bookmark_text(b, d.as_deref()))
            .collect();
        let cats = embed::classify(&e, &cats, &texts, embed::MIN_SCORE, embed::MIN_MARGIN)?;
        for (b, cat) in chunk.iter_mut().zip(cats) {
            b.category = Some(cat.to_string());
        }
        if tty {
            let shown = (done * 64 + chunk.len()).min(total);
            eprint!("\rcategorising {shown}/{total}");
            let _ = std::io::stderr().flush();
        }
    }
    if tty {
        eprint!("\r\x1b[K");
    }
    Ok(())
}

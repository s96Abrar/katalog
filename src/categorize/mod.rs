use crate::model::Bookmark;

pub mod download;
pub mod embed;
pub mod rules;
pub mod taxonomy;

/// Sets `category` on every bookmark: rules first, the rest → `Uncategorized`.
/// `_use_model` is unused until the embedding model lands (IP-10).
pub fn categorize(v: &mut [Bookmark], _use_model: bool) -> anyhow::Result<()> {
    for b in v.iter_mut() {
        let cat = rules::by_domain(&b.url).unwrap_or(taxonomy::UNCATEGORIZED);
        b.category = Some(cat.to_string());
    }
    Ok(())
}

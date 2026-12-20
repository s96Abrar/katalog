use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config};
use tokenizers::{PaddingParams, PaddingStrategy, Tokenizer, TruncationParams};
use url::Url;

use super::taxonomy::{CATEGORIES, UNCATEGORIZED};
use crate::model::Bookmark;

/// Abstain when the best category score is below this. Calibrated in IP-11c.
pub const MIN_SCORE: f32 = 0.50;
/// Abstain when best minus second-best is below this. Calibrated in IP-11c.
pub const MIN_MARGIN: f32 = 0.0;

/// Text fed to the model: `"{title} | {host} {path words} | {last folder name}"`.
pub fn bookmark_text(b: &Bookmark, description: Option<&str>) -> String {
    let folder = b.folder.last().map_or("", String::as_str);
    let mut t = format!("{} | {} | {}", b.title, location(&b.url), folder);
    if let Some(d) = description {
        t += " | ";
        t += d;
    }
    t
}

/// `host path-words`, or the raw URL when it has no host or does not parse.
fn location(url: &str) -> String {
    let Ok(u) = Url::parse(url) else {
        return url.to_string();
    };
    let Some(host) = u.host_str() else {
        return url.to_string();
    };
    let host = host.strip_prefix("www.").unwrap_or(host);
    let words = u
        .path()
        .split(['/', '-', '_', '.'])
        .filter(|w| !w.is_empty() && !w.bytes().all(|c| c.is_ascii_digit()));
    std::iter::once(host)
        .chain(words)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Index of the best score, or `None` when it is below `min_score` or
/// within `min_margin` of the runner-up. Ties go to the lower index.
pub fn pick(scores: &[f32], min_score: f32, min_margin: f32) -> Option<usize> {
    let mut best = (usize::MAX, f32::NEG_INFINITY);
    let mut second = f32::NEG_INFINITY;
    for (i, &s) in scores.iter().enumerate() {
        if s > best.1 {
            second = best.1;
            best = (i, s);
        } else if s > second {
            second = s;
        }
    }
    let (i, top) = best;
    if i == usize::MAX || top < min_score || top - second < min_margin {
        None
    } else {
        Some(i)
    }
}

/// Per category, in `CATEGORIES` order: the `"{name}: {description}"` vector, then one
/// vector per comma-separated description item (`"{name}: {item}"`).
pub fn category_vectors(e: &Embedder) -> anyhow::Result<Vec<Vec<Vec<f32>>>> {
    let mut texts = Vec::new();
    let mut counts = Vec::new();
    for (n, d) in CATEGORIES {
        let before = texts.len();
        texts.push(format!("{n}: {d}"));
        texts.extend(d.split(", ").map(|item| format!("{n}: {item}")));
        counts.push(texts.len() - before);
    }
    let mut vecs = e.embed(&texts)?.into_iter();
    Ok(counts
        .iter()
        .map(|&c| vecs.by_ref().take(c).collect())
        .collect())
}

/// Score per category: mean of the whole-description cosine and the best item cosine.
/// The description alone blurs neighbours (Development vs DevOps); one item alone
/// over-rewards a single word match.
pub fn scores(v: &[f32], cats: &[Vec<Vec<f32>>]) -> Vec<f32> {
    let cos = |w: &Vec<f32>| v.iter().zip(w).map(|(x, y)| x * y).sum::<f32>();
    cats.iter()
        .map(|c| {
            let best = c[1..].iter().map(cos).fold(f32::NEG_INFINITY, f32::max);
            (cos(&c[0]) + best) / 2.0
        })
        .collect()
}

/// Category per text: argmax of `scores`, or `Uncategorized` on abstain.
pub fn classify(
    e: &Embedder,
    cats: &[Vec<Vec<f32>>],
    texts: &[String],
    min_score: f32,
    min_margin: f32,
) -> anyhow::Result<Vec<&'static str>> {
    let vecs = e.embed_queries(texts)?;
    Ok(vecs
        .iter()
        .map(|v| {
            pick(&scores(v, cats), min_score, min_margin).map_or(UNCATEGORIZED, |i| CATEGORIES[i].0)
        })
        .collect())
}

/// bge-small's documented instruction for short queries matched against passages
/// (here: bookmark text against category descriptions).
pub const QUERY_PREFIX: &str = "Represent this sentence for searching relevant passages: ";

pub struct Embedder {
    model: BertModel,
    tok: Tokenizer,
}

impl Embedder {
    pub fn new([config, tokenizer, weights]: [Vec<u8>; 3]) -> anyhow::Result<Self> {
        let cfg: Config = serde_json::from_slice(&config)?;
        let vb = VarBuilder::from_buffered_safetensors(weights, DType::F32, &Device::Cpu)?;
        let model = BertModel::load(vb, &cfg)?;
        let mut tok = Tokenizer::from_bytes(&tokenizer).map_err(anyhow::Error::msg)?;
        tok.with_padding(Some(PaddingParams {
            strategy: PaddingStrategy::BatchLongest,
            ..Default::default()
        }));
        tok.with_truncation(Some(TruncationParams {
            max_length: 64,
            ..Default::default()
        }))
        .map_err(anyhow::Error::msg)?;
        Ok(Self { model, tok })
    }

    /// `embed` with `QUERY_PREFIX` prepended to every text.
    pub fn embed_queries(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        let q: Vec<String> = texts.iter().map(|t| format!("{QUERY_PREFIX}{t}")).collect();
        self.embed(&q)
    }

    /// L2-normalised CLS embeddings, one per text.
    pub fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        let mut out = Vec::with_capacity(texts.len());
        for chunk in texts.chunks(64) {
            let enc = self
                .tok
                .encode_batch(chunk.to_vec(), true)
                .map_err(anyhow::Error::msg)?;
            let (n, l) = (enc.len(), enc.first().map_or(0, |e| e.get_ids().len()));
            let flat = |f: fn(&tokenizers::Encoding) -> &[u32]| {
                enc.iter().flat_map(|e| f(e).to_vec()).collect::<Vec<u32>>()
            };
            let ids = Tensor::from_vec(flat(|e| e.get_ids()), (n, l), &Device::Cpu)?;
            let types = Tensor::from_vec(flat(|e| e.get_type_ids()), (n, l), &Device::Cpu)?;
            let mask = Tensor::from_vec(flat(|e| e.get_attention_mask()), (n, l), &Device::Cpu)?;
            let h = self.model.forward(&ids, &types, Some(&mask))?; // (n, l, 384)
            let cls = h.narrow(1, 0, 1)?.squeeze(1)?; // (n, 384)
            let norm = cls.broadcast_div(&cls.sqr()?.sum_keepdim(1)?.sqrt()?)?;
            out.extend(norm.to_vec2::<f32>()?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bm(url: &str, title: &str, folder: &[&str]) -> Bookmark {
        Bookmark {
            url: url.into(),
            title: title.into(),
            folder: folder.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn bookmark_text_splits_path_drops_numbers_strips_www() {
        let b = bm(
            "https://www.rust-lang.org/learn/2024/get_started.html",
            "Learn",
            &["Toolbar", "Dev"],
        );
        assert_eq!(
            bookmark_text(&b, None),
            "Learn | rust-lang.org learn get started html | Dev"
        );
    }

    #[test]
    fn bookmark_text_without_path_or_folder() {
        let b = bm("https://example.com/", "Home", &[]);
        assert_eq!(bookmark_text(&b, None), "Home | example.com | ");
    }

    #[test]
    fn bookmark_text_unparseable_uses_raw_url() {
        let b = bm("not a url", "Odd", &["Other"]);
        assert_eq!(bookmark_text(&b, None), "Odd | not a url | Other");
    }

    #[test]
    fn pick_argmax() {
        assert_eq!(pick(&[0.1, 0.9, 0.5], 0.0, 0.0), Some(1));
    }

    #[test]
    fn pick_below_min_score_abstains() {
        assert_eq!(pick(&[0.3, 0.4], 0.5, 0.0), None);
        assert_eq!(pick(&[0.5], 0.5, 0.0), Some(0));
    }

    #[test]
    fn pick_small_margin_abstains() {
        assert_eq!(pick(&[0.63, 0.58], 0.0, 0.1), None);
        assert_eq!(pick(&[0.63, 0.58], 0.0, 0.05), Some(0));
    }

    #[test]
    fn pick_ties_go_to_lower_index() {
        assert_eq!(pick(&[0.5, 0.5], 0.0, 0.0), Some(0));
        assert_eq!(pick(&[0.5, 0.5], 0.0, 0.01), None);
    }

    #[test]
    fn pick_empty_is_none() {
        assert_eq!(pick(&[], 0.0, 0.0), None);
    }
}

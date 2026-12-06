use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use url::{form_urlencoded, Url};

use crate::model::Bookmark;

const SKIP_SCHEMES: &[&str] = &[
    "place",
    "chrome",
    "about",
    "edge",
    "brave",
    "vivaldi",
    "opera",
    "moz-extension",
    "chrome-extension",
    "safari-extension",
    "view-source",
];
const EXACT_SCHEMES: &[&str] = &["javascript", "data", "file", "mailto", "tel"];
const TRACKING_KEYS: &[&str] = &[
    "fbclid",
    "gclid",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "mc_cid",
    "mc_eid",
    "mkt_tok",
    "igshid",
    "srsltid",
    "_ga",
    "_hsenc",
    "_hsmi",
];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Skip,
    Exact(String),
    Norm(String),
}

pub struct Deduped {
    pub bookmarks: Vec<Bookmark>,
    pub merged: usize,
    pub skipped: usize,
    pub bookmarklets: usize,
}

/// Dedupe key for one URL (TRD §5.1).
pub fn key(url: &str) -> Key {
    let s = url.trim();
    let scheme = s
        .split_once(':')
        .map(|(sch, _)| sch.to_ascii_lowercase())
        .unwrap_or_default();
    if SKIP_SCHEMES.contains(&scheme.as_str()) {
        return Key::Skip;
    }
    if EXACT_SCHEMES.contains(&scheme.as_str()) {
        return Key::Exact(url.to_string());
    }
    let Ok(parsed) = Url::parse(s) else {
        return Key::Exact(s.to_string());
    };
    // Hosts without a host part (e.g. `foo:bar`) cannot be normalised.
    let Some(host) = parsed.host_str() else {
        return Key::Exact(s.to_string());
    };
    let host = host.strip_prefix("www.").unwrap_or(host);

    let mut out = host.to_string();
    if let Some(port) = parsed.port() {
        let _ = write!(out, ":{port}");
    }
    let path = parsed.path();
    let path = if path == "/" {
        path
    } else {
        path.strip_suffix('/').unwrap_or(path)
    };
    out.push_str(path);

    let si_site = matches!(host, "youtube.com" | "youtu.be" | "open.spotify.com");
    let mut pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            !(k.starts_with("utm_")
                || TRACKING_KEYS.contains(&k.as_ref())
                || (k == "si" && si_site))
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    // sort_by is stable: equal keys keep their original order.
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    if !pairs.is_empty() {
        out.push('?');
        out.push_str(
            &form_urlencoded::Serializer::new(String::new())
                .extend_pairs(pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())))
                .finish(),
        );
    }

    if let Some(frag) = parsed.fragment() {
        if !frag.is_empty() && !frag.starts_with(":~:text=") {
            out.push('#');
            out.push_str(frag);
        }
    }
    Key::Norm(out)
}

/// Lowercased scheme of a URL, if it has one.
fn scheme_of(url: &str) -> Option<String> {
    url.trim()
        .split_once(':')
        .map(|(sch, _)| sch.to_ascii_lowercase())
}

/// Remove skipped bookmarks and merge duplicates into the first-seen one (TRD §5.2).
pub fn dedupe(v: Vec<Bookmark>) -> Deduped {
    let mut out: Vec<Bookmark> = Vec::new();
    let mut index: HashMap<Key, usize> = HashMap::new();
    let mut merged = 0;
    let mut skipped = 0;

    for b in v {
        let k = key(&b.url);
        if k == Key::Skip {
            skipped += 1;
            continue;
        }
        match index.get(&k) {
            Some(&i) => {
                merge_into(&mut out[i], b);
                merged += 1;
            }
            None => {
                index.insert(k, out.len());
                out.push(b);
            }
        }
    }

    for b in &mut out {
        if b.title.trim().is_empty() {
            b.title = Url::parse(&b.url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_else(|| b.url.clone());
        }
    }

    let bookmarklets = out
        .iter()
        .filter(|b| scheme_of(&b.url).as_deref() == Some("javascript"))
        .count();

    Deduped {
        bookmarks: out,
        merged,
        skipped,
        bookmarklets,
    }
}

fn merge_into(base: &mut Bookmark, dup: Bookmark) {
    if scheme_of(&base.url).as_deref() == Some("http")
        && scheme_of(&dup.url).as_deref() == Some("https")
    {
        base.url = dup.url.clone();
    }
    if dup.title.trim().chars().count() > base.title.trim().chars().count() {
        base.title = dup.title.trim().to_string();
    }
    base.added = match (base.added, dup.added) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    base.tags = union(&base.tags, &dup.tags);
    base.sources = union(&base.sources, &dup.sources);
    base.keyword = base.keyword.take().or(dup.keyword);
}

fn union(a: &[String], b: &[String]) -> Vec<String> {
    a.iter()
        .chain(b)
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_rules() {
        let base = Bookmark {
            url: "http://a.test/x".into(),
            title: "Short".into(),
            added: Some(200),
            tags: vec!["b".into(), "a".into()],
            keyword: None,
            sources: vec!["html".into()],
            folder: vec!["Other".into()],
            ..Default::default()
        };
        let dup = Bookmark {
            url: "https://a.test/x".into(),
            title: "  Much longer  ".into(),
            added: Some(100),
            tags: vec!["c".into(), "a".into()],
            keyword: Some("kw".into()),
            sources: vec!["chrome".into()],
            folder: vec!["Toolbar".into()],
            ..Default::default()
        };
        let d = dedupe(vec![base, dup]);
        assert_eq!((d.merged, d.skipped, d.bookmarklets), (1, 0, 0));
        let b = &d.bookmarks[0];
        assert_eq!(b.url, "https://a.test/x");
        assert_eq!(b.title, "Much longer");
        assert_eq!(b.added, Some(100));
        assert_eq!(b.tags, ["a", "b", "c"]);
        assert_eq!(b.sources, ["chrome", "html"]);
        assert_eq!(b.keyword.as_deref(), Some("kw"));
        assert_eq!(b.folder, ["Other"]);
    }

    #[test]
    fn merge_keeps_base_on_title_tie_and_fills_empty_title() {
        let mk = |url: &str, title: &str| Bookmark {
            url: url.into(),
            title: title.into(),
            ..Default::default()
        };
        let d = dedupe(vec![
            mk("https://t.test/p", "abc"),
            mk("https://t.test/p", "xyz"),
            mk("https://t.test/q", ""),
            mk("https://t.test/r", "   "),
        ]);
        assert_eq!(d.bookmarks[0].title, "abc");
        assert_eq!(d.bookmarks[1].title, "t.test");
        assert_eq!(d.bookmarks[2].title, "t.test");
        assert_eq!(d.merged, 1);
    }

    #[test]
    fn keyword_first_some_wins() {
        let mk = |kw: Option<&str>| Bookmark {
            url: "https://k.test/".into(),
            title: "k".into(),
            keyword: kw.map(Into::into),
            ..Default::default()
        };
        let d = dedupe(vec![mk(None), mk(Some("first")), mk(Some("second"))]);
        assert_eq!(d.bookmarks[0].keyword.as_deref(), Some("first"));
    }

    #[test]
    fn bookmarklets_counted_in_output_only() {
        let mk = |url: &str| Bookmark {
            url: url.into(),
            title: "t".into(),
            ..Default::default()
        };
        let d = dedupe(vec![
            mk("javascript:a()"),
            mk("javascript:a()"),
            mk("javascript:b()"),
        ]);
        assert_eq!((d.merged, d.bookmarklets), (1, 2));
    }
}

//! User URL rules (`--rules FILE`, ADR-14): a matching URL goes to the rule's own
//! category, and the model picks one of the rule's subcategories.
//!
//! ```json
//! [{ "category": "GitHub", "match": ["github.com"],
//!    "subcategories": { "Skills": "agent skills, Claude skills, MCP servers" } }]
//! ```

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use anyhow::{bail, Context};
use serde::Deserialize;
use url::Url;

#[derive(Debug, PartialEq)]
pub struct Rule {
    pub category: String,
    /// `(host, path prefix)`, both lowercase; the prefix is `""` or starts with `/`.
    pub patterns: Vec<(String, String)>,
    /// `(name, description)`; empty = no subcategory, the category stays flat.
    pub subcategories: Vec<(String, String)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRule {
    category: String,
    #[serde(rename = "match")]
    patterns: Vec<String>,
    #[serde(default)]
    subcategories: BTreeMap<String, String>,
}

pub fn load(path: &Path) -> anyhow::Result<Vec<Rule>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read rules file {}", path.display()))?;
    parse(&text).with_context(|| format!("rules file {}", path.display()))
}

pub fn parse(text: &str) -> anyhow::Result<Vec<Rule>> {
    let raw: Vec<RawRule> = serde_json::from_str(text)?;
    let mut seen = HashSet::new();
    raw.into_iter()
        .map(|r| {
            let category = r.category.trim().to_string();
            if category.is_empty() {
                bail!("a rule has an empty \"category\"");
            }
            if !seen.insert(category.clone()) {
                bail!("category {category:?} appears in more than one rule");
            }
            if r.patterns.is_empty() {
                bail!("rule {category:?} has no \"match\" patterns");
            }
            let patterns = r
                .patterns
                .iter()
                .map(|p| pattern(p).with_context(|| format!("rule {category:?}")))
                .collect::<anyhow::Result<_>>()?;
            let mut subcategories = Vec::new();
            for (name, desc) in r.subcategories {
                let (name, desc) = (name.trim().to_string(), desc.trim().to_string());
                if name.is_empty() || desc.is_empty() {
                    bail!("rule {category:?}: every subcategory needs a name and a description");
                }
                subcategories.push((name, desc));
            }
            Ok(Rule {
                category,
                patterns,
                subcategories,
            })
        })
        .collect()
}

/// `host` or `host/path/prefix`; `www.` and a trailing `/` are ignored.
fn pattern(p: &str) -> anyhow::Result<(String, String)> {
    let p = p.trim().to_ascii_lowercase();
    if p.contains("://") || p.contains(char::is_whitespace) {
        bail!("pattern {p:?}: write a host or host/path, without scheme or spaces");
    }
    let (host, path) = p
        .split_once('/')
        .map_or((p.as_str(), ""), |(h, rest)| (h, rest));
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host.is_empty() || !host.contains('.') {
        bail!("pattern {p:?}: needs a host like github.com");
    }
    let path = path.trim_end_matches('/');
    let path = if path.is_empty() {
        String::new()
    } else {
        format!("/{path}")
    };
    Ok((host.to_string(), path))
}

/// Index of the first rule matching `url`: same host or a subdomain of it, and the
/// path equal to the prefix or below it (`/datasets` matches `/datasets/x`, not `/datasetsx`).
pub fn find(rules: &[Rule], url: &str) -> Option<usize> {
    let u = Url::parse(url).ok()?;
    let host = u.host_str()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let path = u.path().to_ascii_lowercase();
    rules.iter().position(|r| {
        r.patterns.iter().any(|(h, prefix)| {
            let host_ok = host
                .strip_suffix(h.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
            let path_ok = path
                .strip_prefix(prefix.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
            host_ok && path_ok
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"[
        {"category": "GitHub", "match": ["github.com"],
         "subcategories": {"Skills": "agent skills, MCP servers", "Utilities": "cli tools"}},
        {"category": "HF Datasets", "match": ["https-less.example", "HuggingFace.co/datasets/"]}
    ]"#;

    #[test]
    fn parses_and_normalises() {
        let r = parse(GOOD).unwrap();
        assert_eq!(r[0].category, "GitHub");
        assert_eq!(r[0].patterns, [("github.com".into(), String::new())]);
        assert_eq!(r[0].subcategories.len(), 2);
        assert_eq!(
            r[1].patterns[1],
            ("huggingface.co".into(), "/datasets".into())
        );
        assert!(r[1].subcategories.is_empty());
    }

    #[test]
    fn find_matches_host_subdomain_www_and_path_prefix() {
        let r = parse(GOOD).unwrap();
        assert_eq!(find(&r, "https://github.com/owner/repo"), Some(0));
        assert_eq!(find(&r, "https://www.GitHub.com/x"), Some(0));
        assert_eq!(find(&r, "https://gist.github.com/x"), Some(0));
        assert_eq!(find(&r, "https://notgithub.com/x"), None);
        assert_eq!(find(&r, "https://owner.github.io/"), None);
        assert_eq!(find(&r, "https://huggingface.co/datasets/a/b"), Some(1));
        assert_eq!(find(&r, "https://huggingface.co/datasets"), Some(1));
        assert_eq!(find(&r, "https://huggingface.co/datasetsx"), None);
        assert_eq!(find(&r, "https://huggingface.co/models/a"), None);
        assert_eq!(find(&r, "not a url"), None);
    }

    #[test]
    fn rejects_bad_rules() {
        for (bad, why) in [
            (r#"[{"category": "", "match": ["a.com"]}]"#, "empty"),
            (r#"[{"category": "A", "match": []}]"#, "no \"match\""),
            (
                r#"[{"category": "A", "match": ["https://a.com"]}]"#,
                "without scheme",
            ),
            (
                r#"[{"category": "A", "match": ["localhost"]}]"#,
                "needs a host",
            ),
            (
                r#"[{"category": "A", "match": ["a.com"]}, {"category": "A", "match": ["b.com"]}]"#,
                "more than one rule",
            ),
            (
                r#"[{"category": "A", "match": ["a.com"], "subcategories": {"S": " "}}]"#,
                "a name and a description",
            ),
            (
                r#"[{"category": "A", "match": ["a.com"], "typo": 1}]"#,
                "unknown field",
            ),
        ] {
            let err = format!("{:#}", parse(bad).unwrap_err());
            assert!(err.contains(why), "{bad}: {err}");
        }
    }
}

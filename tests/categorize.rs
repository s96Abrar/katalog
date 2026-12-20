use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use katalog::categorize::{categorize, rules::by_domain, taxonomy::CATEGORIES};
use katalog::model::Bookmark;

/// Lines of the `## <heading>` section of docs/sdlc/taxonomy.md that start with `prefix`.
fn doc_rows(heading: &str, prefix: char) -> Vec<Vec<String>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/sdlc/taxonomy.md");
    let text = fs::read_to_string(path).expect("taxonomy.md exists");
    let mut in_section = false;
    let mut rows = Vec::new();
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            in_section = h.trim() == heading;
            continue;
        }
        if in_section && line.starts_with(prefix) {
            let cells = line
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            rows.push(cells);
        }
    }
    rows
}

/// Domain rules from the doc, skipping the header row and separator.
fn doc_rules() -> Vec<(String, String)> {
    doc_rows("Domain rules", '|')
        .into_iter()
        .filter(|c| c[0] != "Host" && !c[0].starts_with("---"))
        .map(|c| (c[0].clone(), c[1].clone()))
        .collect()
}

fn bm(url: &str) -> Bookmark {
    Bookmark {
        url: url.into(),
        title: "t".into(),
        ..Default::default()
    }
}

#[test]
fn every_doc_rule_maps_to_its_category() {
    let rules = doc_rules();
    assert!(rules.len() > 50, "parsed {} rules", rules.len());
    for (host, cat) in &rules {
        let url = format!("https://{host}/some/path");
        assert_eq!(by_domain(&url), Some(cat.as_str()), "{host}");
    }
}

#[test]
fn www_prefix_and_subdomains_match() {
    assert_eq!(by_domain("https://www.docs.rs/x"), Some("Development"));
    assert_eq!(by_domain("https://music.apple.com/x"), Some("Music"));
    assert_eq!(by_domain("https://foo.netflix.com"), Some("Movies & TV"));
    assert_eq!(by_domain("https://WWW.Netflix.COM/"), Some("Movies & TV"));
}

#[test]
fn non_matches() {
    assert_eq!(by_domain("https://gist.github.com/x"), None);
    assert_eq!(by_domain("https://github.com/x"), None);
    assert_eq!(by_domain("https://notnetflix.com"), None);
    assert_eq!(by_domain("https://apple.com/music"), None);
    assert_eq!(by_domain("not a url"), None);
}

#[test]
fn categories_match_doc() {
    let rows = doc_rows("Categories", '|');
    let rows: Vec<(String, String)> = rows
        .into_iter()
        .filter(|c| c[0] != "Name" && !c[0].starts_with("---"))
        .map(|c| (c[0].clone(), c[1].clone()))
        .collect();
    assert_eq!(CATEGORIES.len(), 21);
    assert_eq!(rows.len(), CATEGORIES.len());
    for ((n, d), (dn, dd)) in CATEGORIES.iter().zip(rows.iter()) {
        assert_eq!(*n, dn.as_str());
        assert_eq!(*d, dd.as_str());
    }
}

#[test]
fn categorize_sets_rule_hits_and_fallback() {
    let mut v = vec![bm("https://docs.rs/serde"), bm("https://example.org/")];
    categorize(&mut v, false, false, None, &[]).unwrap();
    assert_eq!(v[0].category.as_deref(), Some("Development"));
    assert_eq!(v[1].category.as_deref(), Some("Uncategorized"));
}

#[test]
fn cli_no_model_categorises_fixture() {
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chrome_export.html");
    let out = Command::cargo_bin("katalog")
        .unwrap()
        .arg("--no-model")
        .arg(fixture)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let mut doc: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let got: Vec<Bookmark> = serde_json::from_value(doc["bookmarks"].take()).unwrap();
    assert!(!got.is_empty());
    assert!(got
        .iter()
        .any(|b| b.url.starts_with("https://docs.rs/")
            && b.category.as_deref() == Some("Development")));
    for b in &got {
        let want = by_domain(&b.url).unwrap_or("Uncategorized");
        assert_eq!(b.category.as_deref(), Some(want), "{}", b.url);
    }
}

#[test]
fn user_rule_beats_built_in_rule_and_stays_flat_without_model() {
    let rules = katalog::categorize::custom::parse(
        r#"[{"category": "GitLab", "match": ["gitlab.com"],
             "subcategories": {"Tools": "developer tools"}}]"#,
    )
    .unwrap();
    let mut v = vec![bm("https://gitlab.com/o/r"), bm("https://docs.rs/serde")];
    categorize(&mut v, false, false, None, &rules).unwrap();
    assert_eq!(v[0].category.as_deref(), Some("GitLab"));
    assert_eq!(v[0].subcategory, None);
    assert_eq!(v[1].category.as_deref(), Some("Development"));
}

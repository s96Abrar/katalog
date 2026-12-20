#[allow(dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use common::expected;
use katalog::model::Bookmark;
use katalog::readers::html::read;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use serde_json::Value;

fn katalog() -> Command {
    Command::cargo_bin("katalog").unwrap()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Empty scratch directory under the system temp dir, unique per test.
fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("katalog-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn json_bookmarks(stdout: &[u8]) -> Vec<Bookmark> {
    let doc: Value = serde_json::from_slice(stdout).unwrap();
    assert_eq!(doc["katalog"], 1);
    serde_json::from_value(doc["bookmarks"].clone()).unwrap()
}

fn sorted(mut v: Vec<Bookmark>) -> Vec<Bookmark> {
    v.sort_by(|a, b| (&a.url, &a.title).cmp(&(&b.url, &b.title)));
    v
}

#[test]
fn help_exits_zero_and_mentions_group() {
    katalog()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("--group"));
}

#[test]
fn no_args_exits_two() {
    katalog().assert().code(2);
}

#[test]
fn html_fixture_to_json_stdout() {
    let out = katalog()
        .arg("--no-model")
        .arg(fixture("chrome_export.html"))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(json_bookmarks(&out).len(), expected("chrome_export").len());
}

#[test]
fn default_group_categorises_by_rules_and_sorts() {
    let out = katalog()
        .arg("--no-model")
        .arg(fixture("chrome_export.html"))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let got = json_bookmarks(&out);
    assert!(!got.is_empty());
    for b in &got {
        let want = katalog::categorize::rules::by_domain(&b.url).unwrap_or("Uncategorized");
        assert_eq!(b.category.as_deref(), Some(want), "{}", b.url);
    }
    let keys: Vec<_> = got
        .iter()
        .map(|b| {
            (
                b.category.clone(),
                b.subcategory.clone(),
                std::cmp::Reverse(b.added),
                b.url.clone(),
            )
        })
        .collect();
    assert!(keys.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn output_html_rereads_to_same_bookmarks() {
    let dir = scratch("roundtrip");
    let out = dir.join("out.html");
    katalog()
        .args(["--group", "folder", "-o"])
        .arg(&out)
        .arg(fixture("chrome_export.html"))
        .assert()
        .success();
    let text = fs::read_to_string(&out).unwrap();
    assert_eq!(
        sorted(read(&text).unwrap()),
        sorted(expected("chrome_export"))
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn content_is_sniffed_not_extension() {
    let dir = scratch("sniff");
    let copy = dir.join("x.txt");
    fs::copy(fixture("chrome_export.html"), &copy).unwrap();
    let out = katalog()
        .arg("--no-model")
        .arg(&copy)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(json_bookmarks(&out).len(), expected("chrome_export").len());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unknown_format_exits_one_and_names_path() {
    let dir = scratch("unknown");
    let notes = dir.join("notes.txt");
    fs::write(&notes, "just some notes\n").unwrap();
    katalog()
        .arg(&notes)
        .assert()
        .code(1)
        .stderr(contains("notes.txt"))
        .stderr(contains("unrecognised bookmark format"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn one_bad_input_fails_whole_run() {
    let dir = scratch("mixed");
    let notes = dir.join("notes.txt");
    fs::write(&notes, "just some notes\n").unwrap();
    katalog()
        .arg(fixture("chrome_export.html"))
        .arg(&notes)
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("notes.txt"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn empty_html_gives_empty_json_list() {
    let dir = scratch("empty");
    let empty = dir.join("empty.html");
    fs::write(&empty, "<DL><p></DL><p>").unwrap();
    let out = katalog()
        .arg("--no-model")
        .arg(&empty)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(json_bookmarks(&out).is_empty());
    let _ = fs::remove_dir_all(&dir);
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn existing_output_without_force_is_refused_and_untouched() {
    let dir = scratch("noforce");
    let out = dir.join("out.json");
    fs::write(&out, "keep me").unwrap();
    katalog()
        .arg("--no-model")
        .arg("-o")
        .arg(&out)
        .arg(fixture("chrome_export.html"))
        .assert()
        .code(1)
        .stderr(contains("output exists:"))
        .stderr(contains("hint: pass --force to overwrite"));
    assert_eq!(fs::read_to_string(&out).unwrap(), "keep me");
    assert_eq!(file_names(&dir), vec!["out.json"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn force_overwrites_existing_output() {
    let dir = scratch("force");
    let out = dir.join("out.json");
    fs::write(&out, "old").unwrap();
    katalog()
        .arg("--no-model")
        .arg("--force")
        .arg("-o")
        .arg(&out)
        .arg(fixture("chrome_export.html"))
        .assert()
        .success();
    let text = fs::read_to_string(&out).unwrap();
    assert_eq!(
        json_bookmarks(text.as_bytes()).len(),
        expected("chrome_export").len()
    );
    assert_eq!(file_names(&dir), vec!["out.json"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn output_equal_to_input_is_refused_in_any_spelling() {
    let dir = scratch("selfinput");
    let input = dir.join("in.html");
    fs::copy(fixture("chrome_export.html"), &input).unwrap();
    let before = fs::read(&input).unwrap();
    katalog()
        .current_dir(&dir)
        .args(["--force", "-o", "in.html"])
        .arg(&input)
        .assert()
        .code(1)
        .stderr(contains("output is also an input"));
    assert_eq!(fs::read(&input).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn failed_run_leaves_no_output_and_no_temp_file() {
    let dir = scratch("failclean");
    let notes = dir.join("notes.txt");
    fs::write(&notes, "just some notes\n").unwrap();
    let out = dir.join("out.html");
    katalog()
        .arg("-o")
        .arg(&out)
        .arg(fixture("chrome_export.html"))
        .arg(&notes)
        .assert()
        .code(1);
    assert_eq!(file_names(&dir), vec!["notes.txt"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn summary_counts_duplicates_and_skips() {
    katalog()
        .arg("--no-model")
        .arg(fixture("dedupe.html"))
        .assert()
        .success()
        .stderr(contains("merged 13 duplicates"))
        .stderr(contains("skipped 3"));
}

#[test]
fn no_color_env_keeps_stderr_plain() {
    katalog()
        .env("NO_COLOR", "1")
        .arg("--no-model")
        .arg(fixture("dedupe.html"))
        .assert()
        .success()
        .stderr(contains("katalog ▸ read"))
        .stderr(predicates::str::contains("\x1b").not());
}

#[test]
fn quiet_prints_nothing_on_success() {
    katalog()
        .arg("--no-model")
        .arg("-q")
        .arg(fixture("dedupe.html"))
        .assert()
        .success()
        .stderr("");
}

#[test]
fn proxy_needs_fetch_and_a_valid_url() {
    katalog()
        .args(["--proxy", "socks5h://127.0.0.1:1080"])
        .arg(fixture("chrome_export.html"))
        .assert()
        .code(2);
    katalog()
        .args(["--fetch", "--proxy", "ftp://x"])
        .arg(fixture("chrome_export.html"))
        .assert()
        .code(1)
        .stderr(predicates::str::contains("--proxy ftp://x"));
}

#[test]
fn rules_file_puts_matching_urls_in_own_category() {
    let dir = scratch("rules");
    let rules = dir.join("rules.json");
    fs::write(
        &rules,
        r#"[{"category": "GitHub", "match": ["github.com"]}]"#,
    )
    .unwrap();
    let out = katalog()
        .arg("--no-model")
        .arg("--rules")
        .arg(&rules)
        .arg(fixture("chrome_export.html"))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let got = json_bookmarks(&out);
    let gh: Vec<_> = got
        .iter()
        .filter(|b| b.url.contains("github.com"))
        .collect();
    assert!(!gh.is_empty());
    assert!(gh.iter().all(|b| b.category.as_deref() == Some("GitHub")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bad_rules_file_and_folder_group_are_errors() {
    let dir = scratch("badrules");
    let rules = dir.join("rules.json");
    fs::write(
        &rules,
        r#"[{"category": "GitHub", "match": ["https://github.com"]}]"#,
    )
    .unwrap();
    katalog()
        .arg("--rules")
        .arg(&rules)
        .arg(fixture("chrome_export.html"))
        .assert()
        .code(1)
        .stderr(predicates::str::contains("rules.json"))
        .stderr(predicates::str::contains("without scheme"));
    katalog()
        .args(["--group", "folder", "--rules"])
        .arg(&rules)
        .arg(fixture("chrome_export.html"))
        .assert()
        .code(1)
        .stderr(predicates::str::contains("--rules needs --group category"));
    let _ = fs::remove_dir_all(&dir);
}

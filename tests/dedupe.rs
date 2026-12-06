#[allow(dead_code)] // this file uses only `fixture`
mod common;

use std::path::PathBuf;

use common::fixture;
use katalog::dedupe::{dedupe, key, Key};
use katalog::model::Bookmark;
use katalog::readers::html::read;

fn norm(url: &str) -> String {
    match key(url) {
        Key::Norm(s) => s,
        other => panic!("{url}: expected Norm, got {other:?}"),
    }
}

#[test]
fn skipped_schemes() {
    for u in [
        "place:sort=8",
        "chrome://settings/",
        "EDGE://x",
        "about:blank",
        "moz-extension://abc/p.html",
        "view-source:https://a.test/",
    ] {
        assert_eq!(key(u), Key::Skip, "{u}");
    }
}

#[test]
fn exact_schemes() {
    assert_eq!(
        key("javascript:alert(1)"),
        Key::Exact("javascript:alert(1)".into())
    );
    assert_eq!(
        key("data:text/plain,hi"),
        Key::Exact("data:text/plain,hi".into())
    );
    assert_eq!(key("mailto:a@b.test"), Key::Exact("mailto:a@b.test".into()));
    assert_eq!(key("tel:+123"), Key::Exact("tel:+123".into()));
    assert_eq!(key("file:///tmp/x"), Key::Exact("file:///tmp/x".into()));
}

#[test]
fn unparseable_is_exact_trimmed() {
    assert_eq!(key("  not a url  "), Key::Exact("not a url".into()));
}

#[test]
fn scheme_ignored_and_host_case_and_www() {
    assert_eq!(norm("http://www.Example.com/a"), "example.com/a");
    assert_eq!(norm("https://example.com/a"), norm("http://example.com/a"));
}

#[test]
fn port_only_when_non_default() {
    assert_eq!(norm("https://example.net:443/a"), "example.net/a");
    assert_eq!(norm("https://example.net:8443/a"), "example.net:8443/a");
    assert_ne!(
        norm("https://example.net:8443/a"),
        norm("https://example.net/a")
    );
}

#[test]
fn path_trailing_slash_and_case() {
    assert_eq!(norm("https://a.test/x/"), "a.test/x");
    assert_eq!(norm("https://a.test/x"), "a.test/x");
    assert_eq!(norm("https://a.test/"), "a.test/");
    assert_eq!(norm("https://a.test"), "a.test/");
    assert_ne!(norm("https://e.test/Page"), norm("https://e.test/page"));
    assert_ne!(norm("https://e.test/a/b"), norm("https://e.test/a"));
}

#[test]
fn tracking_params_dropped() {
    assert_eq!(
        norm("https://n.test/a?utm_source=x&utm_medium=y"),
        "n.test/a"
    );
    assert_eq!(norm("https://b.test/p?fbclid=abc"), "b.test/p");
    assert_eq!(norm("https://ex.com/a?srsltid=1&q=2"), "ex.com/a?q=2");
    assert_eq!(norm("https://ex.com/?ref=hn"), "ex.com/?ref=hn");
}

#[test]
fn query_sorted_and_significant_params_kept() {
    assert_eq!(
        norm("https://s.test/p?b=1&a=2"),
        norm("https://s.test/p?a=2&b=1")
    );
    assert_eq!(norm("https://s.test/p?b=1&a=2"), "s.test/p?a=2&b=1");
    assert_ne!(
        norm("https://shop.test/q?id=5"),
        norm("https://shop.test/q?id=6")
    );
}

#[test]
fn si_dropped_only_on_video_hosts() {
    assert_eq!(
        norm("https://www.youtube.com/watch?v=abc&si=XYZ"),
        "youtube.com/watch?v=abc"
    );
    assert_eq!(norm("https://youtu.be/abc?si=1"), "youtu.be/abc");
    assert_eq!(
        norm("https://open.spotify.com/t?si=1"),
        "open.spotify.com/t"
    );
    assert_eq!(norm("https://spotify.test/x?si=1"), "spotify.test/x?si=1");
    assert_ne!(
        norm("https://spotify.test/x?si=1"),
        norm("https://spotify.test/x")
    );
}

#[test]
fn fragments() {
    assert_eq!(norm("https://docs.test/guide#"), "docs.test/guide");
    assert_eq!(norm("https://docs.test/x#:~:text=hello"), "docs.test/x");
    assert_ne!(
        norm("https://github.com/o/r/blob/main/f.rs#L10"),
        norm("https://github.com/o/r/blob/main/f.rs#L20")
    );
    assert_ne!(
        norm("https://app.test/#/inbox"),
        norm("https://app.test/#/sent")
    );
    assert_eq!(norm("https://app.test/#/inbox"), "app.test/#/inbox");
}

#[test]
fn scheme_case_for_exact_and_skip() {
    assert_eq!(key("JavaScript:x()"), Key::Exact("JavaScript:x()".into()));
    assert_eq!(
        key("HTTPS://Example.ORG/Path"),
        Key::Norm("example.org/Path".into())
    );
}

#[test]
fn dedupe_fixture_matches_expected() {
    let input = read(&String::from_utf8_lossy(&fixture("dedupe.html"))).expect("fixture parses");
    let d = dedupe(input);
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/expected/dedupe.json");
    let exp: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).expect("expected exists")).expect("json");
    let bookmarks: Vec<Bookmark> =
        serde_json::from_value(exp["bookmarks"].clone()).expect("bookmark array");
    assert_eq!(d.bookmarks, bookmarks);
    assert_eq!(d.merged as u64, exp["merged"].as_u64().expect("merged"));
    assert_eq!(d.skipped as u64, exp["skipped"].as_u64().expect("skipped"));
    assert_eq!(
        d.bookmarklets as u64,
        exp["bookmarklets"].as_u64().expect("bookmarklets")
    );
}

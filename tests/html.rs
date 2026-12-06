mod common;

use common::{expected, fixture};
use katalog::model::Bookmark;
use katalog::readers::html::read;
use katalog::writers::html::write;

fn read_fixture(name: &str) -> Vec<Bookmark> {
    read(&String::from_utf8_lossy(&fixture(name))).expect("fixture parses")
}

// The writer groups by folder, so compare as sorted lists.
fn sorted(mut v: Vec<Bookmark>) -> Vec<Bookmark> {
    v.sort_by(|a, b| (&a.url, &a.title).cmp(&(&b.url, &b.title)));
    v
}

fn written(bookmarks: &[Bookmark]) -> String {
    let mut buf = Vec::new();
    write(bookmarks, false, &mut buf).expect("write to Vec");
    String::from_utf8(buf).expect("writer emits UTF-8")
}

#[test]
fn fixtures_match_expected_json() {
    for name in ["chrome_export", "firefox_export", "safari_export"] {
        let html = format!("{name}.html");
        assert_eq!(read_fixture(&html), expected(name), "{name}");
    }
}

#[test]
fn round_trip_keeps_expected_bookmarks() {
    for name in ["chrome_export", "firefox_export", "safari_export"] {
        let list = expected(name);
        let back = read(&written(&list)).expect("written output parses");
        assert_eq!(sorted(back), sorted(list), "{name}");
    }
}

#[test]
fn title_special_chars_survive() {
    let b = Bookmark {
        url: "https://a.example/?x=1&y=2".into(),
        title: r#"a <b> & "c""#.into(),
        folder: vec!["Other".into()],
        sources: vec!["html".into()],
        ..Default::default()
    };
    assert_eq!(read(&written(std::slice::from_ref(&b))).unwrap(), vec![b]);
}

#[test]
fn newline_in_title_stays_on_one_line() {
    let b = Bookmark {
        url: "https://a.example/".into(),
        title: "a\nb\tc".into(),
        folder: vec!["Other".into()],
        ..Default::default()
    };
    let out = written(std::slice::from_ref(&b));
    assert!(out.contains(">a b c</A>"), "{out}");
    assert_eq!(read(&out).unwrap()[0].title, "a b c");
}

#[test]
fn malformed_input_never_panics() {
    let _ = read("<DL><DL><A HREF=\"x\">");
    let _ = read("</DL></DL></H3><A HREF=\"");
    let noise: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let _ = read(&String::from_utf8_lossy(&noise));
}

#[test]
fn depth_limit_is_64() {
    assert!(read(&"<DL>".repeat(64)).is_ok());
    assert!(read(&"<DL>".repeat(65)).is_err());
}

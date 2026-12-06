mod common;

use common::{expected, fixture};
use katalog::readers::chrome::read;
use katalog::readers::html;

fn pairs(v: &[katalog::model::Bookmark]) -> Vec<(String, Vec<String>)> {
    let mut p: Vec<_> = v
        .iter()
        .map(|b| (b.url.clone(), b.folder.clone()))
        .collect();
    p.sort();
    p
}

#[test]
fn fixture_matches_expected_json() {
    let got = read(&fixture("chrome_Bookmarks.json")).expect("fixture parses");
    assert_eq!(got, expected("chrome_Bookmarks"));
}

#[test]
fn url_folder_pairs_match_html_export() {
    let json = read(&fixture("chrome_Bookmarks.json")).unwrap();
    let html = html::read(&String::from_utf8_lossy(&fixture("chrome_export.html"))).unwrap();
    assert_eq!(pairs(&json), pairs(&html));
}

#[test]
fn synced_root_maps_to_mobile() {
    let json = br#"{"roots":{"bookmark_bar":{"type":"folder","children":[]},
        "synced":{"type":"folder","children":[
            {"type":"url","name":"Phone","url":"https://m.example/","date_added":"13345678901000000"}]}}}"#;
    let got = read(json).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].folder, vec!["Mobile"]);
    assert_eq!(got[0].added, Some(1_701_205_301));
    assert_eq!(got[0].sources, vec!["chrome"]);
}

#[test]
fn missing_synced_and_extra_keys_are_ok() {
    let json =
        br#"{"checksum":"x","version":1,"roots":{"bookmark_bar":{"type":"folder","children":[
        {"type":"url","name":"A","url":"https://a.example/","date_added":"0"}]},
        "sync_transaction_version":"7","other":{"type":"folder","children":[]}}}"#;
    let got = read(json).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].folder, vec!["Toolbar"]);
    assert_eq!(got[0].added, None);
}

#[test]
fn unknown_and_bad_dates_are_none() {
    let json = br#"{"roots":{"other":{"type":"folder","children":[
        {"type":"url","name":"A","url":"https://a.example/"},
        {"type":"url","name":"B","url":"https://b.example/","date_added":"soon"},
        {"type":"url","name":"C","url":"https://c.example/","date_added":"-5"}]}}}"#;
    let got = read(json).unwrap();
    assert_eq!(got.len(), 3);
    assert!(got.iter().all(|b| b.added.is_none()));
    assert!(got.iter().all(|b| b.folder == ["Other"]));
}

#[test]
fn wrong_shape_is_err() {
    assert!(read(br#"{"roots": 5}"#).is_err());
    assert!(read(b"not json").is_err());
}

#[test]
fn folder_depth_limit_is_err() {
    let deep = format!(
        r#"{{"roots":{{"other":{{"type":"folder","children":[{}]}}}}}}"#,
        r#"{"type":"folder","name":"f","children":["#.repeat(70)
    );
    assert!(read(deep.as_bytes()).is_err());
}

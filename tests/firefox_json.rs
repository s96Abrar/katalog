mod common;

use common::{expected, fixture};
use katalog::readers::firefox_json::{read_json, read_lz4};

const MAGIC: &[u8] = b"mozLz40\0";

fn lz4_file(json: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend(lz4_flex::block::compress(json));
    out
}

#[test]
fn fixture_matches_expected_json() {
    let got = read_json(&fixture("firefox_backup.json")).expect("fixture parses");
    assert_eq!(got, expected("firefox_backup"));
}

#[test]
fn jsonlz4_round_trip_matches_expected_json() {
    let json = fixture("firefox_backup.json");
    let got = read_lz4(&lz4_file(&json)).expect("lz4 parses");
    assert_eq!(got, expected("firefox_backup"));
}

#[test]
fn truncated_lz4_is_err() {
    let file = lz4_file(&fixture("firefox_backup.json"));
    assert!(read_lz4(&file[..12]).is_err());
    assert!(read_lz4(&file[..file.len() / 2]).is_err());
    assert!(read_lz4(&file[..10]).is_err());
}

#[test]
fn declared_size_over_limit_is_err() {
    let mut file = MAGIC.to_vec();
    file.extend_from_slice(&(1024u32 * 1024 * 1024).to_le_bytes());
    file.extend(lz4_flex::block::compress(b"{}"));
    assert!(read_lz4(&file).is_err());
}

#[test]
fn wrong_magic_is_err() {
    let mut file = lz4_file(&fixture("firefox_backup.json"));
    file[0] = b'X';
    assert!(read_lz4(&file).is_err());
    assert!(read_lz4(b"").is_err());
}

#[test]
fn declared_size_mismatch_is_err() {
    let json = fixture("firefox_backup.json");
    let mut file = MAGIC.to_vec();
    file.extend_from_slice(&((json.len() as u32) + 1).to_le_bytes());
    file.extend(lz4_flex::block::compress(&json));
    assert!(read_lz4(&file).is_err());
}

#[test]
fn folder_depth_limit_is_err() {
    let deep = format!(
        r#"{{"type":"text/x-moz-place-container","root":"placesRoot","children":[{}]}}"#,
        r#"{"type":"text/x-moz-place-container","title":"f","children":["#.repeat(70)
            + &"]}".repeat(70)
    );
    assert!(read_json(deep.as_bytes()).is_err());
}

#[test]
fn null_title_and_separators_are_ok() {
    let json = br#"{"type":"text/x-moz-place-container","root":"placesRoot","children":[
        {"type":"text/x-moz-place-container","root":"unfiledBookmarksFolder","title":null,"children":[
            {"type":"text/x-moz-place-separator"},
            {"type":"text/x-moz-place","uri":"https://a.example/","title":null,"tags":" b, ,a ","keyword":""}]}]}"#;
    let got = read_json(json).expect("parses");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].title, "");
    assert_eq!(got[0].tags, vec!["a", "b"]);
    assert_eq!(got[0].keyword, None);
    assert_eq!(got[0].folder, vec!["Other"]);
    assert_eq!(got[0].sources, vec!["firefox"]);
}

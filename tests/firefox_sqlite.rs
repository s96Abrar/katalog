use std::fs;
use std::path::{Path, PathBuf};

use katalog::model::Bookmark;
use katalog::readers::firefox_sqlite::read;
use rusqlite::Connection;
use tempfile::TempDir;

const TABLES: &str = "
CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT, title TEXT);
CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER,
    position INTEGER, title TEXT, dateAdded INTEGER, guid TEXT);
";

const KEYWORDS: &str = "
CREATE TABLE moz_keywords (id INTEGER PRIMARY KEY, keyword TEXT, place_id INTEGER);
";

const ROOTS: &str = "
INSERT INTO moz_bookmarks VALUES (1, 2, NULL, 0, 0, '', NULL, 'root________');
INSERT INTO moz_bookmarks VALUES (2, 2, NULL, 1, 0, 'menu', NULL, 'menu________');
INSERT INTO moz_bookmarks VALUES (3, 2, NULL, 1, 1, 'toolbar', NULL, 'toolbar_____');
INSERT INTO moz_bookmarks VALUES (4, 2, NULL, 1, 2, 'unfiled', NULL, 'unfiled_____');
INSERT INTO moz_bookmarks VALUES (5, 2, NULL, 1, 3, 'mobile', NULL, 'mobile______');
INSERT INTO moz_bookmarks VALUES (6, 2, NULL, 1, 4, 'tags', NULL, 'tags________');
";

const PLACES: &str = "
INSERT INTO moz_places VALUES (1, 'https://example.com/a', 'Example A');
INSERT INTO moz_places VALUES (2, 'https://example.com/b', 'Place B');
INSERT INTO moz_places VALUES (3, 'https://dev.example.org/', 'Dev');
INSERT INTO moz_places VALUES (4, 'place:sort=8&maxResults=10', 'Recent');
";

fn bm(url: &str, title: &str, folder: &[&str]) -> Bookmark {
    Bookmark {
        url: url.into(),
        title: title.into(),
        folder: folder.iter().map(|s| s.to_string()).collect(),
        sources: vec!["firefox".into()],
        ..Default::default()
    }
}

/// Creates `dir/places.sqlite` with the given tables and extra SQL; returns its path.
fn write_db(dir: &Path, with_keywords: bool, extra: &str) -> PathBuf {
    let path = dir.join("places.sqlite");
    let conn = Connection::open(&path).unwrap();
    let keywords = if with_keywords { KEYWORDS } else { "" };
    conn.execute_batch(&format!("{TABLES}{keywords}{ROOTS}{PLACES}{extra}"))
        .unwrap();
    path
}

fn read_path(path: &Path) -> anyhow::Result<Vec<Bookmark>> {
    read(&fs::read(path).unwrap(), path)
}

#[test]
fn roots_map_to_canonical_folders_in_order() {
    let dir = TempDir::new().unwrap();
    let path = write_db(
        dir.path(),
        true,
        "
        INSERT INTO moz_bookmarks VALUES (13, 1, 4, 5, 0, 'M', NULL, 'g4');
        INSERT INTO moz_bookmarks VALUES (12, 1, 3, 4, 0, NULL, NULL, 'g3');
        INSERT INTO moz_bookmarks VALUES (11, 1, 2, 3, 0, 'B', 0, 'g2');
        INSERT INTO moz_bookmarks VALUES (10, 1, 1, 2, 0, 'A', 1700000000000000, 'g1');
        ",
    );
    let mut expected = vec![
        bm("https://example.com/a", "A", &["Menu"]),
        bm("https://example.com/b", "B", &["Toolbar"]),
        bm("https://dev.example.org/", "Dev", &["Other"]),
        bm("place:sort=8&maxResults=10", "M", &["Mobile"]),
    ];
    expected[0].added = Some(1_700_000_000);
    assert_eq!(read_path(&path).unwrap(), expected);
}

#[test]
fn nested_folder_is_walked_and_separators_ignored() {
    let dir = TempDir::new().unwrap();
    let path = write_db(
        dir.path(),
        true,
        "
        INSERT INTO moz_bookmarks VALUES (10, 1, 1, 2, 0, 'A', NULL, 'g1');
        INSERT INTO moz_bookmarks VALUES (20, 2, NULL, 2, 1, '  Dev  ', NULL, 'f1');
        INSERT INTO moz_bookmarks VALUES (21, 3, NULL, 2, 2, NULL, NULL, 's1');
        INSERT INTO moz_bookmarks VALUES (22, 1, 3, 20, 0, 'in dev', NULL, 'g5');
        ",
    );
    assert_eq!(
        read_path(&path).unwrap(),
        vec![
            bm("https://example.com/a", "A", &["Menu"]),
            bm("https://dev.example.org/", "in dev", &["Menu", "Dev"]),
        ]
    );
}

#[test]
fn tags_come_from_tag_folders_and_tag_tree_rows_are_not_bookmarks() {
    let dir = TempDir::new().unwrap();
    let path = write_db(
        dir.path(),
        true,
        "
        INSERT INTO moz_bookmarks VALUES (10, 1, 1, 2, 0, 'A', NULL, 'g1');
        INSERT INTO moz_bookmarks VALUES (30, 2, NULL, 6, 0, 'zeta', NULL, 't1');
        INSERT INTO moz_bookmarks VALUES (31, 2, NULL, 6, 1, 'alpha', NULL, 't2');
        INSERT INTO moz_bookmarks VALUES (32, 1, 1, 30, 0, 'x', NULL, 't3');
        INSERT INTO moz_bookmarks VALUES (33, 1, 3, 31, 0, NULL, NULL, 't4');
        INSERT INTO moz_bookmarks VALUES (34, 1, 1, 31, 1, 'y', NULL, 't5');
        ",
    );
    let mut a = bm("https://example.com/a", "A", &["Menu"]);
    a.tags = vec!["alpha".into(), "zeta".into()];
    assert_eq!(read_path(&path).unwrap(), vec![a]);
}

#[test]
fn keyword_is_attached_by_place() {
    let dir = TempDir::new().unwrap();
    let path = write_db(
        dir.path(),
        true,
        "
        INSERT INTO moz_bookmarks VALUES (10, 1, 1, 2, 0, 'A', NULL, 'g1');
        INSERT INTO moz_bookmarks VALUES (11, 1, 2, 2, 1, 'B', NULL, 'g2');
        INSERT INTO moz_keywords VALUES (1, 'gh', 1);
        ",
    );
    let got = read_path(&path).unwrap();
    assert_eq!(got[0].keyword.as_deref(), Some("gh"));
    assert_eq!(got[1].keyword, None);
}

#[test]
fn missing_keywords_table_is_ok() {
    let dir = TempDir::new().unwrap();
    let path = write_db(
        dir.path(),
        false,
        "INSERT INTO moz_bookmarks VALUES (10, 1, 1, 2, 0, 'A', NULL, 'g1');",
    );
    assert_eq!(
        read_path(&path).unwrap(),
        vec![bm("https://example.com/a", "A", &["Menu"])]
    );
}

#[test]
fn null_bookmark_title_falls_back_to_place_title() {
    let dir = TempDir::new().unwrap();
    let path = write_db(
        dir.path(),
        true,
        "INSERT INTO moz_bookmarks VALUES (10, 1, 2, 2, 0, NULL, NULL, 'g1');",
    );
    assert_eq!(
        read_path(&path).unwrap(),
        vec![bm("https://example.com/b", "Place B", &["Menu"])]
    );
}

#[test]
fn zero_date_added_is_none() {
    let dir = TempDir::new().unwrap();
    let path = write_db(
        dir.path(),
        true,
        "INSERT INTO moz_bookmarks VALUES (10, 1, 1, 2, 0, 'A', 0, 'g1');",
    );
    assert_eq!(read_path(&path).unwrap()[0].added, None);
}

#[test]
fn rows_in_wal_are_read_while_writer_is_open() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("places.sqlite");
    let writer = Connection::open(&path).unwrap();
    writer.pragma_update(None, "journal_mode", "WAL").unwrap();
    writer
        .execute_batch(&format!(
            "{TABLES}{ROOTS}{PLACES}
            INSERT INTO moz_bookmarks VALUES (10, 1, 1, 2, 0, 'A', NULL, 'g1');"
        ))
        .unwrap();
    // Move the first rows into the main file; the next insert stays only in the WAL.
    writer
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .unwrap();
    writer
        .execute_batch("INSERT INTO moz_bookmarks VALUES (11, 1, 2, 2, 1, 'B', NULL, 'g2');")
        .unwrap();
    let wal = dir.path().join("places.sqlite-wal");
    assert!(fs::metadata(&wal).unwrap().len() > 0);

    let db_bytes = fs::read(&path).unwrap();
    let got = read(&db_bytes, &path).unwrap();
    drop(writer);

    assert_eq!(
        got,
        vec![
            bm("https://example.com/a", "A", &["Menu"]),
            bm("https://example.com/b", "B", &["Menu"]),
        ]
    );
}

#[test]
fn garbage_after_sqlite_magic_is_err() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("places.sqlite");
    let mut bytes = b"SQLite format 3\0".to_vec();
    bytes.extend((0..4096u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8));
    assert!(read(&bytes, &path).is_err());
    assert!(read(b"SQLite format 3\0", &path).is_err());
}

#[test]
fn folder_cycle_is_err() {
    let dir = TempDir::new().unwrap();
    // Menu (2) sits under folder 20, and 20 sits under menu: the walk never ends without the depth limit.
    let path = write_db(
        dir.path(),
        true,
        "
        INSERT INTO moz_bookmarks VALUES (20, 2, NULL, 2, 0, 'loop', NULL, 'l1');
        UPDATE moz_bookmarks SET parent = 20 WHERE id = 2;
        ",
    );
    assert!(read_path(&path).is_err());
}

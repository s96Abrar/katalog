mod common;

use common::{expected, fixture};
use katalog::readers::safari::read;

#[test]
fn fixture_matches_expected_json() {
    let got = read(&fixture("safari_Bookmarks.plist")).expect("fixture parses");
    assert_eq!(got, expected("safari_Bookmarks"));
}

#[test]
fn binary_plist_matches_xml() {
    let value = plist::Value::from_reader(std::io::Cursor::new(fixture("safari_Bookmarks.plist")))
        .expect("xml fixture parses");
    let mut bin = Vec::new();
    value.to_writer_binary(&mut bin).expect("serialise binary");
    assert!(bin.starts_with(b"bplist00"));
    assert_eq!(read(&bin).unwrap(), expected("safari_Bookmarks"));
}

#[test]
fn array_root_is_err() {
    let mut bin = Vec::new();
    plist::Value::Array(vec![])
        .to_writer_binary(&mut bin)
        .unwrap();
    assert!(read(&bin).is_err());
    assert!(read(b"not a plist").is_err());
}

#[test]
fn empty_url_is_skipped_and_title_trimmed() {
    let xml = br#"<?xml version="1.0"?><plist version="1.0"><dict>
        <key>Children</key><array>
          <dict><key>Title</key><string>BookmarksBar</string>
            <key>WebBookmarkType</key><string>WebBookmarkTypeList</string>
            <key>Children</key><array>
              <dict><key>URLString</key><string></string>
                <key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string></dict>
              <dict><key>URLString</key><string>https://a.example/</string>
                <key>URIDictionary</key><dict><key>title</key><string>  A  </string></dict>
                <key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string></dict>
            </array></dict>
        </array></dict></plist>"#;
    let got = read(xml).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].title, "A");
    assert_eq!(got[0].folder, vec!["Toolbar"]);
}

#[test]
fn folder_depth_limit_is_err() {
    let mut inner =
        String::from("<dict><key>URLString</key><string>https://x.example/</string></dict>");
    for _ in 0..70 {
        inner = format!(
            "<dict><key>WebBookmarkType</key><string>WebBookmarkTypeList</string><key>Title</key><string>f</string><key>Children</key><array>{inner}</array></dict>"
        );
    }
    let xml = format!(
        r#"<?xml version="1.0"?><plist version="1.0"><dict><key>Children</key><array>{inner}</array></dict></plist>"#
    );
    assert!(read(xml.as_bytes()).is_err());
}

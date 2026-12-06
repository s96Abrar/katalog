//! Input format detection by content sniffing (research §6, design brief §5).

use std::path::Path;

use anyhow::{anyhow, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Html,
    Chrome,
    FirefoxJson,
    FirefoxLz4,
    FirefoxSqlite,
    Safari,
}

const SUPPORTED: &str = "supported: Netscape HTML, Chromium Bookmarks, Firefox places.sqlite / .json / .jsonlz4, Safari Bookmarks.plist";

pub fn sniff(bytes: &[u8], path: &Path) -> anyhow::Result<Format> {
    if bytes.starts_with(b"bplist00")
        || (bytes.starts_with(b"<?xml") && contains_ci(bytes, b"<plist"))
    {
        return Ok(Format::Safari);
    }
    if bytes.starts_with(b"SQLite format 3\0") {
        return Ok(Format::FirefoxSqlite);
    }
    if bytes.starts_with(b"mozLz40\0") {
        return Ok(Format::FirefoxLz4);
    }
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{') {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) {
            if v.get("roots").is_some() {
                return Ok(Format::Chrome);
            }
            if v.get("type").and_then(|t| t.as_str()) == Some("text/x-moz-place-container") {
                return Ok(Format::FirefoxJson);
            }
        }
    }
    if bytes.starts_with(b"PK\x03\x04") {
        bail!(
            "unrecognised bookmark format: {}\nhint: this is a Safari export archive; unzip it and pass Bookmarks.html",
            path.display()
        );
    }
    if contains_ci(bytes, b"NETSCAPE-Bookmark-file-1") || contains_ci(bytes, b"<DL") {
        return Ok(Format::Html);
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if name.contains("EncryptedBookmarks") {
        bail!(
            "unrecognised bookmark format: {}\nhint: this browser encrypts its bookmark file; export bookmarks to HTML from the browser instead",
            path.display()
        );
    }
    Err(anyhow!(
        "unrecognised bookmark format: {}\nhint: {SUPPORTED}",
        path.display()
    ))
}

fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

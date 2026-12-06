//! Safari `Bookmarks.plist` reader, XML or binary (research §5, TRD §5.3).

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context};
use plist::{Dictionary, Value};

use crate::model::Bookmark;

const MAX_DEPTH: usize = 64;

pub fn read(bytes: &[u8]) -> anyhow::Result<Vec<Bookmark>> {
    let root = Value::from_reader(std::io::Cursor::new(bytes)).context("cannot parse plist")?;
    let root = root
        .as_dictionary()
        .context("plist root is not a dictionary")?;
    let mut out = Vec::new();
    walk(root, &[], 0, &mut out)?;
    Ok(out)
}

/// `path` is empty at the top level, where list titles map to canonical roots.
fn walk(
    node: &Dictionary,
    path: &[String],
    depth: usize,
    out: &mut Vec<Bookmark>,
) -> anyhow::Result<()> {
    for child in children(node) {
        let Some(dict) = child.as_dictionary() else {
            continue;
        };
        match kind(dict) {
            "WebBookmarkTypeList" => {
                if depth >= MAX_DEPTH {
                    bail!("bookmark folders nested deeper than {MAX_DEPTH} levels");
                }
                let title = str_at(dict, "Title").unwrap_or_default().trim().to_string();
                let sub: Vec<String> = match (path.is_empty(), canonical_root(&title)) {
                    (true, Some(root)) => vec![root.to_string()],
                    (true, None) => vec!["Other".to_string(), title],
                    (false, _) => path.iter().cloned().chain([title]).collect(),
                };
                walk(dict, &sub, depth + 1, out)?;
            }
            "WebBookmarkTypeLeaf" => out.extend(bookmark(dict, path)),
            // History and other proxies are skipped.
            _ => {}
        }
    }
    Ok(())
}

fn bookmark(node: &Dictionary, path: &[String]) -> Option<Bookmark> {
    let url = str_at(node, "URLString").filter(|u| !u.is_empty())?;
    let title = node
        .get("URIDictionary")
        .and_then(Value::as_dictionary)
        .and_then(|d| str_at(d, "title"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let added = node
        .get("ReadingList")
        .and_then(Value::as_dictionary)
        .and_then(|d| d.get("DateAdded"))
        .and_then(Value::as_date)
        .and_then(|d| SystemTime::from(d).duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok());
    // Root prefix rule (TRD §5.3): a loose top-level leaf goes under Other.
    let folder = if path.is_empty() {
        vec!["Other".to_string()]
    } else {
        path.to_vec()
    };
    Some(Bookmark {
        url: url.to_string(),
        title,
        added,
        folder,
        sources: vec!["safari".into()],
        ..Default::default()
    })
}

fn canonical_root(title: &str) -> Option<&'static str> {
    match title {
        "BookmarksBar" => Some("Toolbar"),
        "BookmarksMenu" => Some("Menu"),
        "com.apple.ReadingList" => Some("Reading List"),
        _ => None,
    }
}

fn kind(dict: &Dictionary) -> &str {
    str_at(dict, "WebBookmarkType").unwrap_or_default()
}

fn children(dict: &Dictionary) -> &[Value] {
    dict.get("Children")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn str_at<'a>(dict: &'a Dictionary, key: &str) -> Option<&'a str> {
    dict.get(key).and_then(Value::as_string)
}

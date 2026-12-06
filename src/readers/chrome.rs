//! Chromium `Bookmarks` JSON reader (research §3, TRD §5.3).

use anyhow::bail;
use serde::Deserialize;

use crate::model::Bookmark;

const MAX_DEPTH: usize = 64;
/// Seconds between 1601-01-01 (Chromium epoch) and 1970-01-01.
const EPOCH_OFFSET_SECS: i64 = 11_644_473_600;

#[derive(Deserialize)]
struct File {
    roots: Roots,
}

#[derive(Deserialize)]
struct Roots {
    bookmark_bar: Option<Node>,
    other: Option<Node>,
    synced: Option<Node>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    name: String,
    url: Option<String>,
    date_added: Option<String>,
    #[serde(default)]
    children: Vec<Node>,
}

pub fn read(bytes: &[u8]) -> anyhow::Result<Vec<Bookmark>> {
    let file: File = serde_json::from_slice(bytes)?;
    let roots = [
        ("Toolbar", file.roots.bookmark_bar),
        ("Other", file.roots.other),
        ("Mobile", file.roots.synced),
    ];
    let mut out = Vec::new();
    for (name, node) in roots {
        if let Some(node) = node {
            let mut path = vec![name.to_string()];
            walk(&node, &mut path, &mut out)?;
        }
    }
    Ok(out)
}

fn walk(node: &Node, path: &mut Vec<String>, out: &mut Vec<Bookmark>) -> anyhow::Result<()> {
    for child in &node.children {
        match child.kind.as_str() {
            "url" => out.extend(bookmark(child, path.as_slice())),
            "folder" => {
                if path.len() >= MAX_DEPTH {
                    bail!("bookmark folders nested deeper than {MAX_DEPTH} levels");
                }
                path.push(child.name.trim().to_string());
                walk(child, path, out)?;
                path.pop();
            }
            _ => {}
        }
    }
    Ok(())
}

fn bookmark(node: &Node, folder: &[String]) -> Option<Bookmark> {
    let url = node.url.as_deref().filter(|u| !u.is_empty())?;
    Some(Bookmark {
        url: url.to_string(),
        title: node.name.trim().to_string(),
        added: node.date_added.as_deref().and_then(chrome_time),
        folder: folder.to_vec(),
        sources: vec!["chrome".into()],
        ..Default::default()
    })
}

/// Microseconds since 1601 as a string → unix seconds. `"0"`, garbage and overflow give None.
fn chrome_time(raw: &str) -> Option<i64> {
    let micros: u64 = raw.trim().parse().ok()?;
    if micros == 0 {
        return None;
    }
    let secs = i64::try_from(micros / 1_000_000).ok()?;
    secs.checked_sub(EPOCH_OFFSET_SECS)
}

//! Firefox `bookmarks-*.json` and `bookmarks-*.jsonlz4` reader (research §4b, TRD §5.3).

use anyhow::{bail, ensure, Context};
use serde::Deserialize;

use crate::model::Bookmark;

const MAX_DEPTH: usize = 64;
const MAX_LZ4_SIZE: usize = 256 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"mozLz40\0";

#[derive(Deserialize)]
struct Node {
    #[serde(rename = "type", default)]
    kind: String,
    title: Option<String>,
    uri: Option<String>,
    #[serde(rename = "dateAdded")]
    date_added: Option<i64>,
    root: Option<String>,
    tags: Option<String>,
    keyword: Option<String>,
    #[serde(default)]
    children: Vec<Node>,
}

impl Node {
    fn title_text(&self) -> &str {
        self.title.as_deref().unwrap_or_default().trim()
    }
}

pub fn read_json(bytes: &[u8]) -> anyhow::Result<Vec<Bookmark>> {
    let root: Node = serde_json::from_slice(bytes)?;
    let mut out = Vec::new();
    let mut path = Vec::new();
    walk(&root, &mut path, &mut out)?;
    Ok(out)
}

/// `mozLz40\0` + u32 LE size + lz4 block (research §4b).
pub fn read_lz4(bytes: &[u8]) -> anyhow::Result<Vec<Bookmark>> {
    ensure!(bytes.get(..8) == Some(&MAGIC[..]), "not a mozLz4 file");
    let raw: [u8; 4] = bytes
        .get(8..12)
        .context("truncated mozLz4 header")?
        .try_into()?;
    let size = u32::from_le_bytes(raw) as usize;
    ensure!(
        size <= MAX_LZ4_SIZE,
        "mozLz4 payload declares {size} bytes, limit is 256 MB"
    );
    let body = bytes.get(12..).context("truncated mozLz4 body")?;
    let out = lz4_flex::block::decompress(body, size)?;
    ensure!(
        out.len() == size,
        "mozLz4 payload is {} bytes, header says {size}",
        out.len()
    );
    read_json(&out)
}

fn walk(node: &Node, path: &mut Vec<String>, out: &mut Vec<Bookmark>) -> anyhow::Result<()> {
    for child in &node.children {
        match child.kind.as_str() {
            "text/x-moz-place" => out.extend(bookmark(child, path)),
            "text/x-moz-place-container" => {
                if path.len() >= MAX_DEPTH {
                    bail!("bookmark folders nested deeper than {MAX_DEPTH} levels");
                }
                match child.root.as_deref() {
                    Some("placesRoot") => walk(child, path, out)?,
                    Some(root) => match canonical_root(root) {
                        Some(name) => {
                            path.push(name.to_string());
                            walk(child, path, out)?;
                            path.pop();
                        }
                        None => push_title(child, path, out)?,
                    },
                    None => push_title(child, path, out)?,
                }
            }
            // Separators and anything else are ignored.
            _ => {}
        }
    }
    Ok(())
}

fn push_title(node: &Node, path: &mut Vec<String>, out: &mut Vec<Bookmark>) -> anyhow::Result<()> {
    path.push(node.title_text().to_string());
    walk(node, path, out)?;
    path.pop();
    Ok(())
}

fn canonical_root(root: &str) -> Option<&'static str> {
    match root {
        "bookmarksMenuFolder" => Some("Menu"),
        "toolbarFolder" => Some("Toolbar"),
        "unfiledBookmarksFolder" => Some("Other"),
        "mobileFolder" => Some("Mobile"),
        _ => None,
    }
}

fn bookmark(node: &Node, folder: &[String]) -> Option<Bookmark> {
    let url = node.uri.as_deref().filter(|u| !u.is_empty())?;
    let mut tags: Vec<String> = node
        .tags
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect();
    tags.sort();
    Some(Bookmark {
        url: url.to_string(),
        title: node.title_text().to_string(),
        // dateAdded is microseconds since the unix epoch.
        added: node
            .date_added
            .filter(|&us| us > 0)
            .map(|us| us / 1_000_000),
        tags,
        keyword: node
            .keyword
            .as_deref()
            .filter(|k| !k.is_empty())
            .map(str::to_string),
        folder: folder.to_vec(),
        sources: vec!["firefox".into()],
        ..Default::default()
    })
}

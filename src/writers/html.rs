//! Netscape bookmark HTML writer (TRD §5.5).

use std::collections::HashMap;
use std::io::{self, Write};

use crate::model::Bookmark;

const MAX_DEPTH: usize = 64;

const HEADER: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<!-- This is an automatically generated file.
     It will be read and overwritten.
     DO NOT EDIT! -->
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
"#;

pub fn write(bookmarks: &[Bookmark], by_category: bool, w: &mut impl Write) -> io::Result<()> {
    let paths: Vec<Vec<String>> = bookmarks
        .iter()
        .map(|b| {
            if by_category {
                vec![b.category.clone().unwrap_or_else(|| "Uncategorized".into())]
            } else {
                b.folder.clone()
            }
        })
        .collect();

    // Sort key: first-seen index of each ancestor path, so every folder's items are contiguous.
    let mut first: HashMap<&[String], usize> = HashMap::new();
    for (i, p) in paths.iter().enumerate() {
        for k in 1..=p.len() {
            first.entry(&p[..k]).or_insert(i);
        }
    }
    let mut sorted: Vec<(Vec<usize>, usize)> = paths
        .iter()
        .enumerate()
        .map(|(i, p)| ((1..=p.len()).map(|k| first[&p[..k]]).collect(), i))
        .collect();
    sorted.sort();

    w.write_all(HEADER.as_bytes())?;
    let mut open: Vec<&str> = Vec::new();
    for (_, i) in sorted {
        let (path, b) = (&paths[i], &bookmarks[i]);
        let common = open
            .iter()
            .zip(path)
            .take_while(|(a, p)| **a == p.as_str())
            .count();
        close_to(w, &mut open, common)?;
        for name in path.iter().skip(common) {
            if open.len() >= MAX_DEPTH {
                return Err(io::Error::other("folder nesting deeper than 64 levels"));
            }
            let toolbar = if open.is_empty() && name == "Toolbar" {
                r#" PERSONAL_TOOLBAR_FOLDER="true""#
            } else {
                ""
            };
            line(
                w,
                open.len() + 1,
                &format!("<DT><H3{toolbar}>{}</H3>", esc_text(name)),
            )?;
            line(w, open.len() + 1, "<DL><p>")?;
            open.push(name.as_str());
        }
        line(w, open.len() + 1, &anchor(b))?;
    }
    close_to(w, &mut open, 0)?;
    w.write_all(b"</DL><p>\n")
}

fn anchor(b: &Bookmark) -> String {
    let mut attrs = format!(r#"HREF="{}""#, esc_attr(&b.url));
    if let Some(added) = b.added {
        attrs += &format!(r#" ADD_DATE="{added}""#);
    }
    if !b.tags.is_empty() {
        attrs += &format!(r#" TAGS="{}""#, esc_attr(&b.tags.join(",")));
    }
    if let Some(keyword) = &b.keyword {
        attrs += &format!(r#" SHORTCUTURL="{}""#, esc_attr(keyword));
    }
    format!("<DT><A {attrs}>{}</A>", esc_text(&b.title))
}

/// Closes folders until only `depth` remain; a folder at depth `n` closes at indent `n`.
fn close_to(w: &mut impl Write, open: &mut Vec<&str>, depth: usize) -> io::Result<()> {
    while open.len() > depth {
        line(w, open.len(), "</DL><p>")?;
        open.pop();
    }
    Ok(())
}

fn line(w: &mut impl Write, depth: usize, text: &str) -> io::Result<()> {
    writeln!(w, "{}{text}", " ".repeat(4 * depth))
}

// One value must stay on one line for Chrome's line-based importer.
fn esc_text(s: &str) -> String {
    html_escape::encode_text(&s.replace(['\r', '\n', '\t'], " ")).into_owned()
}

fn esc_attr(s: &str) -> String {
    html_escape::encode_double_quoted_attribute(&s.replace(['\r', '\n', '\t'], " ")).into_owned()
}

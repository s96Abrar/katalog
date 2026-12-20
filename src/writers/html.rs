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
    let mut paths: Vec<Vec<String>> = bookmarks
        .iter()
        .map(|b| {
            if by_category {
                let cat = b.category.clone().unwrap_or_else(|| "Uncategorized".into());
                // A user-rule subcategory replaces the per-site subfolder.
                let sub = b.subcategory.clone().or_else(|| site(&b.url));
                [cat].into_iter().chain(sub).collect()
            } else {
                b.folder.clone()
            }
        })
        .collect();
    // A site gets its own subfolder only with 2+ bookmarks in the category; singles stay loose.
    let mut count: HashMap<Vec<String>, usize> = HashMap::new();
    let is_site =
        |p: &Vec<String>, b: &Bookmark| by_category && b.subcategory.is_none() && p.len() == 2;
    for (p, b) in paths.iter().zip(bookmarks) {
        if is_site(p, b) {
            *count.entry(p.clone()).or_default() += 1;
        }
    }
    for (p, b) in paths.iter_mut().zip(bookmarks) {
        if is_site(p, b) && count[&*p] == 1 {
            p.truncate(1);
        }
    }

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

/// Site a bookmark comes from: host minus `www.`; `None` for hostless URLs (mailto:, javascript:).
fn site(url: &str) -> Option<String> {
    let u = url::Url::parse(url.trim()).ok()?;
    let host = u.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bm(url: &str, added: i64) -> Bookmark {
        Bookmark {
            url: url.into(),
            title: url.into(),
            added: Some(added),
            category: Some("Dev".into()),
            ..Bookmark::default()
        }
    }

    #[test]
    fn category_groups_repeat_sites_into_subfolders() {
        let input = [
            bm("https://github.com/a", 3),
            bm("https://example.org/x", 2),
            bm("https://www.github.com/b", 1),
        ];
        let mut buf = Vec::new();
        write(&input, true, &mut buf).unwrap();
        let out = String::from_utf8(buf).unwrap();
        let pos = |s: &str| out.find(s).unwrap_or_else(|| panic!("missing {s}\n{out}"));
        // github.com has 2 -> subfolder keeping input (newest-first) order; example.org has 1 -> loose.
        assert!(
            pos("<H3>github.com</H3>") < pos("github.com/a")
                && pos("github.com/a") < pos("github.com/b")
        );
        assert!(!out.contains("<H3>example.org</H3>"));
        assert!(pos("<H3>Dev</H3>") < pos("example.org/x"));
    }

    #[test]
    fn subcategory_replaces_site_folder_even_for_one_bookmark() {
        let mut b = bm("https://github.com/a", 1);
        b.category = Some("GitHub".into());
        b.subcategory = Some("Skills".into());
        let mut buf = Vec::new();
        write(&[b], true, &mut buf).unwrap();
        let out = String::from_utf8(buf).unwrap();
        let pos = |s: &str| out.find(s).unwrap_or_else(|| panic!("missing {s}\n{out}"));
        assert!(pos("<H3>GitHub</H3>") < pos("<H3>Skills</H3>"));
        assert!(pos("<H3>Skills</H3>") < pos("github.com/a"));
        assert!(!out.contains("<H3>github.com</H3>"));
    }
}

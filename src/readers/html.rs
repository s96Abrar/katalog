//! Netscape bookmark HTML reader (TRD §5.3).

use anyhow::bail;
use regex::Regex;

use crate::model::Bookmark;

const MAX_DEPTH: usize = 64;
const ROOTS: [&str; 5] = ["Toolbar", "Menu", "Other", "Mobile", "Reading List"];

#[derive(PartialEq)]
enum Flavour {
    Firefox,
    Safari,
    Generic,
}

type Attrs = Vec<(String, String)>;

/// An open `<H3>` or `<A>` whose text is still being collected.
struct Open {
    tag: String,
    attrs: Attrs,
    text: String,
}

pub fn read(text: &str) -> anyhow::Result<Vec<Bookmark>> {
    let tag_re = Regex::new(r#"(?is)<(/?)([a-z0-9]+)((?:[^>"]|"[^"]*")*)>"#)?;
    let attr_re = Regex::new(r#"(?i)([a-z_:-]+)\s*=\s*"([^"]*)""#)?;
    let upper = text.to_ascii_uppercase();
    let flavour = if upper.contains("UNFILED_BOOKMARKS_FOLDER") {
        Flavour::Firefox
    } else if upper.contains("PERSONAL_TOOLBAR_FOLDER") {
        Flavour::Generic
    } else {
        Flavour::Safari
    };

    let mut out = Vec::new();
    let mut stack: Vec<Option<String>> = Vec::new();
    let mut pending: Option<String> = None;
    let mut open: Option<Open> = None;
    let mut last = 0;
    for caps in tag_re.captures_iter(text) {
        let Some(whole) = caps.get(0) else { continue };
        if let (Some(o), Some(seg)) = (open.as_mut(), text.get(last..whole.start())) {
            o.text.push_str(&html_escape::decode_html_entities(seg));
        }
        last = whole.end();
        let group = |i: usize| caps.get(i).map_or("", |m| m.as_str());
        let closing = !group(1).is_empty();
        let name = group(2).to_ascii_lowercase();
        match (name.as_str(), closing) {
            ("h3" | "a", false) => {
                open = Some(Open {
                    tag: name.clone(),
                    attrs: attrs(&attr_re, group(3)),
                    text: String::new(),
                })
            }
            ("h3", true) => {
                if let Some(o) = open.take_if(|o| o.tag == "h3") {
                    pending = Some(folder_name(&o, &flavour, &stack));
                }
            }
            ("a", true) => {
                if let Some(o) = open.take_if(|o| o.tag == "a") {
                    out.extend(bookmark(&o, &flavour, &stack));
                }
            }
            ("dl", false) => {
                if stack.len() >= MAX_DEPTH {
                    bail!("bookmark folders nested deeper than {MAX_DEPTH} levels");
                }
                stack.push(pending.take());
            }
            ("dl", true) => {
                stack.pop();
            }
            _ => {}
        }
    }
    Ok(out)
}

fn attrs(re: &Regex, raw: &str) -> Attrs {
    re.captures_iter(raw)
        .map(|c| {
            let g = |i: usize| c.get(i).map_or("", |m| m.as_str());
            (
                g(1).to_ascii_lowercase(),
                html_escape::decode_html_entities(g(2)).into_owned(),
            )
        })
        .collect()
}

fn attr_value<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// Canonical name for an `<H3>` folder (TRD §5.3).
fn folder_name(o: &Open, flavour: &Flavour, stack: &[Option<String>]) -> String {
    if attr_value(&o.attrs, "personal_toolbar_folder") == Some("true") {
        return "Toolbar".into();
    }
    if attr_value(&o.attrs, "unfiled_bookmarks_folder") == Some("true") {
        return "Other".into();
    }
    if attr_value(&o.attrs, "id") == Some("com.apple.ReadingList") {
        return "Reading List".into();
    }
    let name = o.text.trim();
    let safari_top = *flavour == Flavour::Safari && stack.iter().all(Option::is_none);
    match name {
        "Favorites" if safari_top => "Toolbar".into(),
        "Bookmarks Menu" if safari_top => "Menu".into(),
        _ => name.to_string(),
    }
}

fn bookmark(o: &Open, flavour: &Flavour, stack: &[Option<String>]) -> Option<Bookmark> {
    let url = attr_value(&o.attrs, "href").filter(|u| !u.is_empty())?;
    let mut folder: Vec<String> = stack.iter().flatten().cloned().collect();
    if !folder.first().is_some_and(|f| ROOTS.contains(&f.as_str())) {
        let root = if *flavour == Flavour::Firefox {
            "Menu"
        } else {
            "Other"
        };
        folder.insert(0, root.to_string());
    }
    Some(Bookmark {
        url: url.to_string(),
        title: o.text.trim().to_string(),
        added: attr_value(&o.attrs, "add_date")
            .and_then(|d| d.trim().parse::<i64>().ok())
            .filter(|&n| n != 0),
        tags: attr_value(&o.attrs, "tags")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(String::from)
            .collect(),
        keyword: attr_value(&o.attrs, "shortcuturl")
            .filter(|k| !k.is_empty())
            .map(String::from),
        folder,
        sources: vec!["html".into()],
        category: None,
        subcategory: None,
    })
}

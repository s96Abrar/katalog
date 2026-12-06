//! Firefox `places.sqlite` reader (research §4a, TRD §5.3, §6). Only ever opens a temp copy.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{ensure, Context};
use rusqlite::{config::DbConfig, Connection, OpenFlags};
use tempfile::TempDir;

use crate::model::Bookmark;

const MAX_DEPTH: usize = 64;
const LIMIT: u64 = 256 * 1024 * 1024;
const TYPE_BOOKMARK: i64 = 1;
const TYPE_FOLDER: i64 = 2;
const TAGS_GUID: &str = "tags________";
/// Root GUID → canonical folder name (TRD §5.3), in output order.
const ROOTS: [(&str, &str); 4] = [
    ("menu________", "Menu"),
    ("toolbar_____", "Toolbar"),
    ("unfiled_____", "Other"),
    ("mobile______", "Mobile"),
];

struct Row {
    kind: i64,
    fk: Option<i64>,
    title: Option<String>,
    date_added: Option<i64>,
    guid: Option<String>,
    url: Option<String>,
    place_title: Option<String>,
}

struct Tree {
    rows: HashMap<i64, Row>,
    /// parent id → child ids, in `position` order.
    children: HashMap<i64, Vec<i64>>,
    keywords: HashMap<i64, String>,
    tags: HashMap<i64, Vec<String>>,
}

/// `db_bytes` is the already size-limited content of `src_path`; `src_path` is used only to find `-wal`.
pub fn read(db_bytes: &[u8], src_path: &Path) -> anyhow::Result<Vec<Bookmark>> {
    let dir = TempDir::new().context("cannot create temp dir")?;
    let db = dir.path().join("places.sqlite");
    fs::write(&db, db_bytes).context("cannot write temp copy")?;
    copy_wal(src_path, &dir.path().join("places.sqlite-wal"))?;
    let conn = open_readonly(&db)?;
    let tree = load(&conn)?;
    let mut out = Vec::new();
    for (guid, name) in ROOTS {
        if let Some(root) = tree.guid_id(guid) {
            tree.walk(root, &mut vec![name.to_string()], &mut out)?;
        }
    }
    Ok(out)
}

fn wal_path(src: &Path) -> PathBuf {
    let mut wal = src.as_os_str().to_os_string();
    wal.push("-wal");
    PathBuf::from(wal)
}

/// Copies the WAL next to the temp db. Firefox may checkpoint mid-copy, so redo once if it changed.
fn copy_wal(src: &Path, dst: &Path) -> anyhow::Result<()> {
    let wal = wal_path(src);
    for _ in 0..2 {
        let before = stamp(&wal);
        if before.is_none() {
            return Ok(());
        }
        copy_limited(&wal, dst)?;
        if stamp(&wal) == before {
            break;
        }
    }
    Ok(())
}

fn stamp(p: &Path) -> Option<(u64, Option<SystemTime>)> {
    fs::metadata(p).ok().map(|m| (m.len(), m.modified().ok()))
}

fn copy_limited(from: &Path, to: &Path) -> anyhow::Result<()> {
    let mut buf = Vec::new();
    match File::open(from).and_then(|f| f.take(LIMIT + 1).read_to_end(&mut buf)) {
        Ok(_) => {}
        // Removed between the stat and the copy (Firefox closed): treat as no WAL.
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("cannot read {}", from.display())),
    }
    ensure!(
        buf.len() as u64 <= LIMIT,
        "{} larger than 256 MB",
        from.display()
    );
    fs::write(to, buf).context("cannot write temp WAL copy")
}

fn open_readonly(db: &Path) -> anyhow::Result<Connection> {
    let conn = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.pragma_update(None, "trusted_schema", "OFF")?;
    Ok(conn)
}

fn load(conn: &Connection) -> anyhow::Result<Tree> {
    let mut stmt = conn.prepare(
        "SELECT b.id, b.type, b.fk, b.parent, b.title, b.dateAdded, b.guid, p.url, p.title \
         FROM moz_bookmarks b LEFT JOIN moz_places p ON p.id = b.fk \
         ORDER BY b.parent, b.position",
    )?;
    let mut rows = HashMap::new();
    let mut children: HashMap<i64, Vec<i64>> = HashMap::new();
    let found = stmt.query_map([], |r| {
        let id: i64 = r.get(0)?;
        let parent: Option<i64> = r.get(3)?;
        let row = Row {
            kind: r.get(1)?,
            fk: r.get(2)?,
            title: r.get(4)?,
            date_added: r.get(5)?,
            guid: r.get(6)?,
            url: r.get(7)?,
            place_title: r.get(8)?,
        };
        Ok((id, parent, row))
    })?;
    for item in found {
        let (id, parent, row) = item?;
        if let Some(parent) = parent {
            children.entry(parent).or_default().push(id);
        }
        rows.insert(id, row);
    }
    let mut tree = Tree {
        rows,
        children,
        keywords: keywords(conn)?,
        tags: HashMap::new(),
    };
    tree.tags = tree.tag_map();
    Ok(tree)
}

fn keywords(conn: &Connection) -> anyhow::Result<HashMap<i64, String>> {
    let has_table: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'moz_keywords')",
        [],
        |r| r.get(0),
    )?;
    if !has_table {
        return Ok(HashMap::new());
    }
    let mut stmt = conn.prepare("SELECT place_id, keyword FROM moz_keywords")?;
    let pairs = stmt.query_map([], |r| {
        Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<String>>(1)?))
    })?;
    let mut out = HashMap::new();
    for pair in pairs {
        if let (Some(fk), Some(k)) = pair? {
            if !k.is_empty() {
                out.insert(fk, k);
            }
        }
    }
    Ok(out)
}

impl Tree {
    fn guid_id(&self, guid: &str) -> Option<i64> {
        self.rows
            .iter()
            .find(|(_, r)| r.guid.as_deref() == Some(guid))
            .map(|(id, _)| *id)
    }

    /// A bookmark row directly inside a child folder of the tags root adds that folder's title as a tag of its `fk`.
    fn tag_map(&self) -> HashMap<i64, Vec<String>> {
        let mut map: HashMap<i64, Vec<String>> = HashMap::new();
        let Some(tags_root) = self.guid_id(TAGS_GUID) else {
            return map;
        };
        for &folder in self.children.get(&tags_root).into_iter().flatten() {
            let Some(f) = self.rows.get(&folder).filter(|r| r.kind == TYPE_FOLDER) else {
                continue;
            };
            let tag = title_of(f);
            if tag.is_empty() {
                continue;
            }
            for &item in self.children.get(&folder).into_iter().flatten() {
                let fk = self
                    .rows
                    .get(&item)
                    .filter(|r| r.kind == TYPE_BOOKMARK)
                    .and_then(|r| r.fk);
                if let Some(fk) = fk {
                    map.entry(fk).or_default().push(tag.clone());
                }
            }
        }
        for tags in map.values_mut() {
            tags.sort();
            tags.dedup();
        }
        map
    }

    fn walk(
        &self,
        parent: i64,
        path: &mut Vec<String>,
        out: &mut Vec<Bookmark>,
    ) -> anyhow::Result<()> {
        for &id in self.children.get(&parent).into_iter().flatten() {
            let Some(row) = self.rows.get(&id) else {
                continue;
            };
            match row.kind {
                TYPE_BOOKMARK => out.extend(self.bookmark(row, path)),
                TYPE_FOLDER => {
                    ensure!(
                        path.len() < MAX_DEPTH,
                        "bookmark folders nested deeper than {MAX_DEPTH} levels"
                    );
                    path.push(title_of(row));
                    self.walk(id, path, out)?;
                    path.pop();
                }
                // Separators and anything else are ignored.
                _ => {}
            }
        }
        Ok(())
    }

    fn bookmark(&self, row: &Row, folder: &[String]) -> Option<Bookmark> {
        let url = row.url.as_deref().filter(|u| !u.is_empty())?;
        let title = non_empty(row.title.as_deref())
            .or_else(|| non_empty(row.place_title.as_deref()))
            .unwrap_or_default();
        Some(Bookmark {
            url: url.to_string(),
            title,
            // dateAdded is microseconds since the unix epoch.
            added: row.date_added.filter(|&us| us > 0).map(|us| us / 1_000_000),
            tags: row
                .fk
                .and_then(|f| self.tags.get(&f).cloned())
                .unwrap_or_default(),
            keyword: row.fk.and_then(|f| self.keywords.get(&f).cloned()),
            folder: folder.to_vec(),
            sources: vec!["firefox".into()],
            ..Default::default()
        })
    }
}

fn title_of(row: &Row) -> String {
    non_empty(row.title.as_deref()).unwrap_or_default()
}

fn non_empty(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

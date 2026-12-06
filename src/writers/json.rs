//! Katalog JSON writer (TRD §3, DATA-1).

use std::io::{self, Write};

use serde::Serialize;

use crate::model::Bookmark;

#[derive(Serialize)]
struct Document<'a> {
    katalog: u32,
    bookmarks: &'a [Bookmark],
}

pub fn write(bookmarks: &[Bookmark], w: &mut impl Write) -> io::Result<()> {
    serde_json::to_writer_pretty(
        &mut *w,
        &Document {
            katalog: 1,
            bookmarks,
        },
    )?;
    w.write_all(b"\n")
}

use std::fs::{self, File};
use std::io::{self, BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context};
use clap::{Parser, ValueEnum};
use tempfile::NamedTempFile;

use model::Bookmark;

pub mod dedupe;
pub mod detect;
pub mod model;
pub mod readers;
pub mod writers;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Format {
    Json,
    Html,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Group {
    Category,
    Folder,
}

/// Merge and categorise browser bookmark exports into one katalog.
#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Args {
    /// Write here instead of stdout
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,

    /// json | html (default: -o extension .html/.htm → html, else json)
    #[arg(short, long, value_enum)]
    pub format: Option<Format>,

    /// category | folder
    #[arg(short, long, value_enum, default_value_t = Group::Category)]
    pub group: Group,

    /// Rules only; no download, no model
    #[arg(long)]
    pub no_model: bool,

    /// Overwrite existing output file
    #[arg(long)]
    pub force: bool,

    /// No summary on stderr
    #[arg(short, long)]
    pub quiet: bool,

    /// Input bookmark export files
    #[arg(required = true, value_name = "INPUT")]
    pub inputs: Vec<PathBuf>,
}

const LIMIT: u64 = 256 * 1024 * 1024;
const UNCATEGORIZED: &str = "Uncategorized";

pub fn run(args: &Args) -> anyhow::Result<()> {
    if let Some(path) = &args.output {
        if is_input(path, &args.inputs) {
            bail!("output is also an input: {}", path.display());
        }
    }
    let mut all = Vec::new();
    for path in &args.inputs {
        all.extend(read_input(path)?);
    }
    // Counts (merged/skipped/bookmarklets) feed the summary step.
    let deduped = dedupe::dedupe(all);
    let mut bookmarks = deduped.bookmarks;
    let by_category = args.group == Group::Category;
    if by_category {
        for b in &mut bookmarks {
            b.category = Some(UNCATEGORIZED.into());
        }
        bookmarks.sort_by_key(|b| (b.category.clone(), b.title.to_lowercase(), b.url.clone()));
    }
    let html = match args.format {
        Some(Format::Html) => true,
        Some(Format::Json) => false,
        None => args
            .output
            .as_deref()
            .and_then(Path::extension)
            .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm")),
    };
    match &args.output {
        Some(path) => write_output(path, args.force, &bookmarks, html, by_category),
        None => emit(io::stdout().lock(), &bookmarks, html, by_category).map_err(Into::into),
    }
}

/// Output is written to a temp file in the same directory, then moved into place,
/// so a failed run never leaves a partial file at `path`.
fn write_output(
    path: &Path,
    force: bool,
    bookmarks: &[Bookmark],
    html: bool,
    by_category: bool,
) -> anyhow::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = NamedTempFile::new_in(parent)
        .with_context(|| format!("cannot create temp file in {}", parent.display()))?;
    emit(tmp.as_file_mut(), bookmarks, html, by_category)?;
    let placed = if force {
        tmp.persist(path).map(drop)
    } else {
        tmp.persist_noclobber(path).map(drop)
    };
    match placed {
        Ok(()) => Ok(()),
        Err(e) if e.error.kind() == ErrorKind::AlreadyExists => {
            bail!(
                "output exists: {}\nhint: pass --force to overwrite",
                path.display()
            )
        }
        Err(e) => Err(e.error).with_context(|| format!("cannot write {}", path.display())),
    }
}

/// True when `output` exists and resolves to the same file as any input.
fn is_input(output: &Path, inputs: &[PathBuf]) -> bool {
    // canonicalize fails when the output does not exist, so nothing to compare.
    let Ok(out) = fs::canonicalize(output) else {
        return false;
    };
    inputs
        .iter()
        .any(|i| fs::canonicalize(i).is_ok_and(|c| c == out))
}

fn emit(w: impl Write, bookmarks: &[Bookmark], html: bool, by_category: bool) -> io::Result<()> {
    let mut w = BufWriter::new(w);
    if html {
        writers::html::write(bookmarks, by_category, &mut w)?;
    } else {
        writers::json::write(bookmarks, &mut w)?;
    }
    w.flush()
}

fn read_input(path: &Path) -> anyhow::Result<Vec<Bookmark>> {
    let bytes = read_limited(path)?;
    let format = detect::sniff(&bytes, path)?;
    let parsed = match format {
        detect::Format::Html => readers::html::read(&String::from_utf8_lossy(&bytes)),
        detect::Format::Chrome => readers::chrome::read(&bytes),
        detect::Format::FirefoxJson => readers::firefox_json::read_json(&bytes),
        detect::Format::FirefoxLz4 => readers::firefox_json::read_lz4(&bytes),
        detect::Format::FirefoxSqlite => readers::firefox_sqlite::read(&bytes, path),
        detect::Format::Safari => readers::safari::read(&bytes),
    };
    parsed.with_context(|| path.display().to_string())
}

fn read_limited(path: &Path) -> anyhow::Result<Vec<u8>> {
    let mut buf = Vec::new();
    let read = File::open(path).and_then(|f| f.take(LIMIT + 1).read_to_end(&mut buf));
    match read {
        Ok(_) if buf.len() as u64 > LIMIT => bail!("file larger than 256 MB: {}", path.display()),
        Ok(_) => Ok(buf),
        Err(e)
            if e.kind() == ErrorKind::PermissionDenied
                && path.to_string_lossy().contains("Library/Safari") =>
        {
            bail!(
                "permission denied: {}\nhint: grant Full Disk Access to your terminal (System Settings → Privacy & Security), or export bookmarks to HTML from Safari",
                path.display()
            )
        }
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}

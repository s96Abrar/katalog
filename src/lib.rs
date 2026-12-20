use std::fs::{self, File};
use std::io::{self, BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context};
use clap::{Parser, ValueEnum};
use tempfile::NamedTempFile;

use model::Bookmark;

pub mod categorize;
pub mod dedupe;
pub mod detect;
pub mod model;
pub mod readers;
pub mod ui;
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

const AFTER_HELP: &str = "\
Examples:
  katalog Bookmarks.html firefox.html -o merged.html
  katalog -g folder chrome/Bookmarks safari.html -o merged.html --force
  katalog --no-model export.html > katalog.json

Default bookmark files (macOS, Linux):
  Chrome    ~/Library/Application Support/Google/Chrome/Default/Bookmarks
            ~/.config/google-chrome/Default/Bookmarks
  Edge      ~/Library/Application Support/Microsoft Edge/Default/Bookmarks
            ~/.config/microsoft-edge/Default/Bookmarks
  Brave     ~/Library/Application Support/BraveSoftware/Brave-Browser/Default/Bookmarks
            ~/.config/BraveSoftware/Brave-Browser/Default/Bookmarks
  Firefox   ~/Library/Application Support/Firefox/Profiles/<profile>/places.sqlite
            ~/.mozilla/firefox/<profile>/places.sqlite
  Safari    ~/Library/Safari/Bookmarks.plist (macOS only; needs Full Disk Access)

Safari 18.2+ \"Export Browsing Data\" writes a ZIP: unzip it and pass Bookmarks.html.";

/// Merge and categorise browser bookmark exports into one katalog.
#[derive(Parser, Debug)]
#[command(version, about, after_help = AFTER_HELP)]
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

    /// Better accuracy: read the <head> of public pages the rules miss (network; see README)
    #[arg(long, conflicts_with = "no_model")]
    pub fetch: bool,

    /// Send --fetch requests through this proxy, e.g. socks5h://127.0.0.1:1080 (not the model download)
    #[arg(long, requires = "fetch", value_name = "URL")]
    pub proxy: Option<String>,

    /// URL rules file (JSON): matching URLs get their own category and subcategories (see README)
    #[arg(long, value_name = "FILE")]
    pub rules: Option<PathBuf>,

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

/// Counts for the stderr summary (design brief §6).
#[derive(Debug, Default)]
pub struct Summary {
    pub files: usize,
    pub read: usize,
    pub merged: usize,
    pub skipped: usize,
    pub bookmarklets: usize,
    pub written: usize,
    pub groups: usize,
}

pub fn run(args: &Args) -> anyhow::Result<()> {
    if let Some(path) = &args.output {
        if is_input(path, &args.inputs) {
            bail!("output is also an input: {}", path.display());
        }
    }
    let proxy = match &args.proxy {
        Some(p) => Some(ureq::Proxy::new(p).map_err(|e| anyhow::anyhow!("--proxy {p}: {e}"))?),
        None => None,
    };
    let rules = match &args.rules {
        Some(_) if args.group == Group::Folder => bail!("--rules needs --group category"),
        Some(path) => categorize::custom::load(path)?,
        None => Vec::new(),
    };
    let mut all = Vec::new();
    for path in &args.inputs {
        all.extend(read_input(path)?);
    }
    let mut summary = Summary {
        files: args.inputs.len(),
        read: all.len(),
        ..Summary::default()
    };
    let deduped = dedupe::dedupe(all);
    summary.merged = deduped.merged;
    summary.skipped = deduped.skipped;
    summary.bookmarklets = deduped.bookmarklets;
    let mut bookmarks = deduped.bookmarks;
    let by_category = args.group == Group::Category;
    if by_category {
        categorize::categorize(
            &mut bookmarks,
            !args.no_model,
            args.fetch,
            proxy.as_ref(),
            &rules,
        )?;
        // Newest first; Reverse(None) sorts after every date, so undated go last.
        bookmarks.sort_by_key(|b| {
            (
                b.category.clone(),
                b.subcategory.clone(),
                std::cmp::Reverse(b.added),
                b.url.clone(),
            )
        });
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
    summary.written = bookmarks.len();
    summary.groups = if by_category {
        bookmarks
            .iter()
            .filter_map(|b| b.category.as_deref())
            .collect::<std::collections::HashSet<_>>()
            .len()
    } else {
        bookmarks
            .iter()
            .map(|b| b.folder.join("/"))
            .collect::<std::collections::HashSet<_>>()
            .len()
    };
    let target = match &args.output {
        Some(path) => path.display().to_string(),
        None => "stdout".to_string(),
    };
    match &args.output {
        Some(path) => write_output(path, args.force, &bookmarks, html, by_category)?,
        None => emit(io::stdout().lock(), &bookmarks, html, by_category)?,
    }
    if !args.quiet {
        print_summary(&summary, by_category, &target);
    }
    Ok(())
}

fn print_summary(s: &Summary, by_category: bool, target: &str) {
    let dot = ui::paint(ui::DIM, "▸");
    let unit = if by_category { "categories" } else { "folders" };
    eprintln!(
        "{} {dot} read {} bookmarks from {} files",
        ui::paint(ui::BOLD_CYAN, "katalog"),
        s.read,
        s.files
    );
    eprintln!(
        "        {dot} merged {} duplicates, skipped {} non-portable, kept {} bookmarklets",
        s.merged, s.skipped, s.bookmarklets
    );
    eprintln!(
        "        {dot} wrote {} bookmarks in {} {unit} → {target}",
        s.written, s.groups
    );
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

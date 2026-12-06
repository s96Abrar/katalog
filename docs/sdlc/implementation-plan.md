# Implementation Plan: Katalog v1

Version: 0.2   Status: In review   Owner: Abrar   Last updated: 2026-12-06
Depends on: PRD 0.2, TRD 0.2, App Flow 0.2, Design Brief 0.2
Changelog: 0.1 first draft · 0.2 council review: frozen fixtures/eval (IP-00), IP-03 and IP-11 split, exact crate API snippets, per-reader malformed tests, musl CI job, release fixes

## How this plan is executed
- **IP-00 is done by the plan owner (orchestrator)** before any implementation: frozen fixtures, expected outputs, eval set, taxonomy. The implementer **must not edit** anything under `tests/fixtures/`, `tests/data/` or `docs/sdlc/taxonomy.md`. If a frozen expectation looks wrong, stop and report; don't change it.
- Each other step: one implementer agent (Claude Haiku) → review by the orchestrator → one local commit (message given per step).
- Before commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` green.
- TRD wins over this plan on conflict; report the conflict.
- Readers never panic on input: no `unwrap()`/`expect()`/`[i]` on data from files. Use `?`, `.get()`, `anyhow::Context`.
- Recursive walks: depth limit 64 → error.
- Add a dependency only in the step that first needs it.
- Reader tests compare against frozen expected JSON: `tests/fixtures/expected/<name>.json` is a JSON array of `Bookmark` (TRD §3 field names). Shared helper `tests/common/mod.rs` (`fn expected(name) -> Vec<Bookmark>`, `fn fixture(name) -> Vec<u8>`) is created in IP-02.

## Milestones
| Milestone | Steps | Gate |
|-----------|-------|------|
| M0 Foundation | IP-00, IP-01 | Frozen fixtures committed; CI config; `katalog --help` runs |
| M1 Core pipeline | IP-02, IP-03a, IP-03b | HTML in → HTML/JSON out end to end; safety refusals tested |
| M2 Native readers | IP-04 … IP-07 | Every FR-1 fixture matches its expected JSON |
| M3 Dedupe | IP-08 | G-2 on frozen dedupe fixture |
| M4 Categorise | IP-09, IP-10, IP-11a, IP-11b, IP-11c | `--no-model` offline; eval ≥ 75%; musl build green |
| M5 Polish + docs | IP-12 | Design brief §5–6; README |
| M6 Release | IP-13 | Release dry run green on 4 targets |
| M7 Pre-launch gate | IP-14 | status.md zero Blockers; `main` pushed, CI green |

---

### IP-00: Frozen fixtures, expected outputs, eval set, taxonomy (orchestrator)
Status: **done** by plan owner. Files: `tests/fixtures/generate.py` (single spec → every fixture + expected), `tests/fixtures/{chrome_export.html, chrome_Bookmarks.json, firefox_export.html, firefox_backup.json, safari_Bookmarks.plist, safari_export.html, dedupe.html}`, `tests/fixtures/expected/<fixture stem>.json` (array of `Bookmark`; `dedupe.json` is `{bookmarks, merged, skipped, bookmarklets}`), `docs/sdlc/taxonomy.md` (21 categories, rules table). Untracked: `.bookmarks/labeled.tsv` (217 rows `url\ttitle\tfolder\texpected`, `expected` may be `A|B|C`).
`chrome_export.html` and `chrome_Bookmarks.json` hold the same bookmarks (FR-9 cross-check). Fixtures mirror real export quirks (Chrome raw `>`/`&` in HREF, Firefox loose menu items + CSP `<meta>` spanning lines, Safari HTML without outer `<DL>`).
Commit: `test: frozen fixtures, expected outputs and taxonomy`

### IP-01: Scaffold, CI, CLI skeleton
Traces: NFR-UX-1, NFR-SEC-3 · TRD §2, §4, §8
1. `cargo init --name katalog` (bin), add `src/lib.rs`. `Cargo.toml`: edition 2021, `rust-version = "1.89"`, `description`, `license = "MIT"`, `repository = "https://github.com/s96Abrar/katalog"`. `LICENSE` (MIT, copyright "Abrar"). `rust-toolchain.toml`: `[toolchain] channel = "1.96.1"`, `components = ["rustfmt", "clippy"]`.
2. Deps: `clap` (features `derive`), `anyhow`, `serde` (`derive`), `serde_json`. Dev: `assert_cmd`, `predicates`.
3. `src/model.rs`: `Bookmark` exactly as TRD §3.
4. `src/lib.rs`: `#[derive(clap::Parser, Debug)] pub struct Args` with every option in TRD §4 (`format: Option<Format>` and `group: Group` as `clap::ValueEnum` enums; `inputs: Vec<PathBuf>` with `required = true`). `pub fn run(args: &Args) -> anyhow::Result<()>` returns `Ok(())` for now.
5. `src/main.rs`: `let args = katalog::Args::parse();` → `if let Err(e) = katalog::run(&args) { eprintln!("error: {e:#}"); std::process::exit(1) }`.
6. `.gitignore`: `/target`, `.DS_Store`, `security-reports/`.
7. `deny.toml`: `[advisories]` defaults; `[licenses] allow = ["MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Unicode-3.0", "Zlib", "MPL-2.0", "CDLA-Permissive-2.0", "OpenSSL"]` (extend only if `cargo deny check licenses` names a licence that is OSI-approved permissive; list it in the commit message).
8. `.github/workflows/ci.yml`: `on: push, pull_request, schedule: - cron: '0 6 * * 1'`; top-level `permissions: contents: read`. Job `test` matrix `os: [ubuntu-24.04, macos-15]`: `actions/checkout`, `Swatinem/rust-cache` (toolchain comes from `rust-toolchain.toml` via rustup on the runner), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Job `deny` on ubuntu: `EmbarkStudios/cargo-deny-action` with `command: check advisories licenses`. Pin every action by full commit SHA with a `# vN` comment: resolve with `git ls-remote https://github.com/<owner>/<repo> refs/tags/<tag>` (use the `^{}` peeled line if present).
9. `tests/cli.rs`: `katalog --help` exits 0 and mentions `--group`; no args exits 2.
Commit: `chore: scaffold katalog cli and ci` · Size: S

### IP-02: Netscape HTML reader and writer
Traces: FR-1, FR-4, FR-9, FR-15 · research §2 · TRD §5.3, §5.5
1. Deps: `regex`, `html-escape`.
2. `tests/common/mod.rs` helpers (see "How this plan is executed").
3. `src/readers/html.rs`: `pub fn read(text: &str) -> anyhow::Result<Vec<Bookmark>>`.
   - Tag regex (quote-aware, case-insensitive): `(?is)<(/?)([a-z0-9]+)((?:[^>"]|"[^"]*")*)>`. Text between tags is the content.
   - Attribute regex: `(?i)([a-z_:-]+)\s*=\s*"([^"]*)"`. Lowercase names. Decode values and text with `html_escape::decode_html_entities`.
   - State: `stack: Vec<Option<String>>` (one entry per open `<DL>`; `None` for a `<DL>` with no pending folder, e.g. the outermost), `pending: Option<String>` (folder name from the last `<H3>`), `flavour` from a pre-scan (TRD §5.3: Firefox / Safari / Chrome-generic).
   - `<H3 …>text</H3>` → `pending` = canonical name per TRD §5.3 (`personal_toolbar_folder="true"` → `Toolbar`; `unfiled_bookmarks_folder="true"` → `Other`; `id="com.apple.ReadingList"` → `Reading List`; Safari flavour and no `Some` on the stack: text `Favorites` → `Toolbar`, `Bookmarks Menu` → `Menu`; else trimmed text). Bare attributes like `FOLDED` are ignored.
   - `<DL>` → push `pending.take()`; depth > 64 → error. `</DL>` → pop (ignore extra pops).
   - `<A …>text</A>` → bookmark: `url` = `href` (skip if empty), `title` = trimmed text, `added` = `add_date` parsed `i64` (ignore errors, 0 → None), `tags` = `tags` split `,` trimmed non-empty, `keyword` = `shortcuturl` non-empty, `sources = ["html"]`. `folder` = the `Some` names on the stack in order, then the root prefix rule (TRD §5.3): if the path is empty or its first element is not one of `Toolbar`, `Menu`, `Other`, `Mobile`, `Reading List`, prepend `Menu` (Firefox flavour) or `Other` (otherwise).
   - Everything else (`<DD>`, `<HR>`, `<p>`, `<META>`, `<TITLE>`, `<H1>`) ignored.
4. `src/writers/html.rs`: `pub fn write(bookmarks: &[Bookmark], by_category: bool, w: &mut impl std::io::Write) -> std::io::Result<()>` exactly per TRD §5.5 (header, one-line `<DT>` entries, folder algorithm, escaping, CR/LF/tab → space, `PERSONAL_TOOLBAR_FOLDER` on `Toolbar` in folder mode). Indent 4 spaces per level.
5. Tests: `chrome_export.html`, `firefox_export.html`, `safari_export.html` equal `expected/chrome_export.json`, `expected/firefox_export.json`, `expected/safari_export.json`; writer→reader round trip on each expected list gives the same list (folder mode); title `a <b> & "c"` survives; a title with `\n` is written on one line; malformed input (`<DL><DL><A HREF="x">` unclosed, random bytes as lossy UTF-8) returns `Ok` or `Err`, never panics; 65 nested `<DL>` → `Err`.
Commit: `feat: netscape html reader and writer` · Size: M

### IP-03a: Detection, JSON writer, run pipeline
Traces: FR-2, FR-3, FR-4, FR-8 (placeholder), FR-9 · TRD §4, §5
1. `src/detect.rs`: `pub enum Format { Html, Chrome, FirefoxJson, FirefoxLz4, FirefoxSqlite, Safari }`, `pub fn sniff(bytes: &[u8], path: &Path) -> anyhow::Result<Format>` per research §6. JSON check only when first non-whitespace byte is `{`: parse `serde_json::Value`; object with `roots` → Chrome; `type == "text/x-moz-place-container"` → FirefoxJson. ZIP and unknown → errors with hints exactly as research §6 / design brief §5.
2. `src/writers/json.rs`: `{"katalog": 1, "bookmarks": [...]}` via `serde_json::to_writer_pretty`, then `\n`.
3. `src/lib.rs` `run`: for each input, read with the limit (TRD §4; `PermissionDenied` on a path containing `Library/Safari` → error with Full Disk Access hint); sniff; dispatch (`Html` → `readers::html::read(&String::from_utf8_lossy(&bytes))`; others `bail!("{format:?} not supported yet")`); `.with_context(|| path.display().to_string())`; concatenate in CLI order. Category mode: set every `category` to `Some("Uncategorized")` (rules come in IP-09) and stable-sort per TRD §3. Folder mode: keep order. Resolve output format (TRD §4). Write to stdout (locked, buffered) when no `-o`; with `-o`, plain `File::create` for now (IP-03b replaces it).
4. Tests (`tests/cli.rs`): HTML fixture → JSON on stdout parses and has the expected count; `-o out.html` output re-reads to the same bookmarks (folder mode); fixture copied to `x.txt` is detected; unknown-format file → exit 1, stderr contains the path; one good + one bad input → exit 1; zero-bookmark HTML (`<DL><p></DL><p>`) → valid JSON with empty list; default run (category) puts all in `Uncategorized`.
Commit: `feat: format detection, json output and run pipeline` · Size: M

### IP-03b: Output safety
Traces: FR-5, NFR-DATA-1 · TRD §6
1. Dep `tempfile`. If `-o` set: if it exists and canonicalises equal to any input's canonical path → error `output is also an input: <path>`. Write to `tempfile::NamedTempFile::new_in(parent_or_cwd)`, flush, then `persist(path)` with `--force`, else `persist_noclobber(path)` and map `AlreadyExists` to `output exists: <path>\nhint: pass --force to overwrite`.
2. Tests: existing output without `--force` → exit 1, file content unchanged; `--force` overwrites; `-o` equal to an input (relative vs absolute spelling) → exit 1, input unchanged; failing run (bad input) leaves no output file and no stray temp file in the dir.
Commit: `feat: atomic output with overwrite protection` · Size: S

### IP-04: Chromium reader
Traces: FR-1, FR-9 · research §3 · TRD §5.3
`src/readers/chrome.rs`: serde `struct File { roots: Roots }`, `struct Roots { bookmark_bar: Option<Node>, other: Option<Node>, synced: Option<Node> }` (unknown keys ignored), `struct Node { #[serde(rename = "type")] kind: String, #[serde(default)] name: String, url: Option<String>, date_added: Option<String>, #[serde(default)] children: Vec<Node> }`. Roots → `Toolbar`/`Other`/`Mobile`; the root's own `name` is not added to the path. Date: parse `u64`, `0` → None, else `(µs / 1_000_000) as i64 - 11_644_473_600` (use checked/saturating ops). `sources = ["chrome"]`. Depth limit 64. Wire into `run`.
Tests: `chrome_Bookmarks.json` == `expected/chrome_Bookmarks.json`; **URL→folder pairs equal those from `chrome_export.html`** (FR-9); inline JSON with a bookmark in `synced` → folder `["Mobile"]`; file without `synced` ok; root with extra `sync_transaction_version` key ok; `{"roots": 5}` → Err.
Commit: `feat: chromium bookmarks reader` · Size: S

### IP-05: Firefox JSON and jsonlz4 reader
Traces: FR-1, FR-15, NFR-SEC-2 · research §4b
Dep `lz4_flex` (default features). `src/readers/firefox_json.rs`:
- `read_json(bytes)`: serde `Node { #[serde(rename = "type")] kind, #[serde(default)] title, uri: Option<String>, #[serde(rename = "dateAdded")] date_added: Option<i64>, root: Option<String>, tags: Option<String>, keyword: Option<String>, #[serde(default)] children: Vec<Node> }`. Top-level containers with `root` map per TRD §5.3 (the `placesRoot` node itself adds nothing to the path); other containers add their `title`. `text/x-moz-place` with `uri` → bookmark (`place:` URIs are **kept**; dedupe skips and counts them). Separators ignored. `dateAdded` µs → s. Depth 64.
- `read_lz4(bytes)`: `bytes.get(..8) == Some(b"mozLz40\0")`, size = `u32::from_le_bytes(bytes.get(8..12)?.try_into()?)`; size > 256 MB → Err; `let out = lz4_flex::block::decompress(bytes.get(12..).context("truncated")?, size as usize)?; ensure!(out.len() == size as usize)`; then `read_json(&out)`.
- `sources = ["firefox"]`. Wire both into `run`.
Tests: `firefox_backup.json` == expected; lz4: build header + `lz4_flex::block::compress(&json)` in test, parse == expected; truncated lz4 → Err; declared size 1 GB → Err; wrong magic → Err.
Commit: `feat: firefox json and jsonlz4 reader` · Size: S

### IP-06: Firefox places.sqlite reader
Traces: FR-1, FR-15, NFR-DATA-1, NFR-SEC-2 · research §4a · TRD §6
Dep `rusqlite = { version = "0.43", features = ["bundled"] }`. `src/readers/firefox_sqlite.rs`: `pub fn read(db_bytes: &[u8], src_path: &Path) -> anyhow::Result<Vec<Bookmark>>`.
1. `TempDir`; write `db_bytes` to `tmp/places.sqlite`; if `src_path` + `-wal` exists, copy it with the 256 MB `take` limit to `tmp/places.sqlite-wal`. Re-stat source db + wal (len, mtime) before and after; if changed, redo once.
2. Open:
   ```rust
   use rusqlite::{Connection, OpenFlags, config::DbConfig};
   let conn = Connection::open_with_flags(&tmp_db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
   conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
   conn.pragma_update(None, "trusted_schema", "OFF")?;
   ```
3. Query `SELECT b.id, b.type, b.fk, b.parent, b.title, b.dateAdded, b.guid, p.url, p.title FROM moz_bookmarks b LEFT JOIN moz_places p ON p.id = b.fk ORDER BY b.parent, b.position` into a `HashMap<i64, Row>` plus a `Vec` in that order; keywords: `SELECT place_id, keyword FROM moz_keywords` into `HashMap<i64, String>` (table may be missing → empty map).
4. Folder path: walk `parent` up to the root (`root________`), depth limit 64; root GUIDs map per TRD §5.3. Rows inside the `tags________` subtree: a type-1 row there adds its tag folder's title to tags of every bookmark with the same `fk`; they are not bookmarks. Separators (type 3) ignored. Title: `b.title`, else `p.title`, else empty. `keyword` from map by `fk`. `sources = ["firefox"]`. Bookmark order: depth-first from roots in `position` order (menu, toolbar, unfiled, mobile).
5. Wire into `run` (this format also gets the path).
Tests (DB built in test with only the used columns): menu/toolbar/unfiled/mobile, nested folder, tag, keyword, NULL bookmark title falls back to place title, `place:` URL kept, **WAL case**: create DB with `PRAGMA journal_mode=WAL`, insert rows, keep the writing connection open, read bytes + wal via `read` → rows present; garbage bytes with SQLite magic → Err, no panic.
Commit: `feat: firefox places.sqlite reader (reads a defensive temp copy)` · Size: M

### IP-07: Safari plist reader
Traces: FR-1 · research §5 · TRD §5.3
Dep `plist`. `src/readers/safari.rs`: `plist::Value::from_reader(std::io::Cursor::new(bytes))`; recursive walk (depth 64) on dicts by `WebBookmarkType`: `WebBookmarkTypeList` → folder (`Title`; root titles mapped per TRD §5.3; the unnamed root adds nothing; root-level items outside the canonical roots get `Other` prepended), `WebBookmarkTypeLeaf` → bookmark (`URLString`; `URIDictionary.title`; `ReadingList.DateAdded` → unix seconds if present), `WebBookmarkTypeProxy` → skip. `sources = ["safari"]`. Wire into `run`.
Tests: `safari_Bookmarks.plist` (XML) == `expected/safari_Bookmarks.json`; same value re-serialised in test with `Value::to_writer_binary` parses == expected; plist whose root is an array → Err.
Commit: `feat: safari bookmarks.plist reader` · Size: S

### IP-08: Normalise and dedupe
Traces: FR-6, FR-7, G-2 · TRD §5.1, §5.2
Dep `url`. `src/dedupe.rs`: `pub enum Key { Skip, Exact(String), Norm(String) }`, `pub fn key(url: &str) -> Key` (TRD §5.1, rule by rule), `pub struct Deduped { pub bookmarks: Vec<Bookmark>, pub merged: usize, pub skipped: usize, pub bookmarklets: usize }`, `pub fn dedupe(v: Vec<Bookmark>) -> Deduped` (TRD §5.2; `HashMap<String, usize>` index into the output vec; first-seen position kept). Called in `run` right after reading. Keep `Deduped` counts for the summary.
Tests: table test of every `key()` rule incl. negatives: `#L10` vs `#L20` differ, `#/a` vs `#/b` differ, `#:~:text=x` dropped, `?id=1` vs `?id=2` differ, `?b=1&a=2` == `?a=2&b=1`, `?si=x` dropped on youtube only; merge test per §5.2 rule; `tests/fixtures/dedupe.html` read + `dedupe` == `expected/dedupe.json` (`bookmarks` list and the three counts; 12 groups merged, 8 near-miss pairs kept, 3 skipped, 1 bookmarklet = bookmarklets in the output).
Commit: `feat: url normalisation and duplicate merging` · Size: M

### IP-09: Taxonomy, domain rules, category mode
Traces: FR-8, FR-10 · TRD §5.4 (1–2) · `docs/sdlc/taxonomy.md`
Copy the categories and the rules table from `docs/sdlc/taxonomy.md` verbatim into `src/categorize/taxonomy.rs` (`pub const CATEGORIES: &[(&str, &str)]`, `pub const UNCATEGORIZED: &str`) and `src/categorize/rules.rs` (`pub fn by_domain(url: &str) -> Option<&'static str>`; host or parent-domain match, `www.` stripped). `src/categorize/mod.rs`: `pub fn categorize(v: &mut [Bookmark], use_model: bool) -> anyhow::Result<()>`: rules first; remaining → `Uncategorized` for now. Replace the IP-03a placeholder.
Tests: every rules row in taxonomy.md maps; `gist.github.com` → Development; `notgithub.com` → None; CLI `--no-model` gives categories for rule hosts and `Uncategorized` otherwise.
Commit: `feat: category mode with built-in domain rules` · Size: S

### IP-10: Pinned model download, cache, musl CI job
Traces: FR-11, FR-14, NFR-SEC-1 · TRD §5.4 (4–5), §8
Deps `ureq = "3.6"`, `sha2 = "0.11"`. `src/categorize/download.rs`:
- `REVISION`, `FILES: [(&str, &str, u64); 3]` from research §7 (exact sizes: `config.json` 743, `tokenizer.json` 711396, `model.safetensors` 133466304).
- `fn cache_root() -> Result<PathBuf>` per TRD §2 (no crate).
- `pub fn load_files() -> Result<[Vec<u8>; 3]>`: dir = `KATALOG_MODEL_DIR` or cache; for each file: if present, read into memory, verify; if `KATALOG_MODEL_DIR` set, any problem → error naming the file; otherwise missing/bad → download (once retry) then read + verify.
- Hashing (sha2 0.11 has no `io::Write` and digest has no `{:x}`):
  ```rust
  use sha2::{Digest, Sha256};
  fn hex(d: impl AsRef<[u8]>) -> String { d.as_ref().iter().map(|b| format!("{b:02x}")).collect() }
  let ok = bytes.len() as u64 == size && hex(Sha256::digest(&bytes)) == sha;
  ```
- Download:
  ```rust
  let agent: ureq::Agent = ureq::Agent::config_builder().https_only(true).build().into();
  let resp = agent.get(&url).call()?;
  let mut r = resp.into_body().into_reader();          // not read_to_vec (10 MB cap)
  let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
  let (mut h, mut n, mut buf) = (Sha256::new(), 0u64, vec![0u8; 64 * 1024]);
  loop { let k = std::io::Read::read(&mut r, &mut buf)?; if k == 0 { break }
         n += k as u64; anyhow::ensure!(n <= size, "{name}: larger than expected");
         h.update(&buf[..k]); std::io::Write::write_all(&mut tmp, &buf[..k])?; /* progress */ }
  anyhow::ensure!(n == size && hex(h.finalize()) == sha, "{name}: checksum mismatch");
  tmp.persist(dir.join(name))?;
  ```
- Progress when stderr is a TTY: `\rdownloading model {mb}/{total} MB`.
- Errors: download failure → `model download failed: {url}: {e}\nhint: run with --no-model to categorise by domain rules only`.
- CI: add job `musl` to `ci.yml`: ubuntu-24.04, `sudo apt-get install -y musl-tools`, `rustup target add x86_64-unknown-linux-musl`, env `CC_x86_64_unknown_linux_musl: musl-gcc`, `cargo build --release --target x86_64-unknown-linux-musl`. If `aws-lc-sys` fails there, apply the TRD §12 ring fallback.
Tests: `hex(Sha256::digest(b"abc"))` == `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`; `KATALOG_MODEL_DIR` with a wrong-content `config.json` → Err mentioning `config.json`; `#[ignore]` test: download into a temp `KATALOG`-style dir, corrupt `config.json`, call again → it is re-downloaded and verifies (set cache root via `XDG_CACHE_HOME`/`HOME` override in the test).
Commit: `feat: pinned, size- and hash-verified model download` · Size: M

### IP-11a: Embedder
Traces: FR-11 · TRD §5.4 (3, 5)
Deps `candle-core = "0.11"`, `candle-nn = "0.11"`, `candle-transformers = "0.11"`, `tokenizers = { version = "0.23", default-features = false, features = ["fancy-regex"] }`. `src/categorize/embed.rs`:
```rust
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config};
use tokenizers::{PaddingParams, PaddingStrategy, Tokenizer, TruncationParams};

pub struct Embedder { model: BertModel, tok: Tokenizer }
impl Embedder {
    pub fn new([config, tokenizer, weights]: [Vec<u8>; 3]) -> anyhow::Result<Self> {
        let cfg: Config = serde_json::from_slice(&config)?;
        let vb = VarBuilder::from_buffered_safetensors(weights, DType::F32, &Device::Cpu)?;
        let model = BertModel::load(vb, &cfg)?;
        let mut tok = Tokenizer::from_bytes(&tokenizer).map_err(anyhow::Error::msg)?;
        tok.with_padding(Some(PaddingParams { strategy: PaddingStrategy::BatchLongest, ..Default::default() }));
        tok.with_truncation(Some(TruncationParams { max_length: 64, ..Default::default() })).map_err(anyhow::Error::msg)?;
        Ok(Self { model, tok })
    }
    /// L2-normalised CLS embeddings, one per text.
    pub fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        let mut out = Vec::with_capacity(texts.len());
        for chunk in texts.chunks(64) {
            let enc = self.tok.encode_batch(chunk.to_vec(), true).map_err(anyhow::Error::msg)?;
            let (n, l) = (enc.len(), enc.first().map_or(0, |e| e.get_ids().len()));
            let flat = |f: fn(&tokenizers::Encoding) -> &[u32]| enc.iter().flat_map(|e| f(e).to_vec()).collect::<Vec<u32>>();
            let ids = Tensor::from_vec(flat(|e| e.get_ids()), (n, l), &Device::Cpu)?;
            let types = Tensor::from_vec(flat(|e| e.get_type_ids()), (n, l), &Device::Cpu)?;
            let mask = Tensor::from_vec(flat(|e| e.get_attention_mask()), (n, l), &Device::Cpu)?;
            let h = self.model.forward(&ids, &types, Some(&mask))?;          // (n, l, 384)
            let cls = h.narrow(1, 0, 1)?.squeeze(1)?;                         // (n, 384)
            let norm = cls.broadcast_div(&cls.sqr()?.sum_keepdim(1)?.sqrt()?)?;
            out.extend(norm.to_vec2::<f32>()?);
        }
        Ok(out)
    }
}
```
Adjust only what the compiler demands; keep CLS pooling and normalisation. Empty `texts` → empty vec.
Tests (`#[ignore]`, need the model): vectors have len 384 and norm ≈ 1.0; `cos("rust programming language", "cargo crates compiler")` > `cos("rust programming language", "chocolate cake recipe")`.
Commit: `feat: bge-small embedder on candle` · Size: M

### IP-11b: Classifier and wiring
Traces: FR-11, FR-12 · TRD §5.4 (3)
In `embed.rs`: `pub const MIN_SCORE: f32 = 0.0; pub const MIN_MARGIN: f32 = 0.0;` (calibrated in IP-11c). `pub fn bookmark_text(b: &Bookmark) -> String` per TRD §5.4. `pub fn classify(e: &Embedder, texts: &[String], min_score: f32, min_margin: f32) -> Result<Vec<&'static str>>` (category vectors embedded once; argmax dot; abstain rule). In `categorize()`: when `use_model` and some bookmarks lack a rule match → `download::load_files()` → `Embedder::new` → classify those; progress line `\rcategorising i/n` on TTY.
Tests: `bookmark_text` examples (path words split, numbers dropped, folder last); abstain rule unit-tested with hand-made vectors (no model).
Commit: `feat: embedding classifier with abstain rule` · Size: S

### IP-11c: Eval, calibration, timing
Traces: G-3, FR-12, NFR-PERF-1 · TRD §8
1. `tests/eval.rs` `#[ignore] fn eval_accuracy`: load `KATALOG_EVAL_TSV` (default `.bookmarks/labeled.tsv`; if missing, print a notice and return); header row skipped; columns `url, title, folder, expected` where `expected` is `|`-separated acceptable labels; build `Bookmark { folder: vec![folder], .. }`; compute (a) rules-only, (b) rules+model accuracy — **lenient** (prediction ∈ acceptable set) and **strict** (prediction == first label) — for a grid `MIN_SCORE ∈ {0.0, 0.40, 0.45, …, 0.70}` × `MIN_MARGIN ∈ {0.0, 0.01, …, 0.06}`; choose the grid point with best lenient accuracy; print it, strict accuracy at that point, the rules-only baseline and the misses (`expected → got: title`); assert best lenient ≥ 0.75.
2. Set `MIN_SCORE`/`MIN_MARGIN` to the best grid point; record the table in `docs/lifecycle/status.md`.
3. If < 0.75: **stop and report** the numbers. Do not edit labels, taxonomy or rules.
4. Timing: `#[ignore] fn perf_10k` builds 10 000 synthetic bookmarks (cycle the `expected/*.json` fixture bookmarks with `?n={i}` appended to each URL), times read-free pipeline parts: dedupe (< 1 s, assert) and model categorisation (print only). Run `cargo test --release -- --ignored --nocapture`; record numbers in status.md.
5. No CI eval job (ADR-12: eval data is private). Never print, copy or commit rows of `.bookmarks/` outside the local test output.
Commit: `test: categorisation eval, calibrated thresholds, perf timing` · Size: M

### IP-12: Summary, colours, help, README
Traces: FR-13, NFR-UX-1 · Design Brief §4–6
1. `Summary { files, read, merged, skipped, bookmarklets, written, groups }` printed by `run` to stderr per design brief §6 unless `-q`. Colour only when `std::io::stderr().is_terminal()` and `NO_COLOR` unset (raw ANSI). `main` styles `error:` red and lines starting `hint:` yellow under the same condition.
2. clap `after_help`: 3 examples + default bookmark file paths per browser/OS (research doc), note on Safari ZIP export.
3. `README.md`: what/why; install (tarball steps, `install.sh` one-liner if public); usage examples; supported formats + paths (incl. `AccountBookmarks`, `EncryptedBookmarks2` note); categories list; model note (133 MB, location, `KATALOG_MODEL_DIR`, `--no-model`); privacy statement; Safari Full Disk Access; macOS quarantine (`xattr -d com.apple.quarantine katalog`); how to import the HTML into Chrome, Firefox (lands in Bookmarks Menu), Safari; "What is not kept" list (PRD §2).
4. Tests: with `NO_COLOR=1`, stderr has no `\x1b`; `-q` → empty stderr on success; summary mentions `merged` count on the dedupe fixture.
Commit: `feat: styled summary, hints and help; docs: readme` · Size: S

### IP-13: Release workflow, installer, dependabot, changelog
Traces: NFR-PORT-1, NFR-SEC-3 · TRD §8 · docs/ops/release-plan.md
1. `.github/workflows/release.yml` exactly per TRD §8 (top-level `permissions: contents: read`; build matrix with `fail-fast: false`; Linux `sudo apt-get install -y musl-tools`, `rustup target add $T`, `CC_*` env; static assert; staged packaging; `.sha256` written from inside the dir; `actions/upload-artifact` name `katalog-$T`; `publish` job `needs: build`, `if: github.event_name == 'push'`, `permissions: contents: write`, version check, `download-artifact` with `pattern`/`merge-multiple`, `gh release create … --verify-tag`). No `rust-cache` in release. Actions pinned by SHA.
2. If public (ADR-10): add `actions/attest-build-provenance` in `publish` (`subject-path: dist/*.tar.gz`, `id-token: write`, `attestations: write`) and `install.sh` per TRD §8; check with `sh -n install.sh` and run it once against a local `file://`-free dry run (`KATALOG_INSTALL_DIR=$(mktemp -d)`) after the first release only.
3. `.github/dependabot.yml`: `cargo` and `github-actions`, weekly.
4. `CHANGELOG.md` (Keep a Changelog): `## [Unreleased]` with v0.1.0 features.
Commit: `ci: release workflow for linux and macos, dependabot, changelog` · Size: M

### IP-14: Pre-launch gate and push (orchestrator)
1. Full suite incl. `--ignored`; update `traceability.md` and `status.md`; vibe-style ship check of applicable items (no secrets, input validation, deps via `cargo deny`).
2. Push `main` (after Q-1 decision); confirm CI green (test, deny, musl, eval).
3. Trigger `release.yml` via `workflow_dispatch`; confirm 4 artifacts build and Linux ones are static.
4. Owner: import an HTML output into Chrome, Firefox and Safari (G-4); cut tag when ready.
Commit: `docs: lifecycle status and traceability for v0.1.0`

## Definition of done (every step)
fmt, clippy, tests green; acceptance met; frozen files untouched; TRD/README updated if behaviour changed; no new `unwrap` on input data; committed.

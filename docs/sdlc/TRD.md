# TRD: Katalog v1

Version: 0.2   Status: In review   Owner: Abrar   Last updated: 2026-12-06
Depends on: PRD 0.2, docs/research/browser-formats.md 0.2
Changelog: 0.1 first draft · 0.2 council review: MSRV 1.89, fancy-regex tokenizer, no mmap/unsafe, no `directories`, fragments kept in key, HTML root mapping, abstain rule, keyword field, input order in folder mode, release fixes, cargo-deny

## 1. Architecture
App shape: **local CLI, offline** (one optional HTTPS download of model files). No server, no accounts.

```mermaid
flowchart LR
  in[input files] --> sniff[detect format] --> read[readers/*] --> list[Vec&lt;Bookmark&gt;]
  list --> dedupe[normalise + dedupe + skip] --> cat{--group}
  cat -- category --> rules[domain rules] --> model[embedding classifier] --> out
  cat -- folder --> out[writers: json / html] --> file[stdout or -o file]
  model -. first run .-> hf[(huggingface.co pinned revision)]
```

Pipeline is a flat `Vec<Bookmark>`: every reader returns the same flat list in document order, every stage maps the list, writers build any tree they need. No tree type in the core.

## 2. Stack
| Layer | Choice | Version | Why |
|-------|--------|---------|-----|
| Language | Rust, edition 2021 | `rust-version = "1.89"` (rusqlite 0.43 floor); `rust-toolchain.toml` pins 1.96.1 | User choice; static binaries |
| CLI | `clap` (derive) | 4.6 | Standard |
| Errors | `anyhow` | 1 | App-level errors with context |
| JSON | `serde`, `serde_json` | 1 | Chromium/Firefox/Katalog JSON |
| URLs | `url` | 2.5 | WHATWG parsing for normalisation |
| HTML read | `regex` + `html-escape` | 1 / 0.2 | Netscape HTML is line-oriented tag soup; small tokenizer (ADR-6) |
| Safari | `plist` | 1.10 | Pure Rust, binary + XML |
| Firefox DB | `rusqlite` (`bundled`) | 0.43 | Bundled SQLite |
| Firefox lz4 | `lz4_flex` (default features: safe decode) | 0.14 | Pure Rust LZ4 block |
| Temp files | `tempfile` | 3 | sqlite copy; atomic output; `.part` downloads |
| Model | `candle-core`, `candle-nn`, `candle-transformers` | 0.11 | Pure Rust inference, BERT, CPU |
| Tokenizer | `tokenizers = { version = "0.23", default-features = false, features = ["fancy-regex"] }` | 0.23 | Same config candle already uses; no C (`onig`) |
| Download | `ureq` (default rustls) | 3.6 | Small blocking HTTPS client. Pulls `aws-lc-sys` (C, prebuilt for musl) — see §12 |
| Integrity | `sha2` | 0.11 | Verify pinned model files |
| Dev | `assert_cmd`, `predicates` | latest | CLI integration tests |

Cache dir without a crate: `$XDG_CACHE_HOME` or `$HOME/.cache` on Linux, `$HOME/Library/Caches` on macOS (`cfg!(target_os = "macos")`), then `/katalog`.

## 3. Data model
`src/model.rs`:

```rust
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<i64>,          // unix seconds
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<String>,     // SHORTCUTURL / Firefox keyword
    #[serde(default)]
    pub folder: Vec<String>,         // canonical path, e.g. ["Toolbar", "Dev"]
    #[serde(default)]
    pub sources: Vec<String>,        // "chrome" | "firefox" | "safari" | "html"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}
```

Katalog JSON (DATA-1), deterministic (no timestamps):
```json
{ "katalog": 1, "bookmarks": [ { "url": "...", "title": "...", "added": 1700000000, "tags": ["x"], "keyword": "gh", "folder": ["Toolbar"], "sources": ["chrome","firefox"], "category": "Development" } ] }
```
Order: folder mode = input order (CLI file order, then document order). Category mode = stable sort by (category, title lowercase, url).

| ID | Store | Personal data? | Retention | Deleted by |
|----|-------|----------------|-----------|------------|
| DATA-1 | Output file chosen by user | Yes (browsing interests) | User's | User |
| DATA-2 | Model cache `<cache>/katalog/bge-small-en-v1.5/<rev>/` | No | Until user deletes | User |
| DATA-3 | Temp copy of `places.sqlite` (+ `-wal`) | Yes | Run duration | `TempDir` drop |

## 4. CLI contract
```
katalog [OPTIONS] <INPUT>...

  -o, --output <FILE>     write here instead of stdout
  -f, --format <FMT>      json | html   (default: -o extension .html/.htm → html, else json)
  -g, --group <MODE>      category | folder   (default: category)
      --no-model          rules only; no download, no model
      --force             overwrite existing output file
  -q, --quiet             no summary on stderr
  -h, --help / -V, --version
```
Env: `KATALOG_MODEL_DIR` (use these model files, verify, never download), `NO_COLOR`.
Exit codes: 0 ok, 1 runtime error, 2 usage error (clap).
Input reading: `File::open(p)?.take(LIMIT + 1).read_to_end(&mut buf)`; `buf.len() > LIMIT` → error. `LIMIT = 256 * 1024 * 1024`. Never trust `metadata().len()`.
Errors with a hint carry it in the message as a second line: `anyhow!("permission denied: {path}\nhint: …")`. `main` prints `error: ` + message, styling lines that start with `hint:`.

`Args` lives in `src/lib.rs` (`#[derive(clap::Parser)] pub struct Args`); `main.rs` only parses, calls `katalog::run(&args)`, prints errors, sets the exit code.

## 5. Module layout and algorithms
```
src/main.rs        parse Args → run(); error printing; exit codes
src/lib.rs         Args, run(): read all → dedupe → categorise → write; Summary
src/model.rs       Bookmark
src/detect.rs      Format enum + sniff(&[u8]) -> Result<Format>
src/readers/{html,chrome,firefox_json,firefox_sqlite,safari}.rs
src/writers/{json,html}.rs
src/dedupe.rs      key(url) -> Key; dedupe(Vec) -> Deduped { bookmarks, merged, skipped, bookmarklets }
src/categorize/{mod.rs,taxonomy.rs,rules.rs,download.rs,embed.rs}
```
Every recursive walk (HTML folder stack, Chromium/Firefox JSON, plist, sqlite parent chain, HTML writer) stops with an error at depth > 64.

### 5.1 URL normalisation key (dedupe only; output keeps a real URL)
`enum Key { Skip, Exact(String), Norm(String) }`
1. Scheme (lowercased) in `place, chrome, about, edge, brave, vivaldi, opera, moz-extension, chrome-extension, safari-extension, view-source` → `Skip` (counted, removed).
2. `javascript, data, file, mailto, tel` → `Exact(original)`; `javascript:` also counted as bookmarklet.
3. Parse with `url::Url`. Failure → `Exact(trimmed original)`.
4. Key string = host (with leading `www.` removed) + port if non-default + path + `?query` + `#fragment`. Scheme is left out, so `http` and `https` share a key.
5. Query: drop `utm_*`, `fbclid`, `gclid`, `dclid`, `gbraid`, `wbraid`, `msclkid`, `yclid`, `twclid`, `ttclid`, `li_fat_id`, `mc_cid`, `mc_eid`, `mkt_tok`, `igshid`, `srsltid`, `_ga`, `_hsenc`, `_hsmi`; drop `si` only on hosts `youtube.com`, `youtu.be`, `open.spotify.com`. **Stable-sort** remaining pairs by key. No `?` when empty.
6. Fragment: kept. Dropped only when empty or starting with `:~:text=`.
7. Path: drop one trailing `/` unless path is `/`.

### 5.2 Merge rule for duplicates
First-seen is the base (CLI file order, then document order); its position is kept. Then: URL = first `https` one if base is `http`; title = longest non-empty after trim; `added` = earliest `Some`; `tags` = sorted, deduped union; `sources` = sorted, deduped union; `keyword` = first `Some`; `folder` = base's. Empty title after merge → URL host (or the URL).

### 5.3 Folder canonicalisation (readers)
| Source | Toolbar | Menu | Other | Mobile | Reading List |
|--------|---------|------|-------|--------|--------------|
| Chromium JSON | `roots.bookmark_bar` | — | `roots.other` | `roots.synced` | — |
| Firefox sqlite/JSON | `toolbar_____` / `toolbarFolder` | `menu________` / `bookmarksMenuFolder` | `unfiled_____` / `unfiledBookmarksFolder` | `mobile______` / `mobileFolder` | — |
| Safari plist | `BookmarksBar` | `BookmarksMenu` | — | — | `com.apple.ReadingList` |
| Netscape HTML | `<H3 PERSONAL_TOOLBAR_FOLDER="true">`; Safari flavour: top-level `<H3>Favorites</H3>` | Safari flavour: top-level `<H3>Bookmarks Menu</H3>` | `<H3 UNFILED_BOOKMARKS_FOLDER="true">` | — | `<H3 id="com.apple.ReadingList">` |

Root prefix rule: a bookmark whose path does not start with a canonical root (loose top-level items and top-level user folders) gets a default root prepended: Safari plist → `Other`; Netscape HTML → `Menu` in Firefox flavour, else `Other`.
HTML flavours (pre-scan of the whole file, case-insensitive): **Firefox** = contains `UNFILED_BOOKMARKS_FOLDER`; **Safari** = contains neither `UNFILED_BOOKMARKS_FOLDER` nor `PERSONAL_TOOLBAR_FOLDER` (Safari also omits the outer `<DL>`); **Chrome/generic** = otherwise. The Safari-flavour name mapping applies to top-level `<H3>` only.
A Chromium JSON root folder name is never part of the path except via this table. Chrome HTML cannot tell Mobile from Other (both written loose), so the FR-9 cross-check fixture has an empty `synced` root.

### 5.4 Categorisation
1. **Taxonomy** (`taxonomy.rs`): `pub const CATEGORIES: &[(&str, &str)]` — 20 `(name, description)` pairs, frozen in `docs/sdlc/taxonomy.md` (written by the plan owner with the eval set). Plus `UNCATEGORIZED = "Uncategorized"`.
2. **Rules** (`rules.rs`): ~60 host suffix → category. Match host or any parent domain, `www.` stripped (`gist.github.com` → github.com rule; `notgithub.com` no match). Rules win over the model.
3. **Model** (`embed.rs`), unless `--no-model`, for bookmarks without a rule match:
   - Text: `"{title} | {host} {path words} | {last folder name}"` (path words: split path on `/-_.` and drop pure numbers), tokenizer truncation 64.
   - Category vectors: embed `"{name}: {description}"` once per run.
   - Bookmark texts get bge's query instruction prepended (`Represent this sentence for searching relevant passages: `); category texts don't.
   - Batches of 64; CLS pooling; L2-normalise; cosine = dot product.
   - Abstain rule: best < `MIN_SCORE` or best − second < `MIN_MARGIN` → `Uncategorized`. Both are `pub const` in `embed.rs`, calibrated by the eval (IP-11c). Probe data: correct matches 0.55–0.71, junk 0.63 vs 0.58 second, so the margin matters more than the absolute score.
   - Progress on stderr when TTY: `\rcategorising 640/3597`.
4. **Download** (`download.rs`): constants `REVISION` and `FILES: [(name, sha256, size)]` (research §7). URL `https://huggingface.co/BAAI/bge-small-en-v1.5/resolve/{REVISION}/{name}`. Agent with `https_only(true)`; redirects to HF CDN hosts allowed (hash covers integrity). Stream body (`into_body().into_reader()`, **not** `read_to_vec`, which caps at 10 MB) into a `tempfile::NamedTempFile` in the cache dir, hashing as it goes; stop with an error once bytes > size. Verify size + hash, then `persist` to the final name. Mismatch → retry once, then error.
5. **Loading**: read each file into memory, verify size + SHA-256 on that buffer, then build from the same buffer (`VarBuilder::from_buffered_safetensors`, `Tokenizer::from_bytes`, `serde_json::from_slice`). No mmap, no `unsafe`. `KATALOG_MODEL_DIR` set → load and verify from there; never download.

### 5.5 Writers
- JSON: §3 shape, `serde_json::to_writer_pretty`, trailing newline.
- HTML (must match Chrome's line-based importer):
  ```
  <!DOCTYPE NETSCAPE-Bookmark-file-1>
  <!-- This is an automatically generated file.
       It will be read and overwritten.
       DO NOT EDIT! -->
  <META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
  <TITLE>Bookmarks</TITLE>
  <H1>Bookmarks</H1>
  <DL><p>
      <DT><H3>Folder</H3>
      <DL><p>
          <DT><A HREF="…" ADD_DATE="…" TAGS="…" SHORTCUTURL="…">Title</A>
      </DL><p>
  </DL><p>
  ```
  Each `<DT><H3>…</H3>` and `<DT><A …>…</A>` on exactly one line. Replace `\r`, `\n`, `\t` in titles/folder names with a space. Escape text with `html_escape::encode_text`, attributes with `encode_double_quoted_attribute`. `ADD_DATE` when known, `TAGS` when non-empty, `SHORTCUTURL` when keyword set. Folder mode: Toolbar folder gets `PERSONAL_TOOLBAR_FOLDER="true"`.
  - Folder algorithm (no tree): bookmarks grouped so each folder's items are contiguous (stable sort by folder path keeps first-seen order inside groups — use the index of first appearance of each path as sort key). Walk the list keeping `open: Vec<String>`; for each bookmark, close (`</DL><p>`) until `open` is a prefix of its path, then open (`<DT><H3>name</H3>` + `<DL><p>`) the remaining components; write the `<A>`. Close all at end. Category mode = same algorithm with path `[category]`.

## 6. Security architecture
- Inputs untrusted: no `unwrap`/`expect`/unchecked indexing on input data; size limit via `take`; depth ≤ 64; lz4 output length must equal the declared size; malformed-input test per reader.
- `places.sqlite`: write the already-read (size-limited) bytes to `TempDir/places.sqlite`; copy `-wal` (≤ 256 MB, `take`) if present next to it; re-stat source db/wal mtime+size after copy, retry once if changed. Open the copy with `SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX`, then `conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)` and `PRAGMA trusted_schema = OFF`.
- Output: `NamedTempFile::new_in(parent)`, write, then `persist_noclobber` (no `--force`) or `persist` (`--force`). Output == input check by canonical path.
- Network: HTTPS only, pinned revision, size + SHA-256 verified, no user data sent.
- `javascript:` bookmarklets are kept (user data) and counted in the summary so users notice them.
- CI: `cargo deny check advisories licenses` (`deny.toml`) on push/PR and weekly `schedule`; Dependabot (cargo + github-actions); all actions pinned to full commit SHA with a `# vX` comment; `permissions: contents: read` at workflow top level; only the publish job gets `contents: write` (+ `id-token: write`, `attestations: write` if attestations are enabled).
- n/a: TLS pinning, WAF/edge, auth, rate limits, server logging.

## 7. Third-party services
| Vendor | Purpose | Data sent | Notes |
|--------|---------|-----------|-------|
| Hugging Face | Model file hosting | None (plain GET; IP visible to HF) | Pinned revision, size + hash |
| GitHub | Code, CI, Releases | None from users | |

## 8. Environments, build and release
- Dev: `cargo build/test` on macOS/Linux, toolchain from `rust-toolchain.toml`.
- CI (`ci.yml`, push + PR + weekly schedule): `test` job on `ubuntu-24.04` + `macos-15` (fmt, clippy `-D warnings`, test); `deny` job (`EmbarkStudios/cargo-deny-action`); `musl` job from IP-10 on: `cargo build --release --target x86_64-unknown-linux-musl` with `musl-tools`, `CC_x86_64_unknown_linux_musl=musl-gcc`; no eval job (eval data is private, ADR-12); `#[ignore]` tests that need the model or `.bookmarks/` are run locally.
- Release (`release.yml`): triggers `push: tags: ['v*']` and `workflow_dispatch`. Jobs: `build` matrix → `publish` (only `if: github.event_name == 'push'`).
  | Target | Runner | Env |
  |--------|--------|-----|
  | `x86_64-unknown-linux-musl` | `ubuntu-24.04` | `CC_x86_64_unknown_linux_musl=musl-gcc` |
  | `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` | `CC_aarch64_unknown_linux_musl=musl-gcc` |
  | `aarch64-apple-darwin` | `macos-15` | `MACOSX_DEPLOYMENT_TARGET=12.0` |
  | `x86_64-apple-darwin` | `macos-15` | `MACOSX_DEPLOYMENT_TARGET=12.0` |
  Build: `cargo build --release --locked --target $T`; Linux: assert static (`file target/$T/release/katalog | grep -q 'statically linked'`). Package from a staging dir: `mkdir -p pkg && cp target/$T/release/katalog README.md LICENSE pkg/ && tar czf katalog-$T.tar.gz -C pkg .`; `(cd` into the dir`) shasum -a 256 katalog-$T.tar.gz > katalog-$T.tar.gz.sha256`. Upload artifact `katalog-$T`.
  Publish: verify tag `v$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[0].version')` == `$GITHUB_REF_NAME`; `actions/download-artifact` with `pattern: katalog-*`, `merge-multiple: true`, `path: dist`; `gh release create "$GITHUB_REF_NAME" dist/* --repo "$GITHUB_REPOSITORY" --verify-tag --generate-notes` with `GH_TOKEN: ${{ github.token }}`.
  Asset names carry no version, so `releases/latest/download/katalog-<target>.tar.gz` always works.
- `install.sh` (only if the repo is public, ADR-10): whole body in `main() { … }; main "$@"`; `set -eu`; OS/arch detect (`uname -s/-m`; on macOS x86_64 check `sysctl -n hw.optional.arm64` for Rosetta → use aarch64); `mktemp -d` + `trap` cleanup; download tarball + `.sha256` from `releases/latest/download` (or `releases/download/$VERSION`); compare hash strings using `sha256sum` or `shasum -a 256`, whichever exists; `install -m 755` into `${KATALOG_INSTALL_DIR:-$HOME/.local/bin}`; print a PATH hint, never edit rc files.
- macOS binaries unsigned (ADR-8).

## 9. Observability
Local CLI: summary on stderr; errors with file context. No telemetry.

## 10. Performance budgets
NFR-PERF-1. Embedding batch 64, truncation 64, CPU only.

## 11. Decision log
| ID | Date | Decision | Options considered | Trade-off accepted | Owner |
|----|------|----------|--------------------|--------------------|-------|
| ADR-1 | 2026-12-06 | Categorise with embedded `bge-small-en-v1.5` via candle, abstain on low score/margin | Ollama, embedded llama.cpp, page fetch, rules only | 133 MB first-run download; English-centric; fixed taxonomy | Abrar |
| ADR-2 | 2026-12-06 | Read all native stores + HTML | HTML only | C dep (bundled SQLite), Safari FDA prompt | Abrar |
| ADR-3 | 2026-12-06 | GitHub Releases (+ install.sh if public) | Homebrew tap, crates.io | No package-manager updates in v1 | Abrar |
| ADR-4 | 2026-12-06 | Outputs: Katalog JSON + Netscape HTML only | Native profile files | Manual import | Abrar |
| ADR-5 | 2026-12-06 | Content sniffing | Extensions, flag | — | Abrar |
| ADR-6 | 2026-12-06 | Netscape HTML via regex tokenizer with quote-aware attribute capture | html5ever tree | Assumes double-quoted attributes (all browser exporters) | Abrar |
| ADR-7 | 2026-12-06 | Any bad input fails the whole run | Skip with warning | Strict, never silently drops bookmarks | Abrar |
| ADR-8 | 2026-12-06 | macOS binaries unsigned in v1 | Developer ID + notarisation | Gatekeeper warning for browser downloads | Abrar (Owner decision) |
| ADR-9 | 2026-12-06 | Push `main` at end, no tag; release verified via `workflow_dispatch` | Local only; push + tag | Tag cut by owner | Abrar |
| ADR-10 | 2026-12-06 | Repo visibility at release time: see open question Q-1 | Public / private | — | Abrar (Owner decision) |
| ADR-11 | 2026-12-06 | Model abstain thresholds are calibrated constants, no CLI flag | `--min-score` flag | Tuning needs a rebuild | Abrar |
| ADR-12 | 2026-12-07 | Taxonomy + fixtures (generated by `tests/fixtures/generate.py`) written by plan owner and frozen. Eval set = 217 of the owner's real bookmarks, labelled by the plan owner, kept **untracked** in `.bookmarks/labeled.tsv` (personal data, never pushed); eval runs locally only | Synthetic eval set in repo + CI eval job | No CI accuracy gate; reproducible only on the owner's machine | Abrar |
| ADR-13 | 2026-12-20 | Opt-in `--fetch`: read `<head>` (≤64 KB, stop at `</head>`/`<body>`) of rule-less pages, append meta/og description to model text. HTTPS only, query/fragment/userinfo stripped, no cookies/Referer, private/loopback/link-local addresses dropped by a custom ureq `Resolver` at connect time (no rebinding window; configured proxy exempt), redirects re-checked by hand (max 3), 16 workers, 5 s timeout; results cached in `page-info.json` (SHA-256 URL keys, 0600, no expiry); `--proxy URL` (fetch only, never the model download; else standard proxy env) incl. SOCKS (`socks-proxy` feature) to hide the user's IP | Keep ADR-1 page-fetch rejection; full page load; fetch for all bookmarks | Network + site sees requester IP unless a proxy is set; first run slower (~14 s per 125 pages); cache keeps failures until deleted; relies on `ureq::unversioned` API (pinned by Cargo.lock). Public test +3.0 lenient / +3.8 strict | Abrar (Owner decision) |
| ADR-14 | 2026-12-20 | User URL rules: `--rules FILE` (JSON array of `{category, match, subcategories}`), checked before built-in rules; host (+subdomains) with optional path prefix; first match wins; rule subcategories classified by the same embedding scorer and thresholds as the taxonomy; output adds optional `subcategory` (JSON) / nested folder (HTML) | Built-in GitHub/GitLab categories; reuse the 21 taxonomy categories as subcategories; GitHub API topics; TOML/line format; default config path | User-written descriptions decide subcategory quality, no eval for them; thresholds tuned for the 21 taxonomy categories; JSON hand-editing | Abrar (Owner decision) |

## 12. Risks and open questions
- Q-1 Repo is **private**: `ubuntu-24.04-arm` runners, artifact attestations and a public `install.sh` need a public repo (or paid plan). Owner decides before IP-13.
- `aws-lc-sys` on musl: prebuilt bindings exist for both musl targets; caught by the musl CI job. Fallback: `ureq` with `default-features = false, features = ["rustls-no-provider", "rustls-webpki-roots"]` + `rustls` with `ring`, calling `rustls::crypto::ring::default_provider().install_default()` once.
- If musl misses NFR-PERF-1 (slow malloc) → ship `*-linux-gnu` built on `ubuntu-22.04` instead and document the glibc 2.35 floor.

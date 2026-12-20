# Architecture: Katalog v0.1

Version: 0.1   Status: Current   Owner: Abrar   Last updated: 2026-12-07
Depends on: TRD 0.2 (design detail and ADRs), taxonomy.md

## 1. Overview

katalog is a single-binary Rust CLI (about 2,800 lines in `src/`). It merges bookmark exports from Chrome, Firefox and Safari, removes duplicates, sorts each bookmark into one of 21 fixed categories, and writes one JSON or Netscape-HTML file that any browser can import.

- **Offline after first use.** The only network call is a one-time, 133 MB download of the embedding model, pinned by revision and SHA-256.
- **CPU only.** Inference runs in-process via Candle; no Python, ONNX runtime or GPU.
- **Read-only on browser data.** Inputs are only read (256 MB cap each); output is written atomically.
- **Non-goals:** sync, writing back into browser profiles, user-defined categories, GUI.
- **Targets:** Linux (static musl, x86_64 + arm64), macOS (arm64 + x86_64).

## 2. Pipeline

```mermaid
flowchart LR
  in[input files] --> sniff[detect::sniff] --> read[readers/*] --> dd[dedupe]
  dd -- category mode --> rules[rules::by_domain]
  dd -- folder mode --> w[writers]
  rules -- rule hit --> w
  rules -- no hit --> emb[bge-small embed + pick]
  emb --> w --> out[output file: temp + atomic rename]
```

`lib.rs::run()` is one straight pass, no concurrency. Any unreadable input aborts the run before anything is written (ADR-7). `--group folder` skips categorisation and keeps each bookmark's folder path. `--no-model` keeps rules but sends every rule miss to `Uncategorized`.

## 3. Modules

Every format converges on `model::Bookmark` (url, title, added, tags, keyword, folder path, sources, category). Readers produce it; every later stage transforms a `Vec<Bookmark>`.

| Module | Responsibility |
|---|---|
| `main.rs` | Parse args; print `error:` / `hint:` on failure |
| `lib.rs` | `run()`: pipeline, 256 MB input cap, output-is-input guard, atomic write, stderr summary |
| `detect.rs` | Format by content, not extension: bplist / XML plist, SQLite, mozLz4, Chrome JSON, Firefox JSON, Netscape HTML; Safari ZIP rejected with a hint |
| `readers/html.rs` | Netscape bookmark HTML (every browser exports it) |
| `readers/chrome.rs` | Chromium `Bookmarks` JSON (Chrome, Edge, Brave) |
| `readers/firefox_json.rs` | Firefox JSON backup, plain or `.jsonlz4` |
| `readers/firefox_sqlite.rs` | `places.sqlite` (+ WAL), opened from a temp copy |
| `readers/safari.rs` | `Bookmarks.plist`, binary or XML |
| `dedupe.rs` | URL normalisation + merge; drops browser-internal schemes, keeps `javascript:` / `data:` / `mailto:` exact, strips 18 tracking params |
| `categorize/rules.rs` | 103 single-purpose host rules, subdomain-aware |
| `categorize/embed.rs` | BERT embedder, bookmark text, abstain rule |
| `categorize/download.rs` | Pinned model fetch, cache, size + SHA-256 check |
| `categorize/taxonomy.rs` | 21 categories + `Uncategorized` |
| `writers/json.rs`, `writers/html.rs` | JSON array, or Netscape HTML grouped by category or folder |
| `ui.rs` | ANSI colour on a terminal only |

## 4. Categorisation

Model: **BAAI/bge-small-en-v1.5** (English BERT, 33M parameters, 384-dim, 133 MB). Used zero-shot as nearest-category retrieval; nothing is trained.

1. **Rules first.** `rules::by_domain` matches the host (minus `www.`, subdomains included) against 103 single-purpose hosts. A hit is final. Multi-topic hosts (GitHub, YouTube) are deliberately absent.
2. **Category vectors.** Once per run, each category is embedded as `"{name}: {description}"` and, separately, as `"{name}: {item}"` for each comma-separated item of its description (about 240 short texts in total).
3. **Bookmark text.** `"{title} | {host} {path words} | {last folder}"`, digit-only path segments dropped, prefixed with bge's query instruction, truncated to 64 tokens.
4. **Embed.** Batches of 64 through Candle BERT on CPU; CLS token, L2-normalised.
5. **Score and pick.** Category score = mean of (cosine to the whole description, best cosine to any of its items), in `embed::scores`. Argmax, or `Uncategorized` if top < `MIN_SCORE` or top − runner-up < `MIN_MARGIN`.

Model cache: `~/Library/Caches/katalog` (macOS) or `$XDG_CACHE_HOME/katalog` (Linux); `KATALOG_MODEL_DIR` overrides for offline installs. 10k bookmarks categorise in 39.5 s end to end (budget 90 s).

## 5. Accuracy

Two eval sets, same TSV format (`url, title, folder, expected`; `expected` = up to three acceptable labels joined by `|`). Lenient = prediction is any acceptable label; strict = the first.

| Set | Rows | Use | Lenient / strict |
|---|---|---|---|
| `tests/fixtures/eval/general-dev.tsv` (public) | 132 | Tune here | 78.8% / 72.0% |
| `tests/fixtures/eval/general-test.tsv` (public) | 132 | Held out; check once per change | 72.0% / 67.4% |
| `.bookmarks/labeled.tsv` (private, untracked) | 217 | G-3 gate (≥ 75%), regression only | 78.3% / 63.1% |

Method, history, rejected options and remaining errors: `docs/research/categorisation-eval.md`.

## 6. Data, privacy and security

- Bookmarks never leave the machine; the only outbound request is the HTTPS-only model download from huggingface.co. Exception, opt-in only: `--fetch` requests the head of each rule-less page (`categorize/fetch.rs`, ADR-13): query string removed, private hosts refused.
- Inputs are read once and never modified. `places.sqlite` is copied to a temp dir first. Safari's plist needs Full Disk Access; without it katalog fails with a hint.
- Output goes to a temp file next to the target, then is renamed into place. No overwrite without `--force`; refuses when the output is an input.
- Model files: pinned revision; size + SHA-256 checked on every load. A mismatch triggers one re-download; a second failure stops the run.
- `.bookmarks/` holds the owner's real bookmarks and private labels: gitignored, never pushed, eval run locally only (ADR-12).
- Releases: build-provenance attestations, `.sha256` per tarball (verified by `install.sh`), `cargo-deny` in CI. macOS binaries unsigned (ADR-8).

## 7. Build, test and release

| Workflow | Trigger | Does |
|---|---|---|
| `ci.yml` test | push, PR, Mondays 06:00 UTC | `fmt --check`, `clippy -D warnings`, `cargo test` on ubuntu-24.04 + macos-15 |
| `ci.yml` deny | same | `cargo-deny`: advisories, licences, sources |
| `ci.yml` musl | same | release build for `x86_64-unknown-linux-musl` |
| `release.yml` | `v*` tag or manual | 4 targets, static-link check, `.tar.gz` + `.sha256`, tag = `Cargo.toml` version, provenance attestation, GitHub Release |

Tests that need the model or private data are `#[ignore]`d and run locally: `cargo test --release --test eval -- --ignored --nocapture`.

## 8. Key decisions

Full records in TRD §11.

| ADR | Decision | Trade-off |
|---|---|---|
| ADR-1 | Embedded `bge-small-en-v1.5` via Candle, with abstain | 133 MB first-run download; English-centric; fixed taxonomy |
| ADR-2 | Read every native store + HTML | Bundled SQLite; Safari needs Full Disk Access |
| ADR-3 | GitHub Releases + `install.sh` | No package-manager updates in v1 |
| ADR-4 | Write only Katalog JSON + Netscape HTML | Manual import |
| ADR-5 | Content sniffing | — |
| ADR-6 | Regex tokenizer for Netscape HTML | Assumes double-quoted attributes |
| ADR-7 | Any bad input fails the run | Never drops bookmarks silently |
| ADR-8 | Unsigned macOS binaries | Gatekeeper warning |
| ADR-9 | Owner cuts the release tag | — |
| ADR-10 | Repo visibility decided at release | — |
| ADR-11 | Abstain thresholds are constants, no flag | Tuning needs a rebuild |
| ADR-12 | Frozen taxonomy; private, local-only eval | No CI accuracy gate |

# PRD: Katalog v1

Version: 0.2   Status: In review   Owner: Abrar   Last updated: 2026-12-06
Depends on: docs/research/browser-formats.md 0.2
Changelog: 0.1 first draft · 0.2 council review: FR-12 replaced by abstain rule, FR-15 keywords, data-loss list, G-2/G-3 measurable on frozen sets

> Phase 0 (pre-launch-icp-research) **skipped**: open-source personal tool; the user is the customer. Recorded per orchestrator rules.

## 1. Problem
People who use several browsers (or switched browsers over the years) have bookmarks scattered across Chrome, Firefox, Safari and others, full of duplicates and with no consistent structure. Merging them by hand is slow; browser imports just pile everything into an "Imported" folder (or the menu).

## 2. Goals and non-goals
- G-1 One command merges bookmarks from any mix of supported browsers into one file. Metric: 6 input formats (FR-1).
- G-2 Duplicates removed without false merges. Metric: on the frozen dedupe fixture (`tests/fixtures/dedupe.html`, written before implementation) all 12 duplicate groups collapse and all 8 near-miss pairs stay separate.
- G-3 Bookmarks sorted into sensible categories offline. Metric: on the frozen eval set (217 of the owner's real Firefox + Safari bookmarks, labelled by the plan owner, `.bookmarks/labeled.tsv`, untracked; ambiguous rows list up to 3 acceptable labels), rules+model **lenient** top-1 accuracy (prediction in the acceptable set) ≥ 75%, reported next to **strict** accuracy (first label only) and the rules-only baseline.
- G-4 Output imports cleanly into Chrome, Firefox and Safari (manual check per release, all three).

Non-goals (v1):
- Writing native browser profile files (risk of corrupting a live profile; HTML import covers every browser).
- Sync, a daemon, a GUI or a TUI.
- Dead-link checking, page fetching, favicons.
- User-defined category lists (fixed taxonomy in v1).
- Auto-discovery of browser profiles (paths documented in `--help` and README).
- Windows builds.

Known, documented data loss (README "What is not kept"): separators, `<DD>` descriptions, favicons, `LAST_MODIFIED`, Safari Reading List preview text, empty folders, all but the first folder of a merged duplicate, Firefox `POST_DATA` keywords. Chrome and Safari ignore `TAGS` on import; Firefox HTML export omits mobile bookmarks.

## 3. Users
Primary: a developer or power user on macOS or Linux, comfortable with a terminal, with bookmarks in 2+ browsers. Disqualified: users needing a GUI or Windows.

## 4. Jobs and user stories
J-1 When I consolidate browsers, I want all bookmarks in one clean file, so I can import it once and stop worrying about the others.
- US-1.1 As a user, I pass several bookmark files (any supported browser) and get one output file.
- US-1.2 As a user, I choose JSON or browser-importable HTML output.
- US-1.3 As a user, I get each URL only once, even if it differs by tracking parameters, `www.`, trailing slash or http/https.
- US-1.4 As a user, I get bookmarks grouped into categories, or keep my merged original folders.
- US-1.5 As a user without internet (after first run) or who doesn't want a model download, I can still categorise with built-in rules.

## 5. Functional requirements
| ID | Requirement | Story | Priority | Acceptance criteria |
|----|-------------|-------|----------|---------------------|
| FR-1 | Read Netscape HTML, Chromium JSON, Firefox JSON backup, Firefox `.jsonlz4`, Firefox `places.sqlite`, Safari `Bookmarks.plist` (binary + XML) | US-1.1 | Must | Given each frozen fixture, when read, then URLs, titles, folder paths, dates, tags and keywords (where the format has them) match the expected list |
| FR-2 | Detect input format from content, not extension; Safari ZIP export and Chromium `EncryptedBookmarks2` get a specific hint | US-1.1 | Must | Fixture renamed to `.txt` parses; unknown content → error naming the file |
| FR-3 | Accept 1..N inputs; any unreadable input fails the whole run with the file named | US-1.1 | Must | One valid + one corrupt file → exit 1, message names the corrupt file, no output written |
| FR-4 | Write Katalog JSON or Netscape HTML; format from `--format`, else `-o` extension, else JSON | US-1.2 | Must | HTML output re-read by Katalog yields the same bookmarks; JSON matches TRD §3 |
| FR-5 | Output to file (`-o`) or stdout; refuse to overwrite without `--force`; refuse output path equal to an input | US-1.2 | Must | Tests for each refusal |
| FR-6 | Deduplicate by normalised URL (TRD §5.1); merge titles, tags, dates, sources, keyword | US-1.3 | Must | G-2 |
| FR-7 | Skip non-portable URLs (scheme list in TRD §5.1) and count them; keep `javascript:` bookmarklets and count them | US-1.3 | Must | Summary reports both counts |
| FR-8 | `--group category` (default): output folders are categories | US-1.4 | Must | Every bookmark has exactly one category; unknown → `Uncategorized` |
| FR-9 | `--group folder`: keep merged original folder tree, input order, root names canonicalised (Toolbar, Menu, Other, Mobile, Reading List) | US-1.4 | Must | Same bookmarks from Chrome JSON and Chrome HTML fixtures give identical folder paths |
| FR-10 | Domain rules categorise known sites without the model | US-1.5 | Must | `--no-model` run categorises the rules cases correctly, no network |
| FR-11 | Embedding-model categorisation for bookmarks rules don't cover; model downloaded once, size- and SHA-256-verified, cached | US-1.4 | Must | G-3; tampered cached file is rejected and re-downloaded |
| FR-12 | Model abstains (`Uncategorized`) when best score < `MIN_SCORE` or best − second < `MIN_MARGIN`; both constants calibrated on the eval set | US-1.4 | Should | Eval reports accuracy incl. the `Uncategorized` rows |
| FR-13 | Short summary on stderr (files, read, duplicates merged, skipped, bookmarklets, written, categories/folders) | — | Should | Shown on TTY; plain when piped or `NO_COLOR` set; none with `-q` |
| FR-14 | `KATALOG_MODEL_DIR` points at pre-downloaded model files (air-gapped use) | US-1.5 | Should | With env set and no network, categorisation works |
| FR-15 | Keep keyword shortcuts (`SHORTCUTURL`, Firefox keywords) and write them as `SHORTCUTURL` | US-1.3 | Should | Firefox fixture keyword survives HTML round trip |

## 6. Non-functional requirements
| ID | Category | Requirement | Verified by |
|----|----------|-------------|-------------|
| NFR-SEC-1 | Security | No user data leaves the machine. Only network call: model download from a pinned Hugging Face revision, HTTPS only, size + SHA-256 checked | Code review, tamper test |
| NFR-SEC-2 | Security | Inputs untrusted: no panics on malformed input; input ≤ 256 MB (read-limited, not just stat), decompressed ≤ 256 MB, nesting depth ≤ 64; `places.sqlite` opened defensively | One malformed-input test per reader |
| NFR-SEC-3 | Security | `cargo deny` (advisories + licences) on push and weekly; Dependabot; actions pinned by SHA; least-privilege workflow permissions | ci.yml, release.yml, dependabot.yml |
| NFR-DATA-1 | Data safety | Never modifies inputs; never opens a live `places.sqlite`; never overwrites output without `--force`; never leaves a half-written output | Tests for FR-5, IP-06 review |
| NFR-PRIV-1 | Privacy | No telemetry, no analytics, no logs written to disk | Code review |
| NFR-UX-1 | UX | clig.dev conventions: data on stdout, messages on stderr, exit 0/1/2, `--help` with examples, `NO_COLOR` honoured | Design brief checklist |
| NFR-PERF-1 | Performance | Parse + dedupe 10k bookmarks < 1 s; categorise 10k with the model < 90 s on a 2020+ laptop CPU (release build) | Timed runs in IP-11c, recorded in status.md |
| NFR-PORT-1 | Portability | Static binaries for x86_64/aarch64 Linux (musl) and x86_64/aarch64 macOS 12+ | Release dry run |

n/a (no server, no accounts, no GUI): WAF/edge, account deletion/export, UI-states audit, app launch performance, availability/DDoS, spend caps.

## 7. Release scope
- v0.1.0: all Must and Should FRs.
- Later: user-defined taxonomy, profile auto-discovery, multilingual model, Homebrew tap, signed/notarised macOS binaries, Windows.

## 8. Dependencies, risks, open questions
- R-1 Model accuracy on short titles may miss G-3 → domain rules, folder-name signal, abstain rule. If missed, the implementer stops and reports; labels and taxonomy are not edited to pass.
- R-2 musl builds of C deps (`rusqlite` bundled SQLite, `aws-lc-sys` via ureq/rustls) → musl CI job from IP-10 on.
- R-3 Safari needs Full Disk Access → documented, clear error.
- R-4 Chromium is moving to `EncryptedBookmarks2`; plain `Bookmarks` may disappear → HTML export fallback hint.
- ASSUMPTION: a fixed ~20-category taxonomy is acceptable for v1.

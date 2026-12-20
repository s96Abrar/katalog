# katalog

Merge bookmark exports from any mix of browsers into one file, de-duplicated and sorted into categories. Offline after a one-time model download.

```
katalog ▸ read 4812 bookmarks from 3 files
        ▸ merged 1203 duplicates, skipped 12 non-portable, kept 3 bookmarklets
        ▸ wrote 3597 bookmarks in 18 categories → merged.html
```

## Install

macOS (Apple Silicon or Intel) or Linux (x86_64 or aarch64, static musl builds). Download the tarball for your target from [GitHub Releases](https://github.com/s96Abrar/katalog/releases/latest):

| Target | Asset |
|--------|-------|
| `aarch64-apple-darwin` | `katalog-aarch64-apple-darwin.tar.gz` |
| `x86_64-apple-darwin` | `katalog-x86_64-apple-darwin.tar.gz` |
| `x86_64-unknown-linux-musl` | `katalog-x86_64-unknown-linux-musl.tar.gz` |
| `aarch64-unknown-linux-musl` | `katalog-aarch64-unknown-linux-musl.tar.gz` |

```sh
T=aarch64-apple-darwin   # pick your target from the table
curl -fsSLO https://github.com/s96Abrar/katalog/releases/latest/download/katalog-$T.tar.gz
curl -fsSLO https://github.com/s96Abrar/katalog/releases/latest/download/katalog-$T.tar.gz.sha256
shasum -a 256 -c katalog-$T.tar.gz.sha256   # Linux: sha256sum -c
tar xzf katalog-$T.tar.gz
install -m 755 katalog ~/.local/bin/katalog
```

Or in one line:

```sh
curl -fsSL https://raw.githubusercontent.com/s96Abrar/katalog/main/install.sh | sh
```

On macOS, a file downloaded by a browser is quarantined. If Gatekeeper blocks `katalog`, run `xattr -d com.apple.quarantine katalog`.

Windows is not supported.

## Usage

```sh
# One file in, one HTML file out, grouped by category
katalog Bookmarks.html firefox.html -o merged.html

# Keep your original folder tree instead of categories
katalog -g folder chrome/Bookmarks safari.html -o merged.html

# JSON to stdout, rules only (no model download)
katalog --no-model export.html > katalog.json
```

Options: `-o FILE` (default stdout), `-f json|html` (default: from the `-o` extension, else JSON), `-g category|folder` (default `category`), `--no-model`, `--fetch` (read page info, see Privacy), `--proxy URL` (route `--fetch` through a proxy), `--rules FILE` (your own URL categories, see below), `--force` (overwrite `-o`), `-q` (no summary). Run `katalog --help` for the full list and default file paths.

Output goes to stdout or `-o`; the summary and any errors go to stderr, so `katalog a.html > out.json` gives clean JSON. Output files are created with mode `0600` (readable only by you), because bookmarks are private. An existing `-o` file is never overwritten without `--force`, and an output path that is also an input is refused.

## Supported inputs

Katalog detects the format from the file content, not the extension.

| Source | Where to find it | Notes |
|--------|------------------|-------|
| Netscape HTML | Browser export ("Export bookmarks") | Chrome, Edge, Brave, Firefox, Safari |
| Chromium `Bookmarks` JSON | Chrome `~/Library/Application Support/Google/Chrome/Default/Bookmarks` (macOS) or `~/.config/google-chrome/Default/Bookmarks` (Linux); Edge and Brave use their own profile folders | Chromium `AccountBookmarks` (signed-in, non-syncing) has the same format and can be passed too |
| Firefox `places.sqlite` | `~/Library/Application Support/Firefox/Profiles/<profile>/places.sqlite` (macOS) or `~/.mozilla/firefox/<profile>/places.sqlite` (Linux) | Katalog reads a copy, so Firefox can stay open |
| Firefox JSON backup | `bookmarkbackups/*.jsonlz4` in the profile folder, or a `.json` backup | |
| Safari `Bookmarks.plist` | `~/Library/Safari/Bookmarks.plist` | Needs Full Disk Access (below) |

Safari 18.2+ "Export Browsing Data" writes a ZIP. Unzip it and pass `Bookmarks.html`.

Chromium `EncryptedBookmarks2` cannot be read. Export HTML from the browser instead.

Safari Full Disk Access: System Settings → Privacy & Security → Full Disk Access, then enable your terminal app. Alternatively, export bookmarks to HTML from Safari.

## Categories

Every bookmark gets exactly one category, or `Uncategorized`:

Development · AI & Machine Learning · DevOps & Cloud · Security · Design · Crypto & Trading · Finance · Shopping · Food & Cooking · Movies & TV · Music · Gaming · News · Social · Learning · Reference · Utilities · Careers · Travel · Sports · Health & Lifestyle

Well-known single-purpose sites are matched by domain rules. The rest go to the embedding model, which abstains to `Uncategorized` when unsure. Multi-topic hosts such as github.com are decided from the title.

## Custom URL rules

`--rules FILE` gives URLs their own category, checked before the built-in rules and the model. Each rule can list its own subcategories; the model then picks one per bookmark from those names and descriptions. The file is JSON:

```json
[
  {
    "category": "GitHub",
    "match": ["github.com"],
    "subcategories": {
      "Skills": "agent skills, Claude Code skills, Claude plugins, MCP servers, prompts",
      "Utilities": "command line tools, system utilities, file converters, scripts",
      "Security": "penetration testing, vulnerability scanners, malware analysis, encryption"
    }
  },
  { "category": "GitLab", "match": ["gitlab.com"] },
  { "category": "HF Datasets", "match": ["huggingface.co/datasets"] }
]
```

- `match`: a host, or a host plus a path prefix. A host also matches its subdomains (`github.com` matches `gist.github.com`, but not `owner.github.io`). `www.` is ignored, and so are case and a trailing `/`. `huggingface.co/datasets` matches `/datasets/x` but not `/datasetsx`.
- The first matching rule wins. Each category name may appear in only one rule.
- `subcategories`: a name and a comma-separated description, like the built-in categories. Write the kinds of repos you keep; the description decides the match. Omit `subcategories` to keep the category flat. With `--no-model`, rule categories are always flat.
- HTML output nests them, e.g. `GitHub/Skills/…`. JSON output adds a `"subcategory"` field.
- `--fetch` works for rule bookmarks too. A repo's page description is usually its one-line summary.


Katalog uses `BAAI/bge-small-en-v1.5` (MIT licence), pinned to a revision and verified by size and SHA-256. The first run downloads about **133 MB** from Hugging Face. It is cached at:

- macOS: `~/Library/Caches/katalog/`
- Linux: `$XDG_CACHE_HOME/katalog/` or `~/.cache/katalog/`

Options:
- `--no-model`: domain rules only. No download, no network.
- `--fetch`: better accuracy for bookmarks the domain rules miss. Katalog reads the start of each page, up to `</head>` and at most 64 KB, and adds its meta description to the model input. On the public held-out set this raises accuracy from 72.0% to 75.0% lenient and from 67.4% to 71.2% strict. It is off by default and makes network requests (see Privacy). The first run takes longer (up to 16 pages at a time, 5 s timeout each; about 14 s per 125 pages). Results are cached, so later runs skip pages already seen.
- `KATALOG_MODEL_DIR=/path`: read `config.json`, `tokenizer.json` and `model.safetensors` from that directory and never download. Use this for air-gapped machines.

Accuracy (lenient top-1 = any acceptable label; strict = first label only): 72.0% lenient / 67.4% strict on a public held-out set (`tests/fixtures/eval/general-test.tsv`, 132 rows), and 78.3% / 63.1% on the author's own 217 labelled bookmarks (not published). Rules alone reach 8–21%. A 10,000-bookmark run takes about 35 s on an Apple Silicon laptop, including model load. Your numbers will vary; details in `docs/research/categorisation-eval.md`.

## Privacy

Katalog has no telemetry and no accounts. Your bookmarks never leave your machine. The only network call is the one-time, hash-verified model download, and it is skipped with `--no-model` or `KATALOG_MODEL_DIR`.

`--fetch` is the exception, and only when you pass it. Each site the rules miss then sees one request from your IP address for that page. Katalog limits what is sent and read:
- HTTPS only; `http://` links are upgraded, other schemes are skipped.
- The query string, fragment and any `user:password@` are removed before the request.
- No cookies, no Referer, and a generic User-Agent.
- Hosts that are or resolve to private, loopback, link-local or CGNAT addresses (`localhost`, `*.local`, `192.168.*`, `10.*`, `169.254.*`, `fd00::/8` and similar) are never contacted. The check runs on the exact addresses used to connect, so DNS rebinding cannot slip one in. Redirects are checked the same way at each hop, up to 3.
- Only the page head is read and only the description is kept. The output does not include it.
- Descriptions are cached in `page-info.json` in the model cache directory, mode `0600`. Keys are SHA-256 hashes of the stripped URL, not the URL itself. Entries never expire; delete the file to refetch.
- To hide your IP address from sites, use `--proxy URL`. It applies only to `--fetch`; the model download never uses it. Supported schemes: `http://`, `https://`, `socks4://`, `socks4a://`, `socks5://` and `socks5h://`. With `socks5h://` or an HTTP proxy, the proxy also does the DNS lookups. The proxy address itself is exempt from the private-address check. Ways to get a proxy:
  - **SSH tunnel** to any server you can log in to: `ssh -N -D 1080 user@server`, then `katalog --fetch --proxy socks5h://127.0.0.1:1080 …`. Sites see the server's IP.
  - **VPN provider SOCKS5 proxy**: some providers offer one inside the tunnel, e.g. Mullvad's `socks5h://10.64.0.1:1080`. A system-wide VPN needs no `--proxy` at all.
  - **Tor**: `--proxy socks5h://127.0.0.1:9050`. Expect slower runs and more blocked pages.
- Without `--proxy`, `--fetch` follows the standard `ALL_PROXY`/`HTTPS_PROXY`/`HTTP_PROXY` and `NO_PROXY` variables, as the model download does.

## Importing the output

Output is Netscape bookmark HTML, which every browser imports.

- **Chrome**: Bookmark Manager → ⋮ → Import bookmarks → choose `merged.html`. Items land in an "Imported" folder. Chrome ignores tags.
- **Safari**: File → Import From → Bookmarks HTML File → choose `merged.html`. Items land in an "Imported" folder. Safari ignores tags.
- **Firefox**: Bookmarks → Manage Bookmarks → Import and Backup → Import Bookmarks from HTML. Items land in the Bookmarks Menu. Tags and keywords are kept.

Imports never overwrite existing bookmarks.

## What is not kept

Katalog keeps URLs, titles, folders, add dates, tags and keyword shortcuts. Dropped on purpose:

- Separators, `<DD>` descriptions, favicons and `LAST_MODIFIED` dates.
- Safari Reading List preview text.
- Empty folders.
- All but the first folder of a merged duplicate.
- Firefox `POST_DATA` keywords.
- Non-portable URLs: browser-internal pages (`chrome://`, `edge://`, `about:` and similar), extension pages, `view-source:` and `place:` smart queries. These are counted in the summary as "skipped". `javascript:` bookmarklets are kept and counted as "kept"; `data:`, `file:`, `mailto:` and `tel:` links are kept as-is.
- Firefox HTML export omits mobile bookmarks, so they cannot be imported from that export.
- Chrome and Safari ignore tags on import.

## Development

```sh
cargo test                                  # no model needed
cargo test -- --ignored                     # needs the model or private eval data
cargo clippy --all-targets -- -D warnings
```

Licence: MIT.

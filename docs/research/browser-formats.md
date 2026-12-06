# Browser bookmark formats: research notes

Version: 0.2   Status: In review   Last updated: 2026-12-06
Changelog: 0.2 council review: import behaviour, root markers, AccountBookmarks/EncryptedBookmarks2, Safari ZIP export, Chrome line-based importer

What Katalog has to read and write. Byte-level facts are what the parsers rely on; each one has a fixture test (see implementation plan).

## 1. Summary

| Browser | Native store (read) | Manual export | Imports |
|---------|--------------------|---------------|---------|
| Chrome, Edge, Brave, Vivaldi, Opera, Arc (Chromium family) | `Bookmarks` JSON file in profile dir | Netscape HTML | Netscape HTML |
| Firefox (and forks: LibreWolf, Zen, Waterfox) | `places.sqlite` (SQLite), auto backups `bookmarkbackups/*.jsonlz4` | Netscape HTML, JSON backup | Netscape HTML, JSON backup (restore *replaces* all bookmarks) |
| Safari | `~/Library/Safari/Bookmarks.plist` (binary plist) | Netscape HTML | Netscape HTML |

**Conclusion:** Netscape HTML is the only format every browser both exports and imports. Katalog writes **Netscape HTML** (for browsers) and **Katalog JSON** (for tools). It does not write native profile files (see TRD ADR-4).

## 2. Netscape bookmark HTML (`NETSCAPE-Bookmark-file-1`)

Not valid HTML: `<DT>` and `<p>` are never closed. Machine-generated, attributes always double-quoted, tag names usually upper case (treat case-insensitively).

```html
<!DOCTYPE NETSCAPE-Bookmark-file-1>
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
    <DT><H3 ADD_DATE="1700000000" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>
    <DL><p>
        <DT><A HREF="https://example.com/" ADD_DATE="1700000000" TAGS="a,b">Example</A>
        <DD>Optional description
    </DL><p>
</DL><p>
```

- Structure: `<H3>` names the folder; the **next** `<DL>` holds its children; `</DL>` closes it.
- Attributes seen: `HREF`, `ADD_DATE`, `LAST_MODIFIED` (unix seconds), `ICON` (data URI, can be large), `TAGS` (Firefox, comma-separated), `PERSONAL_TOOLBAR_FOLDER` (toolbar folder marker), `SHORTCUTURL`.
- Root markers: Chrome marks the bar with `PERSONAL_TOOLBAR_FOLDER="true"` and writes "Other" and "Mobile" bookmarks **loose at top level**. Firefox writes Menu items **loose at top level**, toolbar with `PERSONAL_TOOLBAR_FOLDER="true"`, unfiled with `UNFILED_BOOKMARKS_FOLDER="true"`, and **omits mobile bookmarks**. Safari marks the Reading List `<H3 id="com.apple.ReadingList">`.
- Entities: `&amp; &lt; &gt; &quot; &#39;` appear in titles and attributes. Chrome escapes only `"` in `HREF`, so `>` can appear inside an attribute (e.g. `javascript:(()=>{…})()` bookmarklets): the tag regex must be quote-aware.
- Chrome's importer is **line-based**: `<DT><H3 …>…</H3>` and `<DT><A …>…</A>` must each be on one line.
- Import behaviour: Chrome and Safari put imported items under an "Imported" folder. Firefox puts them under Bookmarks Menu and ignores `PERSONAL_TOOLBAR_FOLDER` on a normal import. Firefox honours `TAGS` and `SHORTCUTURL`; Chrome honours `SHORTCUTURL` (as search keyword); Chrome and Safari ignore `TAGS`. Nothing is overwritten.

## 3. Chromium `Bookmarks` JSON

Paths:
- macOS: `~/Library/Application Support/Google/Chrome/Default/Bookmarks` (Edge: `Microsoft Edge`, Brave: `BraveSoftware/Brave-Browser`)
- Linux: `~/.config/google-chrome/Default/Bookmarks` (`chromium`, `microsoft-edge`, `BraveSoftware/Brave-Browser`)

```json
{ "checksum": "…", "version": 1,
  "roots": {
    "bookmark_bar": { "type": "folder", "name": "Bookmarks bar", "children": [
      { "type": "url", "name": "Example", "url": "https://example.com/", "date_added": "13345678901234567" } ] },
    "other":  { "type": "folder", "name": "Other bookmarks", "children": [] },
    "synced": { "type": "folder", "name": "Mobile bookmarks", "children": [] } } }
```

- `date_added` is a **string** of microseconds since 1601-01-01 UTC. Unix seconds = `µs / 1_000_000 - 11_644_473_600`. `"0"` or missing means unknown.
- Root keys map to canonical folders: `bookmark_bar` → `Toolbar`, `other` → `Other`, `synced` → `Mobile`.
- Other root keys (e.g. `sync_transaction_version` in old files) are not folders: read only the three named roots.
- File is plain JSON, readable while the browser runs.
- Signed-in, non-syncing accounts keep a second file `AccountBookmarks` (same format) next to `Bookmarks`.
- Chromium's `kEncryptBookmarks` feature writes `EncryptedBookmarks2` (encrypted) alongside `Bookmarks`; a later stage removes the plain file. Katalog cannot read the encrypted file → hint: export HTML from the browser.

## 4. Firefox

### 4a. `places.sqlite`
Path: `~/Library/Application Support/Firefox/Profiles/<profile>/places.sqlite` (macOS), `~/.mozilla/firefox/<profile>/places.sqlite` (Linux; Snap: `~/snap/firefox/common/.mozilla/firefox/`).

- `moz_bookmarks(id, type, fk, parent, position, title, dateAdded, guid)`: `type` 1 = bookmark, 2 = folder, 3 = separator. `dateAdded` = **microseconds since Unix epoch**.
- `moz_places(id, url, title)`: `moz_bookmarks.fk` → `moz_places.id`.
- Root GUIDs: `root________`, `menu________` → `Menu`, `toolbar_____` → `Toolbar`, `unfiled_____` → `Other`, `mobile______` → `Mobile`, `tags________` (tags tree, not real folders).
- Tags: bookmark rows whose parent is a child folder of `tags________`; the parent folder's title is the tag; `fk` points to the tagged place.
- Firefox holds the DB open in WAL mode. **Copy `places.sqlite` and `places.sqlite-wal` (if present) to a temp dir and open the copy read-only.** Never open the live file.

### 4b. JSON backup (`.json`) and `bookmarkbackups/*.jsonlz4`
- Node: `{"type": "text/x-moz-place-container" | "text/x-moz-place" | "text/x-moz-place-separator", "title", "uri", "dateAdded" (µs since Unix epoch), "guid", "root", "tags": "a,b", "children": [...]}`.
- `root` values on top-level containers: `bookmarksMenuFolder`, `toolbarFolder`, `unfiledBookmarksFolder`, `mobileFolder` (map as in 4a).
- `.jsonlz4`: 8-byte magic `mozLz40\0`, 4-byte little-endian decompressed size, then one raw LZ4 **block** (not frame). Decompress with `lz4_flex::block::decompress(&buf[12..], size)`.
- `place:` URIs are smart queries (e.g. "Recently Bookmarked"); not portable, skip them.

## 5. Safari `Bookmarks.plist`

Path: `~/Library/Safari/Bookmarks.plist`. Binary plist (`bplist00` magic); XML plist also possible (`<?xml`, `<plist`). The `plist` crate reads both.

- **macOS privacy (TCC):** reading this file needs Full Disk Access for the terminal app. Without it, `open` fails with "Operation not permitted". Error message must say so.
- Node keys: `WebBookmarkType` = `WebBookmarkTypeList` (folder: `Title`, `Children`), `WebBookmarkTypeLeaf` (bookmark: `URLString`, `URIDictionary.title`), `WebBookmarkTypeProxy` (History; skip).
- Root children: `History` proxy, `BookmarksBar` (Favorites) → `Toolbar`, `BookmarksMenu` → `Menu`, `com.apple.ReadingList` → `Reading List`.
- Leaf dates: usually absent. Reading List items may carry `ReadingList.DateAdded` (plist date).
- Safari 18.2+ "Export Browsing Data" writes a **ZIP** (contains `Bookmarks.html`). Katalog detects `PK\x03\x04` and tells the user to unzip and pass `Bookmarks.html`.

## 6. Format detection (content sniffing, not extension)

| First bytes / content | Format |
|-----------------------|--------|
| `bplist00`, or `<?xml` + `<plist` | Safari plist |
| `SQLite format 3\0` | Firefox `places.sqlite` |
| `mozLz40\0` | Firefox `.jsonlz4` |
| JSON object with `roots` | Chromium |
| JSON object with `type` = `text/x-moz-place-container` | Firefox JSON backup |
| Contains `NETSCAPE-Bookmark-file-1` or `<DL` (case-insensitive) | Netscape HTML |
| `PK\x03\x04` | ZIP → error with hint: unzip, pass `Bookmarks.html` |
| anything else | error; if file name contains `EncryptedBookmarks` → hint: export HTML |

## 7. Embedding model (for categorisation)

`BAAI/bge-small-en-v1.5`: MIT licence, 33.4M params, 384 dims, 512-token max, BERT architecture (supported by `candle-transformers::models::bert`). Clearly better than `all-MiniLM-L6-v2` on MTEB at similar size. English-centric: non-English titles fall back to domain rules more often (known limit).

Pinned revision `5c38ec7c405ec4b44b94cc5a9bb96e735b38267a`:

| File | Size | SHA-256 |
|------|------|---------|
| `config.json` | 743 B | `094f8e891b932f2000c92cfc663bac4c62069f5d8af5b5278c4306aef3084750` |
| `tokenizer.json` | 711 KB | `d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66` |
| `model.safetensors` | 133 MB | `3c9f31665447c8911517620762200d2245a2518d6e7208acc78cd9db317e21ad` |

URL pattern: `https://huggingface.co/BAAI/bge-small-en-v1.5/resolve/<revision>/<file>`. Pooling for bge: **CLS token** (index 0 of last hidden state), then L2-normalise.

## Sources
- [deanishe/go-safari](https://github.com/deanishe/go-safari/blob/master/safari.go), [linkchecker Safari fixture](https://github.com/wummel/linkchecker/blob/master/tests/checker/data/plist_xml/Bookmarks.plist)
- [Best open-source embedding models 2026](https://supermemory.ai/blog/best-open-source-embedding-models-benchmarked-and-ranked/), [Best embedding models 2026 (maximem)](https://www.maximem.ai/blog/best-embedding-models-2026)
- [candle BERT example](https://github.com/huggingface/candle/blob/main/candle-examples/examples/bert/main.rs)
- Hugging Face API for `BAAI/bge-small-en-v1.5` (revision and LFS SHA-256), crates.io API for crate versions (checked 2026-12-06)
- Chromium source: `chrome/browser/bookmarks/bookmark_html_writer.cc`, `chrome/utility/importer/bookmark_html_reader.cc`, `components/bookmarks/browser/bookmark_codec.cc`, `components/bookmarks/common/bookmark_features.cc`
- Firefox source: `toolkit/components/places/BookmarkHTMLUtils.sys.mjs`, `nsPlacesTables.h`
- Apple: "Importing data exported from Safari" (Safari 18.2+ ZIP export)
- Model hashes re-verified by downloading the pinned files (council review, 2026-12-06).

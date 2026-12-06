# App Flow: Katalog v1 (CLI)

Version: 0.2   Status: In review   Owner: Abrar   Last updated: 2026-12-06
Depends on: PRD 0.2, TRD 0.2   Changelog: 0.1 first draft · 0.2 council review: ZIP/encrypted hints, atomic no-clobber write, input order

## 1. Entry points
Single command `katalog <INPUT>... [OPTIONS]`. No sessions, no auth. `katalog --help`, `katalog --version`.

## 2. "Screen" inventory (CLI outputs)
| ID | Output | FRs | Applicable states |
|----|--------|-----|-------------------|
| S-01 | `--help` text with examples and browser file paths | NFR-UX-1 | — |
| S-02 | Data output (stdout or `-o` file) | FR-4, FR-5 | success, empty (0 bookmarks → valid empty file) |
| S-03 | Summary on stderr | FR-13 | success, quiet, no-color |
| S-04 | Progress line (model download, categorising) | FR-11 | loading, slow network |
| S-05 | Error message on stderr | FR-2, FR-3, FR-5, FR-11 | validation, permission denied, offline, integrity failure |

## 3. Flows

### F-01 Merge and categorise (core job J-1)
```mermaid
flowchart TD
  A[katalog a b c -o out.html] --> B{args valid?}
  B -- no --> X2[clap usage error, exit 2]
  B -- yes --> C{output exists and no --force? or output == an input?}
  C -- yes --> X1[error: refuse to overwrite, exit 1]
  C -- no --> D[for each input: size check, read bytes]
  D -- io error / EPERM --> E1[error names file; Safari EPERM → hint Full Disk Access; exit 1]
  D --> F{sniff format}
  F -- unknown / ZIP / EncryptedBookmarks2 --> E2[error: unrecognised format: path + hint; exit 1]
  F --> G[parse]
  G -- malformed --> E3[error: path: parse detail; exit 1]
  G --> H[all inputs parsed → dedupe]
  H --> I{--group}
  I -- folder --> W[write]
  I -- category --> R[rules]
  R --> J{--no-model or all matched?}
  J -- yes --> W
  J -- no --> K{model files cached + hashes ok?}
  K -- yes --> M[embed + classify]
  K -- no, KATALOG_MODEL_DIR set --> E4[error: model files missing/bad in dir; exit 1]
  K -- no --> L[download pinned files, verify]
  L -- offline / HTTP error --> E5[error: download failed; suggest --no-model; exit 1]
  L -- hash mismatch --> E6[delete, retry once, then error; exit 1]
  L --> M
  M --> W[write: temp file in target dir, then persist_noclobber or persist with --force]
  W --> S[summary on stderr, exit 0]
```
Output is written to a temp file in the target directory and atomically persisted, so a failure never leaves a half-written output, and a concurrent file at the path is never clobbered without `--force`.

### F-02 Rules-only (offline)
`katalog a b --no-model -o out.json` → F-01 without K/L/M. Bookmarks not matched by rules → `Uncategorized`.

### F-03 Keep folders
`katalog a b --group folder -o out.html` → F-01 without categorisation; folder tree merged by canonical path.

## 4. Navigation map
n/a (single command).

## 5. Edge cases
- Zero bookmarks across inputs → valid empty output, summary says 0, exit 0.
- Same file passed twice → deduped normally (all duplicates).
- Firefox running → sqlite copy reads WAL; works.
- Huge `ICON` data URIs in HTML → ignored, not stored.
- Titles empty → output title = URL host.
- Non-UTF-8 HTML → lossy decode (`String::from_utf8_lossy`).
- Ctrl-C during download → temp file removed by `NamedTempFile` drop (or left as a random-named temp on hard kill; harmless).
- Bookmarklets (`javascript:`) kept and counted in the summary.

## 6. Analytics
None (NFR-PRIV-1).

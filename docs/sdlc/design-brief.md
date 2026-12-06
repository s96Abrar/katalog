# UI/UX Design Brief: Katalog v1 (CLI)

Version: 0.2   Status: In review   Owner: Abrar   Last updated: 2026-12-06
Depends on: PRD 0.2, App Flow 0.2   Changelog: 0.1 first draft · 0.2 council review: bookmarklet count, ZIP/encrypted hints

## 1. Objective and audience
Terminal users merging bookmarks once in a while. Success: one command, clear summary, file imports cleanly.

## 2. Guidelines
[clig.dev](https://clig.dev) conventions. No GUI, so ui-states-audit platform refs are n/a; the relevant states are covered in §6.

## 3. Principles
1. **Data on stdout, talk on stderr.** `katalog a.html > out.json` must produce clean JSON.
2. **Quiet by default, one summary at the end.** Not a log stream.
3. **Fail loudly, never lose data.** Name the file, say what to do.
4. **Slightly stylized, never noisy.** A small accent colour and a `▸` marker; plain text when piped.

## 4. Visual direction
- Accent: bold cyan for the `katalog` label, dim for secondary counts, red `error:` prefix, yellow `hint:` prefix.
- Colour only when stderr is a TTY and `NO_COLOR` is unset (`std::io::IsTerminal`). Raw ANSI codes; no colour crate.
- Numbers with thousands separators are **not** needed; plain integers.

## 5. Content and tone
Pattern: `error: <what happened>: <path>` then optional `hint: <what to do>`. Lowercase, no trailing period, no stack traces.

Examples:
```
error: unrecognised bookmark format: notes.txt
hint: supported: Netscape HTML, Chromium Bookmarks, Firefox places.sqlite / .json / .jsonlz4, Safari Bookmarks.plist
error: permission denied: /Users/me/Library/Safari/Bookmarks.plist
hint: grant Full Disk Access to your terminal (System Settings → Privacy & Security), or export bookmarks to HTML from Safari
error: output exists: merged.html
hint: pass --force to overwrite
error: unrecognised bookmark format: Safari Export.zip
hint: this is a Safari export archive; unzip it and pass Bookmarks.html
error: unrecognised bookmark format: EncryptedBookmarks2
hint: this browser encrypts its bookmark file; export bookmarks to HTML from the browser instead
error: model download failed: https://huggingface.co/…: connection refused
hint: run with --no-model to categorise by domain rules only
```

## 6. Screen specs
- **S-01 help**: clap-generated, plus `after_help` with 3 examples and a table of default bookmark file paths per browser/OS (research doc).
- **S-02 data**: per TRD §3/§5.5.
- **S-03 summary** (stderr, unless `-q`):
  ```
  katalog ▸ read 4812 bookmarks from 3 files
          ▸ merged 1203 duplicates, skipped 12 non-portable, kept 3 bookmarklets
          ▸ wrote 3597 bookmarks in 18 categories → merged.html
  ```
  In folder mode, the last line says `in N folders`. When writing to stdout: `→ stdout`.
- **S-04 progress**: only when stderr is a TTY: `downloading model 41/133 MB`, `categorising 640/3597`, overwritten with `\r`, cleared when done.
- **S-05 errors**: §5 pattern. Exit codes per TRD §4.

## 7. Accessibility
Never rely on colour alone (prefixes carry meaning). `NO_COLOR` honoured. No spinners/animations beyond the single progress line.

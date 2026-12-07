# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-07

### Added
- Read Netscape HTML exports from Chrome, Firefox and Safari.
- Read Chrome `Bookmarks` JSON, Firefox JSON backups, Firefox `jsonlz4` backups and Firefox `places.sqlite`, plus Safari `Bookmarks.plist`.
- Input format detected from file content, not file extension.
- Dedupe rules that merge bookmarks with the same URL and keep their sources.
- Category mode: built-in domain rules, plus a bge-small embedding model that abstains when unsure. The model is downloaded on first use, pinned and hash-verified.
- Folder mode that keeps the original folder structure.
- Category scoring also matches each comma item of a category's description, not only the whole description (held-out public eval: 63.6% → 72.7% lenient).
- Public categorisation eval set, `tests/fixtures/eval/general-{dev,test}.tsv`.
- JSON (`"katalog": 1`) and Netscape HTML output.
- Atomic output with no-clobber protection; `--force` overwrites.
- Release binaries for `x86_64` and `aarch64` on Linux (static musl) and macOS, with SHA-256 checksums, build provenance attestations and an `install.sh` script.

[Unreleased]: https://github.com/s96Abrar/katalog/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/s96Abrar/katalog/releases/tag/v0.1.0

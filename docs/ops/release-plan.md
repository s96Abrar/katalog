# Release plan: Katalog

Version: 0.2   Status: In review   Owner: Abrar   Last updated: 2026-12-06

## Versioning
SemVer. `0.x` while the JSON schema (`"katalog": 1`) and CLI flags may change. Bump the schema number on any breaking JSON change.

## Targets
| Target | Runner | Notes |
|--------|--------|-------|
| `x86_64-unknown-linux-musl` | `ubuntu-24.04` | static, `musl-tools`, `CC_x86_64_unknown_linux_musl=musl-gcc` |
| `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` | native ARM runner (public repos), `CC_aarch64_unknown_linux_musl=musl-gcc` |
| `aarch64-apple-darwin` | `macos-15` | `MACOSX_DEPLOYMENT_TARGET=12.0` |
| `x86_64-apple-darwin` | `macos-15` | cross-arch via Xcode SDK (verified by council probe) |

Asset name: `katalog-<target>.tar.gz` + `.sha256` (no version, so `releases/latest/download/…` works). Archive holds `katalog`, `README.md`, `LICENSE`. Full workflow spec: TRD §8.

**Repo visibility (ADR-10 / Q-1):** the repo is private today. ARM Linux hosted runners, artifact attestations and a public `install.sh` need it public. If it stays private: drop the `aarch64-unknown-linux-musl` leg or cross-build it, and users download with `gh release download -R s96Abrar/katalog -p 'katalog-<target>.tar.gz'`.

## Release checklist (each version)
1. All CI green on `main`, including `cargo deny`. No CI eval job (ADR-12): run the eval locally per `docs/research/categorisation-eval.md` §6; private lenient ≥ 75%.
2. Update `CHANGELOG.md` (move items from Unreleased), bump `version` in `Cargo.toml`, `cargo build` to refresh `Cargo.lock`, commit `chore: release vX.Y.Z`.
3. Run release workflow via **workflow_dispatch** (dry run: builds 4 targets, no release). All green.
4. Manual smoke test on macOS: download artifact, run `katalog --version`, merge two fixture files, import the HTML into Safari/Chrome/Firefox once.
5. `git tag -a vX.Y.Z -m vX.Y.Z && git push origin vX.Y.Z` → workflow verifies tag == Cargo version, builds, publishes GitHub Release with generated notes.
6. If public: verify provenance with `gh attestation verify katalog-<target>.tar.gz -R s96Abrar/katalog`, then verify `install.sh` against the new release on macOS and one Linux box/container: `curl -fsSL https://raw.githubusercontent.com/s96Abrar/katalog/main/install.sh | sh`.

## Rollback
Delete the GitHub Release and tag (`gh release delete vX.Y.Z --cleanup-tag`), fix, release `vX.Y.Z+1`. Never re-use a version number.

## Workflow C triggers (re-run on change)
| Event | Re-run |
|-------|--------|
| New input format | research doc, FR-1 row, reader fixture tests |
| Model or revision change | research §7 hashes, eval, ADR-1 |
| New dependency | `cargo audit`, licence check, TRD §2 |
| JSON schema change | schema version bump, CHANGELOG "Breaking" |

## Later
Homebrew tap, macOS signing + notarisation (needs Apple Developer ID), crates.io publish, Windows target.

# Lifecycle Status: Katalog 0.1.0 (local CLI, offline)
Updated: 2026-12-07   Environment tested: local macOS (Apple Silicon), release build   Edge: n/a (no server)

| Area | Skill / phase | Last run | Blockers | Should-fix | Open | Report |
|------|---------------|----------|----------|------------|------|--------|
| Positioning | pre-launch-icp-research | skipped | n/a | | | Personal OSS tool; user is the customer (PRD header) |
| SDLC documents | orchestrator Phases 1–2 | 2026-12-06 | | | | docs/sdlc/ (PRD 0.2, TRD 0.2, flow 0.2, brief 0.2, plan 0.2) |
| Plan review council | 4 reviewers (Rust feasibility, formats/data loss, simplicity/scope, security/release) | 2026-12-06 | 0 open (11 raised, all fixed in docs v0.2) | 0 open | Q-1 repo visibility | docs v0.2 changelogs |
| Traceability | orchestrator | 2026-12-07 | 0 | 0 | NFR-PORT-1 pending CI | docs/sdlc/traceability.md |
| Ship check (applicable items: secrets, input validation, deps) | vibe-app-security-check (#4, #6, #10) | 2026-12-07 | 0 | 0 | | No secrets in tree/history; size/depth limits + malformed tests per reader; `cargo deny` advisories + licences ok; owner bookmark data absent from tree and history (grep) |
| Transport, identity, device storage | secure-app-server-comm | n/a | | | | Only outbound call is pinned, hash-verified model download |
| DAST + authz matrix | security-self-test | n/a | | | | No server; CI `cargo deny` covers phase 3 intent |
| Data, vendors, rights | launch-data-protection-audit | n/a (light) | | | | No user data leaves machine; TRD §3, §7 |
| UI states | ui-states-audit | n/a (CLI) | | | | Design brief §5–6 covers error/empty/progress |
| Native launch / web perf | optimistic-app-launch, web-perf-pass | n/a | | | | NFR-PERF-1 timed run instead |
| Edge, WAF, DDoS | orchestrator Phase 5 | n/a | | | | No server; deployment = GitHub Releases (docs/ops/release-plan.md) |

## Performance (NFR-PERF-1)
Measured 2026-12-07, release build, Apple Silicon laptop CPU (`tests/eval.rs::perf_10k`):
- Dedupe 10k: 0.007 s (budget < 1 s) ✅
- Categorise 10k end-to-end with the model (load + embed + classify): 39.5 s; 34.3 s after item anchors (budget < 90 s) ✅

## Categorisation eval (G-3)
Eval set: 217 of the owner's real bookmarks (untracked, ADR-12); rules cover 28, model handles 189.
- Rules-only baseline: lenient 20.7%, strict 17.1%
- **Rules + model, `MIN_SCORE` 0.50, `MIN_MARGIN` 0.00: lenient 77.9% (169/217), strict 61.8% (134/217)** ✅ (target lenient ≥ 75%)

| MIN_SCORE | MIN_MARGIN | lenient | strict |
|-----------|------------|---------|--------|
| 0.50 | 0.00 | 77.9% | 61.8% |
| 0.45 | 0.00 | 77.9% | 61.8% |
| 0.40 | 0.00 | 77.9% | 61.8% |
| 0.00 | 0.00 | 77.9% | 61.8% |
| 0.55 | 0.00 | 71.9% | 57.1% |

History (for honesty about selection on the eval set): first run without a query instruction reached lenient 73.7% / strict 58.5% and stopped at the gate. One method change was then made, not tuned: bge-small's documented query instruction (`Represent this sentence for searching relevant passages: `) prepended to bookmark texts. No labels, taxonomy or rules were changed. The margin rule never helped on this set; it stays at 0.00.
Main remaining confusions: AI vs DevOps & Cloud / Development on GitHub repos, Shopping vs Food & Cooking for food shops.

### Item anchors and public eval set (2026-12-07)
Category score now also matches each comma item of the description. Public held-out test: 63.6% → 72.7% lenient; private: 77.9% → 78.3% lenient, 61.8% → 63.1% strict. Full method, sets, rejected options and remaining errors: `docs/research/categorisation-eval.md`.

## Build log
IP-00 … IP-13 implemented (Claude Haiku per step, reviewed and committed one commit per step). Reviewer fixes on top of implementer output: Firefox zero `dateAdded` → None (IP-05), `apt-get update` in CI (IP-10), category vectors embedded once (IP-11b), bge query instruction (IP-11c), README skip-list correction (IP-12).

## Launch decision
Ready to tag, pending one owner check. Done 2026-12-07: repo public (Q-1); CI green (test ubuntu + macOS, deny, musl); release dry run green on all 4 targets (run 47688829273), macOS artifact checksum + run verified. After the item-anchor change: local fmt, clippy, tests, `cargo deny` green; eval re-run (G-3 78.3%); CHANGELOG moved to `[0.1.0] - 2026-12-07`.
Open (owner), in order:
1. Push `main`; wait for CI green; re-run the release workflow via workflow_dispatch (dry run) on the new commit.
2. G-4: import an HTML output into Chrome, Firefox and Safari once.
3. `git tag -a v0.1.0 -m v0.1.0 && git push origin v0.1.0`.

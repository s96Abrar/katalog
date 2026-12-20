# Traceability: Katalog v1

Last updated: 2026-12-07

| FR / NFR | Flows | TRD | Steps | Tests / evidence | Status |
|----------|-------|-----|-------|------------------|--------|
| FR-1 read 6 formats | F-01 | §5 readers | IP-02, IP-04–07 | tests/{html,chrome,firefox_json,firefox_sqlite,safari}.rs vs frozen expected JSON; real Firefox/Safari exports + live places.sqlite smoke-tested | Done |
| FR-2 content sniffing | F-01 | §5, ADR-5 | IP-03a | tests/cli.rs content_is_sniffed_not_extension; ZIP/encrypted hints in detect.rs | Done |
| FR-3 N inputs, strict failure | F-01 | ADR-7 | IP-03a | tests/cli.rs good+bad input → exit 1, no output | Done |
| FR-4 JSON / HTML output | F-01 | §3, §5.5 | IP-02, IP-03a | tests/html.rs round trip; tests/cli.rs JSON/HTML outputs | Done |
| FR-5 output safety | F-01 | §4 | IP-03b | tests/cli.rs refusal tests (exists, --force, output==input, no stray temp) | Done |
| FR-6 dedupe | F-01 | §5.1–5.2 | IP-08 | tests/dedupe.rs key table + fixture (13 merged, 0 false merges) | Done |
| FR-7 skip non-portable | F-01 | §5.1 | IP-08 | tests/dedupe.rs counts (3 skipped, 1 bookmarklet); summary test | Done |
| FR-8 category mode | F-01 | §5.4 | IP-09 | tests/categorize.rs, tests/cli.rs category runs | Done |
| FR-9 folder mode | F-03 | §5.3 | IP-03a, IP-04 | tests/chrome.rs Chrome JSON vs HTML folder paths | Done |
| FR-10 domain rules | F-02 | §5.4 | IP-09 | tests/categorize.rs every rules row from taxonomy.md | Done |
| FR-11 model categorisation | F-01 | §5.4, ADR-1 | IP-10, IP-11a–c | tests/embed.rs, tests/download.rs (tamper → re-download), tests/eval.rs lenient 77.9% | Done |
| FR-12 abstain rule (`MIN_SCORE`, `MIN_MARGIN`) | F-01 | §5.4, ADR-11 | IP-11b, IP-11c | tests/eval.rs grid; MIN_SCORE 0.50, MIN_MARGIN 0.00 | Done |
| FR-15 keywords | F-01 | §3, §5.5 | IP-02, IP-05, IP-06 | fixtures with SHORTCUTURL/keyword; html round trip | Done |
| FR-13 summary | — | Design brief §6 | IP-12 | tests/cli.rs NO_COLOR, -q, summary counts | Done |
| FR-14 `KATALOG_MODEL_DIR` | F-01 | §5.4 | IP-10 | tests/download.rs KATALOG_MODEL_DIR | Done |
| NFR-SEC-1 | F-01 | §6 | IP-10 | download.rs size+SHA-256, https_only; tamper test | Done |
| NFR-SEC-2 | F-01 | §4, §6 | IP-03–07 | malformed/depth tests per reader; take()-limited reads | Done |
| NFR-SEC-3 | — | §8 | IP-01, IP-13 | ci.yml (deny job, weekly), dependabot.yml, SHA-pinned actions; cargo deny ok locally | Done |
| NFR-DATA-1 | F-01 | §6 | IP-03b, IP-06 | refusal tests; sqlite temp copy + defensive mode | Done |
| NFR-PRIV-1 | — | §9 | all | code review; no network except model download, or opt-in `--fetch` (ADR-13) | Done |
| NFR-UX-1 | — | Design brief | IP-01, IP-12 | tests/cli.rs; design brief summary/hints | Done |
| NFR-PERF-1 | — | §10 | IP-11c | status.md: dedupe 10k 0.007 s, categorise 10k 39.5 s | Done |
| NFR-PORT-1 | — | §8 | IP-13, IP-14 | release.yml dry run run 47688829273: 4/4 targets green, Linux static check passed; macOS artifact smoke-tested | Done |

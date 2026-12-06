# Traceability: Katalog v1

Last updated: 2026-12-06

| FR / NFR | Flows | TRD | Steps | Tests / evidence | Status |
|----------|-------|-----|-------|------------------|--------|
| FR-1 read 6 formats | F-01 | §5 readers | IP-02, IP-04–07 | reader unit tests | Planned |
| FR-2 content sniffing | F-01 | §5, ADR-5 | IP-03a | `tests/cli.rs` renamed fixture | Planned |
| FR-3 N inputs, strict failure | F-01 | ADR-7 | IP-03a | `tests/cli.rs` good+bad input | Planned |
| FR-4 JSON / HTML output | F-01 | §3, §5.5 | IP-02, IP-03a | round-trip tests | Planned |
| FR-5 output safety | F-01 | §4 | IP-03b | refusal tests | Planned |
| FR-6 dedupe | F-01 | §5.1–5.2 | IP-08 | `key()` table, dedupe fixture | Planned |
| FR-7 skip non-portable | F-01 | §5.1 | IP-08 | summary count test | Planned |
| FR-8 category mode | F-01 | §5.4 | IP-09 | CLI test | Planned |
| FR-9 folder mode | F-03 | §5.3 | IP-03a, IP-04 | Chrome JSON vs HTML path test | Planned |
| FR-10 domain rules | F-02 | §5.4 | IP-09 | rules table test | Planned |
| FR-11 model categorisation | F-01 | §5.4, ADR-1 | IP-10, IP-11a–c | eval (ignored test), tamper test | Planned |
| FR-12 abstain rule (`MIN_SCORE`, `MIN_MARGIN`) | F-01 | §5.4, ADR-11 | IP-11b, IP-11c | eval grid table | Planned |
| FR-15 keywords | F-01 | §3, §5.5 | IP-02, IP-05, IP-06 | round-trip test | Planned |
| FR-13 summary | — | Design brief §6 | IP-12 | `NO_COLOR`, `-q` tests | Planned |
| FR-14 `KATALOG_MODEL_DIR` | F-01 | §5.4 | IP-10 | env test | Planned |
| NFR-SEC-1 | F-01 | §6 | IP-10 | tamper test | Planned |
| NFR-SEC-2 | F-01 | §4, §6 | IP-03–07 | malformed-input tests | Planned |
| NFR-SEC-3 | — | §8 | IP-01, IP-13 | ci.yml, dependabot.yml | Planned |
| NFR-DATA-1 | F-01 | §6 | IP-03b, IP-06 | refusal tests, code review | Planned |
| NFR-PRIV-1 | — | §9 | all | code review | Planned |
| NFR-UX-1 | — | Design brief | IP-01, IP-12 | CLI tests | Planned |
| NFR-PERF-1 | — | §10 | IP-11c | timed run in status.md | Planned |
| NFR-PORT-1 | — | §8 | IP-13, IP-14 | release dry run | Planned |

# Categorisation eval

Version: 1.0   Status: Current   Owner: Abrar   Last updated: 2026-12-07
Depends on: PRD G-3, TRD §5.4, ADR-1, ADR-11, ADR-12, taxonomy.md

Shipped in 0.1.0: `bge-small-en-v1.5`, category score = mean of (description cosine, best item cosine), `MIN_SCORE` 0.50, `MIN_MARGIN` 0.00. Held-out public accuracy: **72.0% lenient, 67.4% strict**. Private G-3 gate: **78.3% lenient** (target ≥ 75%).

## 1. Eval sets

All three use one TSV format: `url, title, folder, expected`. `expected` holds up to three acceptable labels joined by `|`; the first is the strict label. Domain rules run first, as in `categorize()`; the model gets the rest.

| Set | Rows | Rules / model | Source | Use |
|---|---|---|---|---|
| `tests/fixtures/eval/general-dev.tsv` | 132 | 17 / 115 | Public, written from general knowledge | Tune here |
| `tests/fixtures/eval/general-test.tsv` | 132 | 7 / 125 | Public, same pass, alternate rows | Held out; check once per change, never tune on it |
| `.bookmarks/labeled.tsv` | 217 | 28 / 189 | Owner's real bookmarks, untracked (ADR-12) | G-3 gate; regression check only |

The public set has 12 rows per category plus 12 ambiguous rows (localhost, Google Drive, a bare blog home page) where `Uncategorized` is acceptable. It was written and split **before** any method change, so dev/test choices could not leak back into it. One person wrote both the set and the change, so a set labelled by someone else would be a stronger check.

Lenient = the prediction is any acceptable label. Strict = the prediction is the first label. One row is worth 0.76 points on a public split and 0.46 on the private set.

## 2. Results

| Method | Public dev | Public test (held out) | Private |
|---|---|---|---|
| Rules only | 17.4% / 17.4% | 8.3% / 8.3% | 20.7% / 17.1% |
| Model, description only, no query prefix | — | — | 73.7% / 58.5% |
| Model, description only, bge query prefix (IP-11c) | 69.7% / 62.9% | 63.6% / 59.1% | 77.9% / 61.8% |
| **Model, description + item anchors (shipped)** | **78.8% / 72.0%** | **72.7% / 68.2%** | **78.3% / 63.1%** |
| Same + `--fetch` page description (opt-in, ADR-13; 2026-12-20) | 81.1% / 74.2% | 75.0% / 71.2% | not run (would send private URLs) |

Cells are lenient / strict at each set's best grid point. The shipped thresholds (0.50 / 0.00) are best on dev and private; on public test they give 72.0% / 67.4%, against 72.7% / 68.2% at 0.45.

**Abstain never fires usefully.** Any `MIN_SCORE` from 0.00 to 0.50 gives the same accuracy on every set; any `MIN_MARGIN` above 0.00 lowers it. bge-small's cosines sit in a narrow high band, so a fixed cutoff can't separate "weak match" from "no match".

**Speed:** 10,000 bookmarks categorise in 34.3 s end to end (budget 90 s, NFR-PERF-1). The extra ~240 anchor embeddings are computed once per run.

## 3. What changed and why

Before: one vector per category, `"{name}: {description}"`. A long description averages its topics, so neighbours blur. Development and DevOps & Cloud both read as "software"; a bookmark matching one item strongly is diluted by the other 10.

After: each category also gets one vector per comma item of its frozen description (`"{name}: {item}"`, e.g. `"Security: VPN"`). Score = mean of the description cosine and the best item cosine (`embed::scores`). The description keeps the category's overall sense; the best item rewards a specific match. No taxonomy text, rule or threshold changed.

## 4. Tried and rejected (public dev)

| Variant | Dev lenient | Why rejected |
|---|---|---|
| Best item only, no description | 70.5% | A single-word match over-rewards (barely beats baseline) |
| Description, centred by per-category mean over a neutral set (hubness fix) | 67.4% | Worse than baseline |
| Items, centred | 74.2% | Below description + items |
| Description + items, both centred | 77.3% | No gain over uncentred |
| `bge-base-en-v1.5`, description only | 76.5% | — |
| `bge-base-en-v1.5`, description + items | 78.8% | Same as bge-small with items, at 3.3× download (438 MB) and ~2.7× run time |

## 5. Remaining errors (public test, 36 misses)

| Pattern | Misses | Example (expected → got) |
|---|---|---|
| Bare brand or low-information titles | 11 | Temu: Shopping → Movies & TV; Sofascore: Sports → Shopping |
| Tech-cluster neighbours | 8 | Terraform Documentation: DevOps & Cloud → Development; Compress PDF: Utilities → DevOps & Cloud |
| Should have abstained (`Uncategorized` acceptable) | 5 | Example Domain → DevOps & Cloud |
| Domain rule wrong on a multi-topic host | 2 | cooking.nytimes.com recipe: Food & Cooking → News (rule `nytimes.com`); Ask HN: Who is hiring?: Careers → News (rule `news.ycombinator.com`) |
| Other single errors | 10 | Merriam-Webster definition: Reference → Shopping |

Next candidates, cheapest first; each needs one dev run, then one test run:
1. Rules: stop subdomain matching for hosts with known topic subdomains (`nytimes.com`), or add exact-host exceptions. Fixes 2 test rows.
2. Relative abstain: compare the top score with the mean over all 21 categories, not a fixed cutoff. Targets the 5 should-abstain rows.
3. Brand titles need world knowledge the model lacks; only page content (rejected in ADR-1: offline, privacy) or a larger model would help.

## 6. How to run

```sh
# public dev (tune)
KATALOG_EVAL_TSV=tests/fixtures/eval/general-dev.tsv cargo test --release --test eval eval_accuracy -- --ignored --nocapture
# public test (held out; check once)
KATALOG_EVAL_TSV=tests/fixtures/eval/general-test.tsv cargo test --release --test eval eval_accuracy -- --ignored --nocapture
# private G-3 gate (owner's machine only)
cargo test --release --test eval eval_accuracy -- --ignored --nocapture
# --fetch variant (network; public sets only)
KATALOG_EVAL_FETCH=1 KATALOG_EVAL_TSV=tests/fixtures/eval/general-dev.tsv cargo test --release --test eval eval_accuracy -- --ignored --nocapture
# timing
cargo test --release --test eval perf_10k -- --ignored --nocapture
```

The test asserts lenient ≥ 75%, the G-3 gate for the private set. The public sets score below that, so they print their results and then fail; that's expected. Private-set output prints row titles: never paste it into tracked files (ADR-12).

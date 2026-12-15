# Technical questions with local evidence

[Español](README.es.md)

Each suite contains 30 synthetic questions across three separate TypeScript projects and their Markdown notes. These published cases are for regression testing. Use new, independently written questions to measure performance on unseen work.

## Prepare a local run

From the repository root, use Python 3.8+ with its standard library and Git 2.32+. The first command checks the frozen SHA-256 manifests, each suite’s rubric, case mix, source paths and evidence anchors. The second creates a new directory outside any Git project. It writes only the contents of `files`, with one local Git commit per `repo` and no remote. Neither command starts the app or contacts a provider.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 "$QA/prepare.py" --check
OUT="$(mktemp -d)/sources"
python3 "$QA/prepare.py" --prepare "$OUT"
```

1. Use an isolated test profile. Run `blind`, then `reserve`, then any additional suites. In each, run `a`, `b`, `c` in order. Connect **only** the printed pair for the current domain, starting with `$OUT/blind/a/repo` and `$OUT/blind/a/notes`. Disconnect it before switching. Keep the fixture directory, real projects, personal notes and earlier answers out of the index. A cloud provider may receive the question and retrieved passages.
2. Follow the JSON `cases` order, Spanish on odd positions and English on even ones. Send only `question` in a clean conversation. Record the first complete answer, numbered citations with paths, line ranges and text, and elapsed time from request through retrieval to completion. Record the app version, model and settings separately. Count service errors as failures without retries.
3. Grade without seeing timing or provider. Compare meaning against `expected` and inspect actual cited lines against `files`. Require the requested language, correct result, conditions and units, and a workable fix or test when requested. Support current behavior with code and decisions with notes. Equivalent evidence is valid. `sources` contains anchors for reviewers. A source list alone earns no credit.
4. After grading, count a combined pass only for a fully correct, cited answer in **under 5,000 ms**. Report by language and kind. Each suite targets 24/30 overall and 15/18 engineering solutions, with six behavior and six comparison cases. See the [frozen rubric in Spanish](blind/rubrica.md).

Additional suites such as `fresh` use the same five files, `a.json`, `b.json`, `c.json`, a suite-specific `rubrica.md` and a `SHA256SUMS` manifest covering those four files. Freeze them before the first run.

## Audit requests before using Gemini

The [engineering review in Spanish](../../../../docs/revision-ingenieria-gemini-2026-12-14.md) explains the limits of these tests. In the macOS development environment, these commands rebuild synthetic requests twice and probe instructions, calculations and citations offline.

```sh
python3 -B src-tauri/tests/fixtures/technical-qa/audit_requests.py --repeat --require-complete
WB_VERIFY_SYNTHETIC_CITATIONS=1 python3 -B src-tauri/tests/fixtures/technical-qa/diagnose_retrieval.py
(cd src-tauri && cargo test --locked --offline --lib technical_audit:: -- --ignored --nocapture)
```

The strict check keeps the historical masks unchanged and also requires every reference at retrieval, selection and serialization. Set `WB_VERIFY_SYNTHETIC_CITATIONS=1` on the full audit to reopen every result and check the path, lines and text. Run the independent bilingual probe separately because it creates and removes a temporary synthetic suite. These checks do not measure generated answer quality or latency.

## Verify the published scores

Run `python3 -B "$QA/score.py" --allow-incomplete` from the repository root to check the [CSV](../../../../docs/gemini-0.1.50.csv) against the frozen cases and cited line ranges. It keeps the recorded assessment of meaning. A truncated answer never passes the combined check. It recomputes combined and engineering passes with every available completion clock strictly below 5,000 ms. Pass a CSV path to check a different report. Omit `--allow-incomplete` to reject runs with missing trailing cases. An incomplete run cannot earn a pass.

## Compare consecutive runs

From the repository root, pass the CSV files in execution order. Each run must occupy one contiguous block of 30 rows. The second command tests the boundaries with synthetic data.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/compare.py" docs/gemini-atlas-0.1.59.csv docs/gemini-boreal-0.1.60.csv \
  docs/gemini-delta-0.1.61.csv docs/gemini-estela-0.1.62.csv
python3 -B "$QA/test_compare.py"
```

`compare.py` validates each CSV with `score.py` and keeps the original grades. It reports correct answers with citations, on-time responses, combined passes and engineering solutions meeting both criteria. To count as on time, both the internal clock and the interval from Send to save must be between 1 and 4,999 ms. Service errors stay in the denominator and are excluded from the on-time count and median save time. The median uses only positive save times and includes the sample size.

The final check considers only the last two runs. `PASS` requires at least 24/30 combined passes and 15/18 engineering passes **in each run**. Revision, build, model and thinking level must be recorded, constant and identical across both runs. The suites must be distinct, marked `repeat=0` and contain no questions seen earlier in the supplied reports. The script can verify only the recorded settings and questions. The example returns `NOT CONFIRMED`. It also checks for identical project contents and repeated questions after Unicode normalization and case folding. It cannot identify paraphrases.

## Detect regressions

Before spending quota, run the seven known suites from the [version comparison](../../../../docs/regresiones-gemini-2026-12-14.md) with the development dependencies installed. The offline check reports the suite and case for each lost anchor, anchor split across citation keys or unexpected response schema in the final request.

```sh
source scripts/macos-env.sh
(cd src-tauri && WB_TECHNICAL_MODEL=gemini-3.1-flash-lite cargo test --locked --offline --lib offline_technical_regressions -- --ignored --nocapture)
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/compare.py" --explain docs/gemini-atlas-0.1.59.csv docs/gemini-iris-0.1.65.csv
```

`--explain` separates service errors, truncation, verification rejections, content or citation errors and late correct answers. The breakdown by minimum evidence count pools all supplied attempts, including repeats. Routing is an independent measure.

The `clock_source` column identifies the start of the external timer. Use `observed_save` for the interval from button press to confirmed save and `native_command_to_observed_save` for a test starting at the native command. The latter excludes earlier UI work and provides exploratory results only. Paired comparisons require the same timer in both builds. Only button timings qualify for the sustained target. Service failures without a save stay in the denominator and are excluded when identifying the timer.

- `--require-no-loss baseline.csv candidate.csv` compares two distinct configurations with the same model, the same frozen suite, recorded routes and both clocks. It exits 1 on any case lost in cited correctness, timing, combined success or routing. Gains are listed separately. Invalid input exits 2. Investigate losses for both application changes and service variability.
- `--require-sustained first.csv second.csv` exits 1 unless both final fresh runs meet the thresholds. Supply earlier reports in order to detect overlap. Mark reused cases with `repeat=1`. Run the paired comparison and fresh evaluation separately.

To compare two prompts on three known projects, run `python3 -B paired_pilot.py ../../../../docs/gemini-piloto-pareado-0.1.66.csv` here. Each pair consists of consecutive `old` and `new` submissions of the same case. Alternate the order within each project. The tool checks recorded routes, clocks, sizes and counts. Equal byte counts do not guarantee identical text. The gains and losses help diagnose regressions. Mark all these cases as repeats.

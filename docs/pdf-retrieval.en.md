# Interview PDFs · local test on macOS

[Español](pdf-retrieval.md) · 2026-12-13 · Apple Silicon · 0.1.50

## Cross-language search in `271207b`

The last two blind sets scored **9/10 and 7/10** on text PDFs, compared with 8/20 combined for `f438384`. All 8/10 successful comparisons had every required excerpt in the correct file and on the correct physical page. Keeping only the first three passages would have passed 5/10. Search returned no PDF passages in 8/10 unanswerable cases. A separate set with ten answerable questions passed 8/10. No Gemini calls were made in this evaluation.

| Layout | Complete comparisons | No passage when absent |
| --- | ---: | ---: |
| Text | 8/10 | 8/10 |
| Two columns | 8/10 | 8/10 |
| Scan | 6/10 | 8/10 |
| Scan and digital footer | 7/10 | 8/10 |

The last pair (cc and dd) reused the files of sets 4 and f, drawn before writing the questions. We checked for verbatim duplicates and found none. The final executable was tested on this pair once. We ran 20 rounds with different revisions and stopped at the first pair to reach 8/10 in each category. One individual set still fell short of eight. Each new set used five cross-language comparisons and five absent facts. Independent authors prepared synthetic documents and questions without access to the implementation or previous tests. The inputs and binary were fixed before scoring. The typed and selected-turn paths produced the same totals. Layouts and repeated turns do not count as additional questions. For the 20 typed text cases, median retrieval was 57.9 ms and the slowest took 1984.4 ms, including first use in a fresh test process per set. This excludes PDF import, generation and display.

**How representative is this?** We tested several revisions in sequence. The [first runs](../src-tauri/tests/fixtures/pdf-interview/multilingual/first-pass.csv) passed 255/400 across versions. Replaying all [sets](../src-tauri/tests/fixtures/pdf-interview/multilingual/README.md) with the final code passed 149/200 comparisons and 138/200 absent facts. The same questions with `f438384` scored 84/200 and 76/200. In total the final code scored 287/400 (71.75%), compared with 160/400 for the starting revision. With just the first three passages it found 130/200 complete comparisons. The final pair alone cannot establish a sustained 80% rate. On the earlier 140 text cases, complete retrieval fell from 95 to 87 of 98 answerable questions, including a change from 52 to 48 of 55 comparisons. Correct empty results went from 40 to 38 of 42.

Interview mode ranks authorized excerpts with a bundled multilingual model and falls back to keyword search if unavailable. A comparison can use two extra excerpts within a total of 4,200 characters. Direct lookups check that the source states the requested value. This can still miss a translated qualifier or retrieve an unrelated detail. [Architecture](ARCHITECTURE.en.md).

## Comparisons and missing facts in `f438384`

The **blind check for `f438384`** passed 5 of 10 retrieval cases, up from 1 of 10 with `b340614`. Ten new questions used previously seen documents. The executable was frozen before reviewing them. Search returned every required excerpt for 2 of 5 comparisons and no excerpts for 3 of 5 unsupported questions. Gemini Flash returned HTTP 429 when asked for cited answers. The test provides no estimate of model accuracy or response time.

We added 74 questions to the original 66. The totals combine tuning cases and controls. Each version used identical inputs across four layouts, both as typed questions and as selected turns. The two paths produced the same success counts. Manual search time in milliseconds excludes import, network, generation and display.

| Layout | Complete comparisons before → now | All supported questions before → now | Missing facts with no passages before → now | Current median and p95 |
| --- | ---: | ---: | ---: | ---: |
| Text | 40 → 52 of 55 | 81 → 95 of 98 | 9 → 40 of 42 | 13.90 and 23.30 |
| Two columns | 40 → 52 of 55 | 81 → 95 of 98 | 9 → 40 of 42 | 14.23 and 26.79 |
| Image | 37 → 48 of 55 | 78 → 91 of 98 | 9 → 40 of 42 | 14.13 and 24.99 |
| Image with digital footer | 37 → 48 of 55 | 78 → 91 of 98 | 9 → 40 of 42 | 14.36 and 22.36 |

**Changes.** Interview search gives different documents a chance to rank before selecting up to three authorized pages. For targeted questions it checks the entity, quantity, unit and event. Excerpts try to finish the last sentence. Switching topics limits carryover of old drafts and pages. If a recognized document question lacks evidence and no other source is relevant, the app can give a local explanation or mark the turn unanswered in Auto. For partial comparisons the prompt asks the model to cite each supported side separately and identify what is missing.

**Generalization.** Across the 74 additions, complete text comparisons rose from 27/41 to 38/41 and empty results for missing facts from 2/33 to 31/33. These include tuning cases. First passes on `reserve`, `final`, `confirm` and `exam` passed 9/12, 7/10, 6/10 and 5/10 respectively across both criteria. Only the first three were subsequently used for tuning. In the untouched exam, E01 required two résumé pages and a posting. E04 and E05 missed evidence across languages. E08 and E09 returned related passages without the requested languages or software. Related passages alone cannot establish that the model would invent an answer. OCR differences also caused four literal misses on scans.

**Installed app.** Two missing facts triggered local messages in Spanish and English in 6 and 8 ms on `d86ed2c`. Both persisted without citations after reopening. On `f438384` a third took 6 ms locally. All three live Gemini comparisons, including a three-document request, returned HTTP 429. Synthetic sessions used no recordings. Neither errors nor local messages count as Gemini responses.

[Aggregate results](../src-tauri/tests/fixtures/pdf-interview/comparisons.csv) · [Individual measurements](../src-tauri/tests/fixtures/pdf-interview/comparisons-cases.csv) · [Reproduction](../src-tauri/tests/fixtures/pdf-interview/README.md)

## Earlier extraction and OCR test in `b340614`

For typed questions, retrieval returned **all expected evidence in 54 of 57 cases with selectable text and 52 of 57 with scans**. On the separate holdout with 14 answerable questions, it scored 12 and 11 respectively. The test stops before answer generation.

## Test design

Three synthetic scenarios contain a résumé, a job posting and interview preparation notes. One includes a competing offer. We generated ten two-page documents and 66 questions in English and Spanish. Of these, 57 were answerable, including 14 requiring two pages, and 9 asked about missing details. The four layouts reuse the same questions. No private CVs, real meeting databases or AI services were involved.

A reference phrase must occur in a returned excerpt from the correct file and physical page. Case, accents and spacing are normalized. Numbers and punctuation are retained. The correct page with a snippet that omits the answer fails. An OCR typo can also fail an exact match. The metric does not check the relevance of every other passage.

| Input | Previous typed | Current typed | Previous selected turn | Current selected turn | Current typed median and p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Selectable text | 30/57 | 54/57 | 31/57 | 54/57 | 8.90 and 13.93 ms |
| Two text columns | 30/57 | 54/57 | 31/57 | 54/57 | 8.84 and 13.83 ms |
| Image only | 9/57 | 52/57 | 9/57 | 52/57 | 8.64 and 14.05 ms |
| Scan with a selectable footer | 0/57 | 52/57 | 0/57 | 52/57 | 8.62 and 13.86 ms |

On selectable text, results were 16/16 for résumés, 13/14 for practice notes, 12/13 for job postings and 13/14 for comparisons. On scans the comparisons fell to 11/14. The two-column layout writes text in column order. Table reconstruction and interleaved text streams remain untested.

Of 9 unanswerable questions, the new search returned no excerpts for 7 and related material for 2. Those two asked for a contract duration and an exact performance date. Related material does not substantiate either claim. On hybrid scans the earlier reader returned no material even for answerable questions because it missed the body.

## Extraction, retrieval and response

- **Extraction.** The app uses PDFKit and Vision. The new reader extracted 69 of 71 target phrases from scans, up from 25. For up to four short lines of native text in the margins with visible content in the middle, it masks the native text before applying OCR. The longest side for PDF OCR is capped at 1,350 pixels. Median import time for a two-page scan rose from 824 to 931 ms in this run.
- **Retrieval.** Interview mode filters by session and permission before ranking up to 20 candidate pages. It favors distinct nearby terms, bilingual alternatives and rarer terms. At most three excerpts are returned. Introductions can use the beginning of a recognized résumé. For specific attributes such as pay and dates, the search checks attribute cues and, where detected, multiword proper names. Abbreviations, mistranscribed names and multiple offers in one document can remain ambiguous.
- **Answer.** Tests cover instructions and context selection to help Gemini separate personal experience, practice suggestions and job requirements. Local tests also check per-session permission revocation. Permission allows the app to send excerpts, the filename without its directory and the page number. Use filenames without personal details and check the original page. These tests do not measure Gemini accuracy, speech recognition or end-to-end latency.

## Interpreting the results

The same test harness ran against `2a92612` and `b340614`. The first two sets informed development. The `check` set was held out until the executable was frozen. On this set, selectable text improved from 7/14 to 12/14 and scans from 1/14 to 11/14. This is a small synthetic sample.

Timings cover `retrieve_with_focus` in a Rust test executable with in-memory SQLite. Cloud permissions are enforced locally without contacting a provider. We tested typed input and a single selected turn with no other data sources. Import, generation and rendering are excluded. Additional search work increased the median from 2.46 ms for selectable text.

[Aggregated results](../src-tauri/tests/fixtures/pdf-interview/results.csv) · [Individual measurements](../src-tauri/tests/fixtures/pdf-interview/cases.csv) · [Local reproduction](../src-tauri/tests/fixtures/pdf-interview/README.md)

Reimport the original PDF to recover text previously lost on scanned pages. The update preserves existing citations and cannot reconstruct pages from a past extraction.

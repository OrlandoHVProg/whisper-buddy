# Interview PDFs · local test on macOS

[Español](pdf-retrieval.md) · 2026-12-13 · Apple Silicon · 0.1.50

[Search tests and interface review for local 0.1.52](validacion-mac-0.1.52.en.md)

[Changes and results for local 0.1.51](validacion-mac-0.1.51.en.md)

## Interview retrieval with `03e9566`

Version 0.1.50 scored **118/140 (84.3%)** on seven unseen sets, with 62/70 complete comparisons and 56/70 correct abstentions. Separate direct controls scored 20/28. The first four sets scored 14, 18, 19 and 14 out of 20. The next three met the threshold in a full independent block with the **same executable**.

The final three sets scored **17/20, 16/20, 20/20**, totaling **53/60**, with 27/30 complete comparisons and 26/30 correct abstentions. Spanish questions scored 26/30 and English questions scored 27/30. Direct controls scored 10/12. The median context for a comparison in the entire series grew from three to six passages. The limit is eight excerpts across at least four documents, with a combined budget of 7,200 characters.

An independent author prepared four fictitious interview documents with eight pages and 24 questions per set, evenly split between Spanish and English. Authors had no access to the implementation. The documents and answer keys were frozen before scoring. Development used aggregate counts and separate examples. [Cases, hashes, measurements and reproduction steps](../src-tauri/tests/fixtures/pdf-interview/sustained/README.md).

- Comparisons require **every** reference string in the returned excerpts from the right files, languages and physical pages. Other passages may also appear in context. This measures coverage. It does not assess each extra passage for relevance.
- A missing fact requires **zero PDF excerpts**. The predeclared threshold was 16 out of 20 in each of three consecutive sets and 24 out of 30 per category across those sets.
- The primary metric counts only the first run with typed questions on text PDFs. For the last three sets, median retrieval time was 34.1 ms, the 95th percentile was 116.6 ms and the maximum was 1692.3 ms. The debug test executable measures local retrieval. Times exclude import, generation and UI.

### First attempt for every group

Across all attempts and revisions, retrieval scored **786/1040**. Several builds were evaluated until one passed. Stopping once a group passes favors the final group. Its result cannot establish general accuracy.

| Sets | Scores by set | Total | Comparisons | Missing facts | Direct controls |
| --- | --- | ---: | ---: | ---: | ---: |
| 1–3 | 16/20, 17/20, 13/20 | 46/60 | 26/30 | 20/30 | 8/12 |
| 4–6 | 13/20, 16/20, 14/20 | 43/60 | 23/30 | 20/30 | 7/12 |
| 7–9 | 18/20, 14/20, 15/20 | 47/60 | 24/30 | 23/30 | 9/12 |
| 10–12 | 18/20, 17/20, 15/20 | 50/60 | 26/30 | 24/30 | 10/12 |
| 13–15 | 18/20, 16/20, 17/20 | 51/60 | 27/30 | 24/30 | 9/12 |
| 16–18 | 15/20, 16/20, 10/20 | 41/60 | 21/30 | 20/30 | 10/12 |
| 19–21 | 18/20, 13/20, 13/20 | 44/60 | 28/30 | 16/30 | 5/12 |
| 22–24 | 12/20, 17/20, 17/20 | 46/60 | 23/30 | 23/30 | 4/12 |
| 25–27 | 13/20, 16/20, 12/20 | 41/60 | 22/30 | 19/30 | 6/12 |
| 28–30 | 14/20, 16/20, 15/20 | 45/60 | 24/30 | 21/30 | 5/12 |
| 31–33 | 15/20, 13/20, 15/20 | 43/60 | 24/30 | 19/30 | 5/12 |
| 34–36 | 15/20, 16/20, 11/20 | 42/60 | 21/30 | 21/30 | 10/12 |
| 37–39 | 15/20, 9/20, 18/20 | 42/60 | 21/30 | 21/30 | 6/12 |
| 40–42 | 15/20, 17/20, 16/20 | 48/60 | 25/30 | 23/30 | 4/12 |
| 43–45 | 12/20, 13/20, 14/20 | 39/60 | 18/30 | 21/30 | 5/12 |
| 46–48 | 14/20, 18/20, 19/20 | 51/60 | 27/30 | 24/30 | 7/12 |
| 49 | 14/20 | 14/20 | 8/10 | 6/10 | 3/4 |
| 50–52 | 17/20, 16/20, 20/20 | 53/60 | 27/30 | 26/30 | 10/12 |

### Regressions and replays

Retrieval separates sources mentioned in an introductory phrase from the requested property. It distinguishes counts from identifiers and checks whether the action and object occur in the same statement. For translated queries it can check whether both topic and question point to one sentence. The table compares identical cases against `271207b`.

| Test | Baseline | `03e9566` | Recovered | Lost |
| --- | ---: | ---: | ---: | ---: |
| Prior mixed set | 125/140 | 130/140 | 12 | 7 |
| Prior bilingual set | 287/400 | 361/400 | 82 | 8 |
| All comparison and absence sets | 594/1040 | 821/1040 | 263 | 36 |
| Additional direct controls | 145/208 | 123/208 | 15 | 37 |

The larger replay scored **78.9%** on the primary metric. In particular, single-document controls dropped from 145 to 123 correct lookups. A stricter rejection rule can miss a real answer. A missing excerpt is not proof that the original file lacks a fact. The final block clears the retrieval threshold. The larger replay remains below 80%.

The entire series includes repeated questions. Changing layout or selecting a transcript turn does not add new questions either. Remaining errors include missing one side of a comparison, returning a related passage without the requested fact, and text lost during OCR.

| Layout | Last three sets | Entire series | Comparisons | Missing facts | Direct controls |
| --- | ---: | ---: | ---: | ---: | ---: |
| Text | 53/60 | 821/1040 | 441/520 | 380/520 | 123/208 |
| Two columns | 54/60 | 821/1040 | 441/520 | 380/520 | 120/208 |
| Scan | 52/60 | 801/1040 | 419/520 | 382/520 | 121/208 |
| Scan with digital footer | 53/60 | 780/1040 | 388/520 | 392/520 | 111/208 |

### Answers with citations

On the installed `03e9566` build, `gemini-3.5-flash-lite` returned HTTP 429 due to a usage limit. Retrieval found both passages in 538 ms. A separate synthetic interview used `gemini-3.8-flash` for that session only. It had access to two one-page synthetic PDFs, an English CV and a Spanish job posting. All four calculations were correct with citations to page 1 of both PDFs. One English question received a Spanish answer. **Only one of four responses finished in under five seconds.**

| Question | Verified result | Retrieval | Total |
| --- | --- | ---: | ---: |
| Staged rollout | The team's 15% exceeded the required 10% by 5 percentage points. | 24 ms | 20.457 s |
| Cold start | A 30% reduction from 900 ms sets a ceiling of 630 ms. The result of 540 ms leaves 90 ms of headroom. | 28 ms | 5.189 s |
| One fewer workshop | Four workshops for six attendees. Three would still meet the minimum. | 73 ms | 22.613 s |
| Android releases | Eight versus six covers 133.33% of the minimum, two releases above it. | 25 ms | 4.353 s |

The rollout was a repeat of a question for which the previous build found just one PDF. The other three questions requested different calculations from earlier tests. The salary was absent. The app declined to infer it locally in 8 ms without contacting Gemini. This abstention is excluded from the four answers. These UI checks are separate from blind retrieval tests and do not establish Gemini's performance on engineering questions.

## Earlier evaluation of `271207b`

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

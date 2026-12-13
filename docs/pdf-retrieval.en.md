# Interview PDFs · local test on macOS

[Español](pdf-retrieval.md) · 2026-12-13 · Apple Silicon · 0.1.50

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

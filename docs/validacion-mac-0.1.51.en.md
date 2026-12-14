# WhisperBuddy 0.1.51 · Local Mac validation

[Español](validacion-mac-0.1.51.md) · 2026-12-13 · Apple Silicon · Code `9fe0d60`

## Interview workflow

Attach PDFs at either setup step. The list scrolls to the new attachment and uses position to distinguish duplicate names without showing paths. Separate controls show which files are included and which files may send excerpts to Gemini. Excluding a file revokes its permission.

**If a previously imported scan showed only a page number, attach the original again.** The old detector checked the middle of the page and could miss short scans. The new probe masks just the selectable margin lines and checks the whole page. Vision preserves reading order and physical page numbers. Blank pages and isolated native headings or footers skip OCR.

Direct retrieval now distinguishes uncertain language from translation. When lexical evidence is sparse, the translation fallback checks the question and subject against a single clause. It recognizes singular replies to plural questions and separates counts of teams from counts of team members. Query vectors are reused within one search.

## Synthetic PDF results

The same PDFs were used for both versions, with per-file permissions and an in-memory meeting. Comparisons require every reference phrase in the returned excerpts on the correct pages. Abstention requires zero PDF passages. Direct lookups are scored separately. A hit can include additional passages. See the [earlier protocol](pdf-retrieval.en.md) and [reproduction guide](../src-tauri/tests/fixtures/pdf-interview/regression51/README.md).

| Questions and layout | Comparisons | Correct abstentions | Direct | Total |
| --- | ---: | ---: | ---: | ---: |
| 1,248 historical, text | 441 → 441 / 520 | 380 → 385 / 520 | 123 → 128 / 208 | 944 → 954 |
| Same set, scans with selectable footers | 388 → 418 / 520 | 392 → 385 / 520 | 111 → 124 / 208 | 891 → 927 |
| 180 new, text | 44 → 44 / 60 | 48 → 48 / 60 | 27 → 29 / 60 | 119 → 121 |
| Same set, scans with selectable footers | 19 → 42 / 60 | 54 → 49 / 60 | 11 → 28 / 60 | 84 → 119 |
| First 96, two columns | 19 → 19 / 30 | 24 → 24 / 30 | 11 → 14 / 36 | 54 → 57 |
| First 96, scans without footers | 18 → 18 / 30 | 26 → 26 / 30 | 11 → 14 / 36 | 55 → 58 |

Manual questions count once. Selected turns, layouts and reruns are controls. See [paired results](../src-tauri/tests/fixtures/pdf-interview/regression51/results.csv) · [Paired summary](../src-tauri/tests/fixtures/pdf-interview/regression51/summary.csv). Both independent groups of 96 and 84 questions were frozen before scoring. The first run exposed the missing margins. We reproduced the issue in a nine-page native test and reran the first group after fixing it. The second group was held back until after the fix.

### Remaining limitations

- The six new text sets scored 13, 15, 16, 14, 16 and 18 out of 20 on comparisons and abstentions. That is **92/120 (76.7%)**, below the sustained 80% target. Direct lookups scored 12/30 in Spanish and 17/30 in English, previously 12 and 15.
- Historical text lookups gained nine correct results and lost four. They are still 17 short of the earlier reference of 145/208.
- On scans with selectable footers, extraction found 176/180 reference phrases, up from 68/180. Five more unsupported questions returned related passages. Verify the specific fact on the cited page.
- These tests measure local retrieval. Cited Gemini answers within five seconds require a separate evaluation. No provider requests were made.

## Interface and application

[Settings, permissions and the floating window](interface.en.md) were checked in English and Spanish. The settings audit covered 140 combinations of size, tab, browser engine and language. Controls, updates and WhisperDev fit at 760 × 580. Closing Updates restores the previous section and focus. In a 510 × 330 floating window, each track has a retry action. Compact notices leave 25 more vertical pixels for both equally sized panes. View supports keyboard navigation and Escape.

Vitest passed 189 tests and skipped one. Rust passed 419 with 28 ignored in the default run. Six E5 tests and the PDF benchmark ran separately. Another 96 browser checks with mocked app services covered the interface, meeting lifecycle, usability and updates. Native checks included PDFKit, Vision and Calendar. VoiceOver during a real call still needs review.

This build uses a local signature for one Mac. [WhisperDev's public release](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.50) was 0.1.50 at the time of this test.

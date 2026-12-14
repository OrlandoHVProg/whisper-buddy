# WhisperBuddy 0.1.52 · Mac validation

[Español](validacion-mac-0.1.52.md) · 2026-12-14 · Apple Silicon · Code `bb8d0f3`

## Interview PDFs

WhisperBuddy weighs sentences from authorized pages against the full question and a version without proper names. For selection questions it also checks how much the requested property contributes to the match. The local search checks units, activities, weekdays and pay periods. A page number should never stand in for a count.

E5 runs on the Mac. Additional candidates pass through the same file permissions. Ranking can discount a heading while preserving the original quotation and physical page. These tests cover retrieval before answer generation. They used fictional documents and made no Gemini calls.

## Six unseen batches on one build

The previous target used ten comparisons and ten unanswerable questions per batch. Text scored **105/120 (87.5%)**, reaching **at least 16/20 in all six batches**. Scans scored 100/120. The first batch scored 15/20 and the next five met the threshold. The [previous 76.7%](validacion-mac-0.1.51.en.md) came from other questions. The table compares both versions on identical inputs.

| PDF | Version | Comparisons | Correct abstentions | False hits | Direct ES | Direct EN | Comparisons and abstentions | Three main groups | Overall | Quotes read |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Text | 0.1.51 | 49/60 | 50/60 | 10 | 25/60 | 10/24 | 99/120 (82.5%) | 124/180 (68.9%) | 134/204 (65.7%) | 204/204 |
| Text | 0.1.52 | 59/60 | 46/60 | 14 | 43/60 | 18/24 | 105/120 (87.5%) | 148/180 (82.2%) | 166/204 (81.4%) | 204/204 |
| Scan with digital footer | 0.1.51 | 45/60 | 49/60 | 11 | 23/60 | 9/24 | 94/120 (78.3%) | 117/180 (65.0%) | 126/204 (61.8%) | 199/204 |
| Scan with digital footer | 0.1.52 | 55/60 | 45/60 | 15 | 40/60 | 17/24 | 100/120 (83.3%) | 140/180 (77.8%) | 157/204 (77.0%) | 199/204 |
| Scan | 0.1.51 | 46/60 | 49/60 | 11 | 23/60 | 9/24 | 95/120 (79.2%) | 118/180 (65.6%) | 127/204 (62.3%) | 199/204 |
| Scan | 0.1.52 | 55/60 | 45/60 | 15 | 40/60 | 17/24 | 100/120 (83.3%) | 140/180 (77.8%) | 157/204 (77.0%) | 199/204 |

| Batches in order | Comparisons and absences out of 20 | Including Spanish lookups out of 30 |
| --- | --- | --- |
| Text | 16, 18, 19, 17, 17, 18 | 25, 27, 26, 24, 24, 22 |
| Scan with digital footer | 15, 17, 18, 17, 17, 16 | 24, 26, 23, 24, 23, 20 |
| Scan | 15, 17, 18, 17, 17, 16 | 24, 26, 23, 24, 23, 20 |

**Limits.** Comparisons and direct retrieval improved, with four more false hits per layout on unanswerable questions. Spanish lookups scored 43/60 on text and 40/60 on scans. The stricter target of 80% in every category remains open. Five reference phrases were missing before ranking on scans. OCR alone cannot account for all failures.

## Scoring

Two independent authors prepared reserves 15 and 16 without access to the search code. Each contains three fictional interviews, each with a CV, job posting, preparation notes and project. There are 204 distinct questions. Comparisons require both quotes across languages. Direct lookups require the expected quote. Source, physical page and text must match. Positive cases may contain additional passages. Unanswerable questions require zero passages.

Layouts reuse the same material. Only typed queries count toward totals. Selected turns check consistency. Question files were frozen with SHA-256 before evaluation. Changes used aggregates and separate development examples. Reserve questions, names and expected answers were kept out of the retrieval code.

The first 14 reserves used earlier candidates. Across **all** first attempts, comparisons and absences scored 811/960 (84.5%) for text, 794/960 (82.7%) with a digital footer and 795/960 (82.8%) for plain scans. Including Spanish and English controls yielded 1299/1632 (79.6%) on text. These figures combine several builds.

[Batch results](../src-tauri/tests/fixtures/pdf-interview/regression52/summary.csv) · [Hashes](../src-tauri/tests/fixtures/pdf-interview/regression52/manifest.csv) · [Audit instructions](../src-tauri/tests/fixtures/pdf-interview/regression52/README.md). The repository excludes the new question banks and PDF files. Counts can be audited, but hashes alone cannot reproduce individual searches.

## Previous questions

Arrows run from 0.1.51 to 0.1.52 on identical inputs. The 180 questions were previously evaluated and reused in development.

| Reused questions | Comparisons | Correct abstentions | Direct | Total |
| --- | ---: | ---: | ---: | ---: |
| 180 · Text | 44 → 50/60 | 48 → 53/60 | 29 → 46/60 | 121 → 149/180 |
| 180 · Digital footer | 42 → 50/60 | 49 → 53/60 | 28 → 45/60 | 119 → 148/180 |
| 1248 · Text | 441 → 472/520 | 385 → 392/520 | 128 → 155/208 | 954 → 1019/1248 |
| 1248 · Digital footer | 418 → 446/520 | 385 → 392/520 | 124 → 152/208 | 927 → 990/1248 |

On the 180-question set, Spanish text lookups improved from 12 to 23 out of 30. Correct abstentions on scans with digital footers rose from 49 to 53 out of 60. Separate development sets scored 50/60 Spanish lookups with 28/30 abstentions and 46/60 numeric lookups with 20/30 abstentions. A project total can still be mistaken for a subtask count.

In the 1,248-question history, scans with digital footers produced 128 false hits out of 520 unanswerable questions, down from 135. The increase on unseen scans means this improvement did not generalize to the new interviews.

## Interface

We reviewed the app with [Damir Sokolovsky’s unslop skill](https://github.com/heydamir/unslop) and kept Instrument Sans, charcoal surfaces and lavender selection. Timestamps connect transcript evidence and answers.

- **Spacing and color.** Fields, headings, actions and permissions align across setup, Settings, review and updates. Neutral surfaces separate controls from selection.
- **Icons and copy.** Standard Lucide controls use 16 px icons. Status indicators retain their distinct sizes. The default provider is separate from the provider being edited. Accessible permission names distinguish files with identical names.
- **Type and layout.** The app uses fewer weights and tabular timestamps without negative tracking. The floating panes still split evenly, with 15 px text at weight 450 on both sides. A regression test caught a weight change and the original weight was restored.
- **Details, visuals and motion.** Keycaps separate shortcuts from labels. The sample transcript highlights the selected row and its corresponding time in the quote. The answer highlight is quieter and respects reduced motion. No illustrations were added.

## Checks

434 Rust tests, six explicit E5 checks and 189 Vitest tests passed. The ordinary suites skipped 28 Rust tests and one Vitest test. Clippy completed with existing warnings. Chromium recorded 96 checks with simulated Tauri IPC. Settings and PDF setup were checked in WebKit and Chromium in English and Spanish, with floating widths from 510 to 690 px. Local DMG verification, code signing, native integrations, bundled model and library launch passed. History and preferences matched the backup.

## Community distribution

The [0.1.52 DMG](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.52) for Apple Silicon was built separately with an ad hoc signature and without Apple notarization. Checks covered the bundled files, the E5 model, the app signature and native integrations. The public package excludes the private installation’s credential helper. [Installation and updates on macOS](whisperbuddy.en.md#install-on-apple-silicon).

The updater uses the same public key as 0.1.50. In a temporary installation it rejected a modified package and a version that differed from the signed version. It then installed the valid copy, which passed code signature verification. The `latest.json` file contains the signature for `WhisperBuddy.app.tar.gz`. Use `SHA256SUMS.txt` to verify the DMG.

```text
419504d9befa691d1ae204cfe4f034b1d6cb80abaf17ca3acec89938126e4807  WhisperBuddy_0.1.52_aarch64.dmg
```

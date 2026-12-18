# WhisperBuddy 0.1.50 · Public release validation

[Español](validacion-mac-0.1.50.md) · 2026-12-13 · macOS Apple Silicon

Revision `03e9566` passed 415 Rust tests. The default run skipped 27, including five multilingual checks and the signed update test that passed separately. The [interview PDF evaluation](pdf-retrieval.en.md) reports all first attempts, replays, regressions and Gemini response times. Local retrieval and end-to-end generation have separate criteria. The five-second target with citations remains unverified for the recommended model.

## Earlier evaluation of code answers

**Candidate `35482cf` has not passed validation.** Gemini testing was interrupted by usage limits. The thresholds are 24/30 overall and 15/18 for engineering. No full set cleared both.

On the last full unseen set, `74701b1` (product), 16/30 answers were correct with citations in under five seconds, including 7/18 engineering tasks. These figures describe an earlier build. We measured typed questions using `gemini-3.5-flash-lite`. Speech recognition, timing from the end of speech and comparisons with other products were outside the test.

## Changes and installation

This release includes the local changes from [0.1.49](validacion-mac-0.1.49.en.md). For JavaScript and TypeScript, individual excerpts can carry local reminders about array mutation, stable sorting, or rounding. The assistant separates code behavior from proposed changes and asks for a check using the inputs in the question. Local retrieval links related code and notes, with permission checks for each excerpt. Source numbers are clickable. Open the source to verify the claim.

Back up your data and quit the app before upgrading. For 0.1.48 and earlier, install the DMG once and refresh older repositories. The community build is ad hoc signed and not notarized. Future signed update packages are checked before installation. Custom-signed builds keep their own update process.

## Results

| Build and suite | Cases | Correct with citations | <5 s | Both | Median ms | p95 ms |
|---|---:|---:|---:|---:|---:|---:|
| `b8e55ea` · blind | 30 | 19 | 27 | **18** | 3474.5 | 5505 |
| `1f487b9` · blind (repeat) | 30 | 20 | 26 | **17** | 3506.5 | 5693 |
| `20bbc2d` · reserve | 30 | 15 | 27 | **15** | 3359.5 | 5563 |
| `2fdbf1e` · reserve (repeat) | 30 | 17 | 29 | **16** | 3626 | 4959 |
| `4bf552a` · fresh | 30 | 22 | 24 | **19** | 3879.5 | 7314 |
| `c20952e` · transfer | 30 | 21 | 29 | **20** | 3276.5 | 4761 |
| `fc37627` · general | 30 | 24 | 21 | **16** | 3867 | 6160 |
| `74701b1` · general (repeat) | 30 | 11 | 30 | **11** | 785 | 1462 |
| `74701b1` · product | 30 | 16 | 29 | **16** | 866 | 1512 |
| `3422348` · independent | 26 | 14 | 13 | **8** | 4738 | 7821 |
| `35482cf` · field | 1 | 0 | 0 | **0** | — | — |

In `3422348` (independent), 26 of 30 questions were submitted. Gemini returned HTTP 429 on 4. There were 14 correct answers with citations and 8 within the deadline. The remaining 4 were never submitted.

On candidate `35482cf` (`field`), the first submission returned HTTP 429 after a five-minute pause. The app retrieved six Git and two note passages in 15 ms. Gemini returned no answer. The remaining 29 questions were never submitted. This attempt counts as a failure and cannot establish the accuracy of this build.

Different suites use different projects. Each first run was unseen when it started. Repeated suites measure regression only. These rows cannot establish the effect of an individual prompt change. [Per-question measurements, linked lines and reasons in Spanish](../src-tauri/tests/fixtures/technical-recorded/gemini-0.1.50.csv).

### Last full unseen set · `74701b1`

| Group | Cases | Correct with citations | <5 s | Both | Median ms | p95 ms |
|---|---:|---:|---:|---:|---:|---:|
| Code behavior | 6 | 4 | 5 | **4** | 723 | 1108 |
| Policy comparison | 6 | 5 | 6 | **5** | 822 | 1084 |
| Engineering | 18 | 7 | 18 | **7** | 931.5 | 2476 |
| Project A | 10 | 5 | 10 | **5** | 704 | 1512 |
| Project B | 10 | 5 | 10 | **5** | 924 | 2476 |
| Project C | 10 | 6 | 9 | **6** | 903 | 1108 |
| English | 15 | 8 | 15 | **8** | 968 | 2476 |
| Spanish | 15 | 8 | 14 | **8** | 865 | 1512 |

Each breakdown describes the same 30 questions. Incorrect or insufficiently supported answers include `A01`, `A03`, `A05`, `A06`, `A07`, `B02`, `B03`, `B04`, `B05`, `B10`, `C02`, `C04`, `C06`, `C07`. All correct answers finished on time without truncation. The median local search was 15 ms and the median first token was 449 ms. That set recorded 1 provider retries and 0 truncated answers. The assistant linked 56 passages. A matching line alone does not establish a correct interpretation.

## How to reproduce

[Prepare the synthetic projects](../src-tauri/tests/fixtures/technical-qa/README.md). The code, notes, questions and rubric were frozen before each test. Attach only the Git repository and Markdown folder for one project to a new interview, authorize only these two sources for the cloud and send each question in order, manually at standard length. No microphone, previous meeting, brief or PDF was included. No real repository or personal note was sent for this test.

An independent AI reviewer received answers and cited lines without timing. It checked the result, language, exceptions, implementation and any relevant policy, allowing equivalent solutions. We checked cited line ranges against the frozen files. Each failure, missing citation or timeout counts as zero. Latency is measured from the start of the backend request, including retrieval, until completion. From `2fdbf1e` onward we also measured from pressing Send until the answer was observed in the local database, polling roughly every 40 ms. Both clocks must be under 5,000 ms when available. Tables use the latter clock when available. The model column records the requested model on service errors. The combined score excludes truncated answers even if the visible text was graded as correct. For structured answers the first token belongs to the provider response. Users see the answer after validation. The final paint is not timed. Service errors, including HTTP 429, score zero and have no completion latency. Network retries within a single submission count towards total latency. The p95 is the nearest rank. The sample is small, model outputs and network conditions vary, and repetitions are no longer unseen.

### Reducing reasoning

The `general` control used the same questions. Setting low thinking for every file query reduced median latency from 3,867 to 785 ms, while correct answers with citations fell from 24 to 11. The combined score fell from 16 to 11. We dropped that option for engineering proposals. Before the current candidate test, the best combined score on a full unseen set was 20/30 (`transfer`), including 10/18 engineering tasks.

Across builds, 131 of 207 first submissions were judged correct with citations, and 112 also met the deadline without truncation. For engineering the combined score was 49 of 127. There were 90 additional control repeats. Of the 189 first submissions without a service error or retry, 110 passed the combined check. Provider availability explains part of the gap. Other errors involved calculations, exceptions and attributing a documented rule to code. These results pool different builds for diagnosis and cannot estimate the latest build’s performance.

## Separate local retrieval test

On the same 170 known queries across four repositories, `4bf552a` found the target line in the first five results 138 times, against 134 for `50ac75c`. Difficult cases improved from 5/12 to 8/12. The meeting path with a current graph took 13.02 ms at the median and 19.02 ms at p95. The CLI returns five passages. This test does not measure manual expansion to eight or the quality of generated answers. Private source material is excluded.

On the three unseen `field` projects the separate local pilot recovered all 104 target lines for 30 questions in the top five, including 58 Git and 46 Markdown targets. The first three passages sufficed for 27 questions. Three required the fifth. The pilot repeats the lookup per expected reference to check its rank. This measures local retrieval only, independently of what Gemini receives or answers.

## Packaging and limitations

415 Rust tests passed and 27 were ignored. 189 frontend tests passed and one was skipped. The separate signed update round trip, native integrations, disk image integrity and package comparison passed. Local static analysis still reports 34 Clippy warnings. No Apple Developer subscription is required for this build. Verify calculations, concurrent updates and the precise scope of a rule before acting on an answer.

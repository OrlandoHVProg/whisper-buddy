# WhisperBuddy 0.1.49 · Local validation

[Español](validacion-mac-0.1.49.md) · 2026-12-13 · Apple Silicon · Public baseline [0.1.48](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.48)

This update improves source retrieval and reduces the wait for Gemini Live. Open-ended questions about behavior remain difficult. Before relying on an answer, open the cited passage and check the number, condition and approval status.

## Gemini in the installed app · `50ac75c`

**23 of 42 answers were correct, supported by evidence and complete in under five seconds.** Median completion time was 4.06 s. Of eight previously unseen questions, five passed the rubric and two also met the deadline. This text-based engineering test falls short of the eight-in-ten target. Check calculations, references and failure cases before implementing a proposal.

| Task | Correct | Under 5 s | Both | Median total |
| --- | ---: | ---: | ---: | ---: |
| Engineering solution | 15/28 | 24/28 | 12/28 | 4.36 s |
| Code behavior | 5/7 | 7/7 | 5/7 | 2.42 s |
| Code against notes | 6/7 | 7/7 | 6/7 | 2.92 s |
| Total | 26/42 | 38/42 | 23/42 | 4.06 s |

We graded the first response from `gemini-3.5-flash-lite` to each manual Spanish question in two text-only interviews at Standard length. Timing includes retrieval, network and generation through completion. Median local retrieval took 14 ms and the first token arrived after a median of 3.49 s. On B01–B12, median input dropped from 7,075 to 4,238 bytes and median completion from 5.31 to 3.92 s. Correct answers within the deadline rose from 5 to 10 on the same 12 questions. One trial per question cannot isolate the effect of individual changes.

| Set | Correct | Under 5 s | Both | Median total |
| --- | ---: | ---: | ---: | ---: |
| [Print shop B and C](../src-tauri/tests/fixtures/gemini-engineering.json) | 17/22 | 22/22 | 17/22 | 3.41 s |
| [Meeting rooms G11–G15 and G18](../src-tauri/tests/fixtures/gemini-code.json) | 2/6 | 6/6 | 2/6 | 4.32 s |
| [Meeting rooms T](../src-tauri/tests/fixtures/gemini-transfer.json) | 2/6 | 6/6 | 2/6 | 3.95 s |
| [Unseen questions N](../src-tauri/tests/fixtures/gemini-novel.json) | 5/8 | 4/8 | 2/8 | 4.79 s |

To reproduce the test, create the files in G for the first interview, then ask the six G questions listed above, followed by T and N. Use only the print shop files for B and C in a separate interview. The `2b85e35` section explains how to set up both sources. Keep the rubrics outside the linked folders. Only N was unseen in this build. We grouped answers by what the question required. For example, N06 was routed to code tracing and graded as engineering.

### Failure analysis

All 94 attached excerpts matched the original files and line ranges. They covered 122 of 128 target passages. Equivalent evidence can support a fact. B07 got the calculation right but referred to a missing second source. In T03, Gemini rechecked expiry without ensuring that deletion applied to the same version. In C04 it recommended five labels where only four would fit. A faithful excerpt does not establish that the model drew the right conclusion.

### Local retrieval and packaging

Across four repositories with no external provider, the expected line appeared in the first five citations for 135/170 queries, up from 133 on the same content with the previous engine. No previous hits were lost. The three groups scored 120/148, 10/10 and 5/12. In the last group, six questions had sufficient evidence for an answer. These twelve questions were already known. All 170 freshness and permission checks passed. In a separate test, indexing 10,000 notes took 3.64 s and the 95th percentile for search was 2.20 ms.

326 Rust and 188 frontend tests passed. The default runs excluded 21 optional Rust tests and one frontend test. Separate checks covered GitHub release lookup, a signed update on a copy and nine native integrations on each disk image. Clippy retained 34 warnings. The community disk image and update archive contained the same 24 entries with identical content and permissions. The disk image is ad hoc signed and unnotarized. The voice and UI measurements below come from earlier builds.

## Gemini with code and notes · `3dd64a5`

All [22 print shop controls](../src-tauri/tests/fixtures/gemini-engineering.json) finished in under five seconds. **17 met all criteria**, including 8/12 engineering solutions, 5/5 code behavior answers and 4/5 comparisons. Citations covered all 66 required passages. One solution prevented a false delivery confirmation but omitted the required review.

We scored the first complete answer from `gemini-3.5-flash-lite` to each written question in Spanish. We checked calculations, conclusions, citations and guarantees against fictional code and notes. Matching questions to sources revealed one B01–B12 run that used meeting files by mistake. We excluded it.

| Cases | Build | Correct | Correct under 5 s | Median total |
| --- | --- | ---: | ---: | ---: |
| B01–B12 | Initial | 8/12 | 5/12 | 5.31 s |
| B01–B12 | `2bd9182` | 8/12 | 8/12 | 2.57 s |
| B01–B12 | `efbed9e` | 9/12 | 8/12 | 3.61 s |
| B01–B12 | `c9c2279` | 9/12 | 9/12 | 3.77 s |
| B01–B12 | `3dd64a5` | 10/12 | 10/12 | 3.34 s |
| B01–B16 and C01–C06 | `c9c2279` | 14/22 | 13/22 | 3.62 s |
| B01–B16 and C01–C06 | `3dd64a5` | 17/22 | 17/22 | 3.26 s |
| [G11–G15 and G18](../src-tauri/tests/fixtures/gemini-code.json) | `2b85e35` | 1/6 | 0/6 | 8.39 s |
| G11–G15 and G18 | `3dd64a5` | 2/6 | 1/6 | 3.86 s |
| [T01–T06](../src-tauri/tests/fixtures/gemini-transfer.json) | `3dd64a5` | 2/6 | 2/6 | 3.67 s |

The 22 controls include B01–B12. All six new T questions on meetings finished in time. Only two passed. In T03, a draft could still change between checking expiry and deleting it. The small sample and repeated use of known cases limit generalization. One run per question cannot guarantee latency.

## Gemini with code and notes · `2b85e35`

In the installed app, `gemini-3.5-flash-lite` answered twenty written questions in Spanish. The interview had access only to eight synthetic TypeScript files and six synthetic Markdown notes. Criteria were fixed before testing. The first attempt was graded on the answer, explanation, citations and, for designs, handling of failures. Times run from manual submission to the complete answer. Audio and Auto-Answer were outside this test.

To reproduce the test, use the [synthetic data set](../src-tauri/tests/fixtures/gemini-code.json). Write the paths and contents from `files` into an empty folder and commit the eight files under `repo` in Git. Link only `repo` as a repository and `notes` as a Markdown folder in an interview with no other sources. Grant Gemini access to these two fixtures. Keep the JSON with the grading criteria outside both folders. Submit each `question` in order with standard length. Compare the first answer with `expected` and check each passage in `sources`. A correct conclusion with faulty reasoning or unsupported guarantees counts as a failure.

| Question type | Correct with evidence | Correct within 5 s | Median total |
| --- | ---: | ---: | ---: |
| Code behavior | 8/8 | 7/8 | 3.76 s |
| Code versus decisions and proposals | 6/6 | 4/6 | 4.43 s |
| Engineering solutions | 1/6 | 0/6 | 8.39 s |
| Total | 15/20 | 11/20 | 4.84 s |

On the original thirteen questions, the score rose from 8 to 11 between `b91d6ac` and this version. Median latency rose from 1.20 to 3.77 s. The seventeen shared with `fa9b49d` went from 10 to 13 correct. Two of three held-out questions passed and none finished within five seconds. Across all twenty, median retrieval was 13 ms and median time to first token was 4.51 s. No answers were truncated. Retrieval, instructions and reasoning budgets all changed. One run per question cannot isolate their effects.

All 88 citation markers resolved to stored excerpts. The app retrieved all 49 required passages in this small example. Gemini distinguished the seven-minute buffer in code, the ten minutes approved and the twelve under consideration. It proposed locking the room across the availability check and insertion. Its deduplication design missed recovery after a failed delivery. It also confused a snapshot with monthly savings and treated some code as proof of approval. Check assumptions and test boundary cases. This set fell short of the target of eight correct answers out of ten within five seconds.

A separate `gemini-3.8-flash` control that named the symbols gave the correct buffer in 15.55 s on `f638470`. A concurrency question hit the 45 s timeout twice. On `2b85e35`, a deduplication question took 33.30 s. The proposed atomic operation could lose a notification if the app stopped before displaying it. This sample is too small to rank models.

Retrieval tests without sending code to Gemini kept 75 of 88 target citations in the top five. On 60 open questions, general search provided sufficient context in 36 and placed the exact target in the top five in 29. All four parallel open-question pilots missed their coverage target. Optimized p95 was 15.81 ms across those 60 parallel queries. Some debug batches exceeded 100 ms. Indexing 10,000 notes took 3.02 s, with a p95 of 1.99 ms over 100 queries.

310 Rust tests passed. The standard run skipped 21 tests. The signed update on a copy and public release lookup were checked separately. Clippy kept 34 test warnings. Each DMG passed nine native checks. Distribution assets exclude the private build for this Mac.

## Parallel meeting search · `b91d6ac`

The [retrieval test](validation.en.md) used three project notes and one repository. It ran the app’s two search workers with a shared 400 ms deadline and merged the results into five citations. Questions were passed directly to search, without transcription or model calls.

After edits to the notes, the single-search pilot dropped from 11 to 10 target references out of 12. Parallel search recovered the PDF permission but lost the named function and the passage about the schema version. With these changes, parallel search improved from **9 to 11 out of 12**. It now preserves an explicit function name at the end of a long question and recognizes filenames in inline Markdown code. The reply shortcut appeared in the interface guide instead of the expected README. The single-search pilot stayed at 10 of 12. Both paths retrieved all 43 synthetic targets and respected the 15 exclusions across the two sets.

The 60 behavior questions retained their 36 cases with sufficient evidence. The 88 known controls retained 75 target line matches. All 299 regular Rust tests passed, with 21 omitted by default. The native pilot, the mixed Ollama check, the 10,000-note benchmark and the signed updater test were run separately.

## Code behavior and API citations · `0bf1aea`

In the final set of **ten unseen Spanish questions**, five returned enough evidence to answer, up from one. Three returned the target line, up from zero. The development questions were scored separately.

| Questions | Target line in top five, before → after | Sufficient evidence, before → after |
| --- | ---: | ---: |
| Ten unseen questions about the plist and url libraries | 0 → 3 | 1 → 5 |
| Fifty known questions about WhisperBuddy, serde_json, plist and url | 11 → 26 | 19 → 31 |
| Separate set of 88 known controls | 64 → 75 | Unscored |
| Of those 88, the 30 Spanish questions from the previous round | 13 → 25 | Unscored |

Both binaries searched the same files. The baseline was the local build described in the next section. Questions and lines were fixed before testing. Alternative evidence counted only when the passage justified the answer. The unseen cases recovered a key iterator and date formatting, among others. XML indentation and URL scheme normalization were supported by other lines. Searches with and without Graphify returned the same results. All checked citations were current, and cloud searches without consent returned no passages.

In the ten-question WhisperBuddy subset of the 60 cases, sufficient evidence fell from three to two. The gains were concentrated in the two external libraries plist and url. The 88 controls lost the expected lines for download checksum failure, library search delay and local passphrase confirmation. Three previously sufficient explanations were lost in the other 60 questions. In the preceding ten-question holdout the first comparison improved sufficient evidence from three to four. After tuning on those cases it reached five. Those cases are counted once.

These results measure **retrieval**. A correct answer from a model requires separate evaluation. An isolated local test supplied Gemma 3 4B with five references for each of ten known questions. All ten included the expected line. Three answers were complete, one partial and four incorrect, with two abstentions. Only one complete answer included correct numbered citations. Median time was 1.84 s. This test used a short instruction outside the app. Check the cited condition before relying on an explanation.

With an optimized build, three project notes and the repository, 11/12 references were retrieved and all four exclusions held. The reply shortcut appeared in the interface guide instead of the expected README. The 95th percentile was 16.09 ms. Three simultaneous runs with independent indexes measured 15.97, 16.42 and 16.14 ms. Machine load can vary. All 43 synthetic source queries retrieved the target and all 11 exclusions held. Indexing 10,000 notes took 3.51 s with a 2.24 ms p95 over 100 searches. In the native mixed-source test, Ollama cited the note’s 37 days and the working tree’s three attempts in 6.71 s during compilation.

297 Rust and 176 frontend tests passed. The regular suites skipped 21 and one respectively. Chromium passed 107 checks using a simulated Tauri bridge. Both disk images, nine native checks per image, ONNX and the signed update on a temporary app were verified. GitHub still offered 0.1.48. Updating from a later public release and restarting on another Mac remain untested.

## Spanish retrieval and updates · `fd88221`

Of the ten unseen questions in that comparison, **four returned enough evidence to answer**, up from three in the baseline. The code now recognizes executable operations, adjacent asynchronous calls and questions about types, collections and limits. It still misses decisive conditions in natural-language questions.

Both builds searched the same files for each project. We fixed the question, file and line before measuring. An exact match requires that line in the first five passages. The sufficient evidence score also accepts an explicit explanation in another citation. These tests did not generate model answers. Searches without permission to send passages to the cloud returned none for that destination.

| Spanish questions | Exact line, previous → current | Sufficient evidence, previous → current |
| --- | ---: | ---: |
| WhisperBuddy, five unseen | 2 → 2 | 3 → 3 |
| serde_json 1.0.157, five unseen | 0 → 1 | 0 → 1 |
| WhisperBuddy, ten used in tuning | 1 → 5 | 2 → 5 |
| serde_json 1.0.157, ten used in tuning | 1 → 5 | 2 → 7 |

The gain on unseen questions came from a single query in the second project. In a separate comparison the 58 known questions improved from 45 to 50 exact hits. The ten questions that were unseen in `ceab934` went from 4 to 9, including 2 to 7 of the eight in Spanish. We used these questions during tuning. The historical results below identify each build tested.

The frontend passed 176 tests with one skipped. Rust passed 288 tests with 21 optional cases excluded from the standard run. Chromium checks exercised the library, WhisperDev attribution, Settings and the update flow in English and Spanish using a simulated Tauri bridge. The native GitHub request detected the public tag `v0.1.48`. In the [updater rehearsal](DEVELOPMENT.en.md#prepare-community-updates), the actual plugin downloaded a signed archive from a local server, rejected altered bytes and a mismatched version, then replaced a temporary app with the valid build. Downloading a later published version and relaunching on a second Mac remain untested.

The test build retained 11/12 references across project notes and the repository, 43/43 on synthetic sources and all exclusions. Indexing 10,000 notes took 4.81 s with a 95th percentile of 9.97 ms per query. Ollama retrieved and cited the right note and code in 11.55 s during compilation. Both DMGs passed verification, ONNX loaded and nine native checks passed on each image. The private installation opened with the existing history and permissions. The attribution link opened WhisperDev’s website.

## Retrieval in `ceab934`

The search now considers SQL filters and conditions in adjacent passages. The index loads text after ranking authorized candidates. Permissions and exclusions still apply.

| Target line among the first five citations | Previous | Current |
| --- | ---: | ---: |
| Three sets used during development | 33/38 | 33/38 |
| Ten previously blind questions, now known | 5/10 | 8/10 |
| Ten unseen questions on other modules | 3/10 | 4/10 |
| Of those, in Spanish | 2/8 | 2/8 |
| Of those, in English | 1/2 | 2/2 |

For the last set we froze the questions and target lines before comparing both builds on the same tree. The one additional match was in English. Counting explicit documentation as well, the retrieved passages contained enough evidence for five questions, up from four. Two results lost partial clues. FTS5 and Graphify returned the same citations. This measured retrieval on a single repository without generating answers.

With three project notes and the repository, 7/12 references ranked first and 11/12 ranked in the first five. All four exclusions held. The optimized build recorded 95th percentiles of 17.54 and 42.50 ms in individual runs. Three simultaneous pilots with independent indexes took 84.45, 183.64 and 308.08 ms. Two failed the 100 ms target while preserving the same hits. Synthetic Git and Markdown data yielded 40/43 first hits, 43/43 in the first five and 11/11 exclusions. Indexing 10,000 notes took 6.82 s and the 95th percentile across 100 searches was 10.07 ms.

In a local Ollama test, Gemma 3 4B cited 37 days from a fictional note and three attempts from the working tree, while the latest commit specified two. The response took 4.49 s. The same search without cloud permission returned no passages for Gemini.

## Earlier retrieval check · `d3155bb`

The updated search looks for conditions, limits and fallback paths. It found 17/18 lines on familiar questions, 9/12 on exploratory questions and 7/8 on the other modules. All three sets were available during development. On synthetic Git and Markdown data, 40/43 targets ranked first, 43/43 appeared in the first five and all 11 exclusions held.

A separate blind comparison fixed ten questions and their target lines before scoring. The previous 0.1.49 build and this candidate searched the same checkout. Both found 5/10 targets among the first five. First place improved from 2/10 to 3/10 and the first three from 3/10 to 5/10. The candidate gained the focus rule for the floating window and lost the rule excluding legacy reviews from confirmed decisions. English went from 3/5 to 4/5 and Spanish from 2/5 to 1/5. This measures retrieval only. The graph did not change the counts.

On three project notes and the repository, both builds returned 11/12 references, seven in first place, and respected all four exclusions. The candidate exceeded the 100 ms p95 target twice during tuning. After limiting descriptive searches to 128 candidates per source type and simplifying prefix comparisons, repeat measurements were 84.73 and 86.96 ms. The previous build took 73.71 ms on the paired run. Indexing 10,000 synthetic notes took 4.64 s and p95 was 3.52 ms over 100 queries.

In an end-to-end Ollama test, Gemma 3 4B retrieved 37 days from a synthetic note and three attempts from the local checkout, even though the last commit specified two. It cited both sources in 4.48 s. Both citations were verified and the cloud lookup returned no passages.

A check after editing the notes preserved 11/12 hits and all four exclusions. With other processes active, both builds exceeded the 100 ms target. The previous build took 151.08 ms and the candidate took 122.37 ms. A repeat measured 80.09 and 90.88 ms respectively. Performance under load remains variable.

## Earlier retrieval measurements

These measurements used temporary local indexes without sending questions to a model. A hit means that the expected passage or target line of code appeared among the first five citations, unless specified otherwise.

| Test | 0.1.48 | 0.1.49 (first pass) |
| --- | ---: | ---: |
| Synthetic Markdown and Git, first result | 39/43 | 41/43 |
| Same set, first five | 43/43 | 43/43 |
| Correct exclusions | 11/11 | 11/11 |
| Three project notes and the repository | 11/12 | 11/12 |
| Code, 18 familiar questions | 8/18 | 17/18 |
| Behavior, 12 exploratory questions | 0/12 | 2/12 |
| Eight other modules, independent questions | 2/8 | 4/8 |

The 18 familiar questions include five with identifiers, five implementation descriptions and eight open-ended questions. The candidate found 5, 5 and 7 target lines respectively. It returned a test for per-session PDF permission in the remaining case. The 12 exploratory questions informed the vocabulary changes. The right file appeared in eight cases, with sufficient evidence in two and partial evidence in three. The separate eight-case set gained three lines and lost one about validating follow-ups. First place remained at 1/8. The current graph and FTS5 produced the same hit counts. These samples cover one project and cannot establish the accuracy of generated answers.

The project notes exposed a regression for an uppercase constant. Prioritizing named declarations restored eight first-place results and all four exclusion checks passed. Behavior searches can cost more. On the exploratory set under concurrent load, the median of per-case FTS5 medians rose from 62 to 98 ms. The application's search budget remains 400 ms.

After the notes changed, a second run found 10 of the 12 target references on the previous version and 11 on the candidate. Both ranked seven first and passed all four exclusions. The remaining target was the **Reply** shortcut in the English README. Direct keyboard shortcut queries now favor lines that include both the action and the keys. The [interface guide](interface.en.md) with **⌘↩** ranked first. The score remains 11/12 because the reference called for the README. A separate check with six English and Spanish phrasings improved from four to six results with the keys in the top five. These questions were used during tuning.

In two Ollama runs using Gemma 3 4B on the saved transcript of the 50-minute bilingual script, all ten answers in each run met the content and citation checks within five seconds. The medians of 678 and 657 ms were timed from the transcribed question, before the shortcut adjustment.

In the [local pilot](validation.en.md), Ollama with Gemma 3 4B found the 37 days in a synthetic note and the three attempts configured in the working tree, despite two in the last commit. Both citations opened and the cloud search returned zero passages. A cold request took 6.76 s. On one run with 10,000 notes, indexing took 5.68 s and the 95th percentile of 100 searches was 5.24 ms. Another run under load took 19.36 s and 30.77 ms.

## Ten distinct questions with Auto-Answer

Five interviews used the same two synthetic tracks played at normal speed with Parakeet Ultra Auto. Each contained ten local statements and ten remote questions in English and Spanish, including pauses, corrections and negations. There were no attachments, notes, repositories, prior sessions or WAV recording. Only Live received audio. Flash received text. The review checked each answer against the cited turn.

| Build and provider | Fact and supporting citation | Median from request | Under 5 s from request | Median from turn end | Under 5 s from end |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous 0.1.49 · Live | 9/10 | 3.99 s | 9/10 | 6.14 s | 0/10 |
| `d3155bb` · Live | 10/10 | 3.91 s | 9/10 | 5.28 s | 3/10 |
| `d3155bb` · Flash | 7/10 | 2.31 s | 5/10 | 4.45 s | 4/10 |
| `ceab934` · Flash | 10/10 | 0.51 s | 10/10 | 1.85 s | 10/10 |
| `ceab934` · Live | 10/10 | 2.05 s | 10/10 | 3.36 s | 9/10 |

Request time ends when the full answer is available. The second clock estimates the delay between the end timestamp of the transcribed turn and the saved answer. It includes speech finalization and the Auto-Answer grace period. It does not measure screen rendering. Medians include only answers with the fact and its supporting citation. The score counts supported facts with citations to the relevant turns out of all ten questions.

The earlier build missed the question starting with “Wait a second”. In `d3155bb`, Live identified the corrected limit of twelve users. Median delay before the request fell from 2.17 to 1.37 s. The last response distinguished the approved 30 days from the unapproved proposal of 90 days and cited each separately. It was the slowest Live answer at 6.73 s from turn end. Live answered the first English question in Spanish. Speech recognition also confused “se encarga” with “se carga” but the answer identified the right person. Flash left three questions unanswered and labeled two factual answers as proposals. The table counts those two because the facts and citations were verified. On the final question it retrieved both citations and flagged the agreement for human review.

In `ceab934`, Flash selected turns and the app displayed the original words with citations. The correction from eight to twelve users appeared inside the quote in the speaker’s language. The 30-day agreement was marked for review and the 90 days remained an unapproved proposal. Live gave a short answer and retained both references in the final question. Both modes reached the target of eight supported answers in under five seconds from turn end on this script. These synthetic voices do not test spontaneous speech, long explanations or open-ended questions about code.

On an accelerated replay of both tracks of the 50-minute script, starting Parakeet decoding earlier preserved the same 34 confirmed turns, boundaries, channels and texts. Both runs had 30 errors over 396 words.

## Earlier Gemini measurements

Two synthetic bilingual tracks played at normal speed during an interview without attachments, linked sources or a previous meeting. The question concerned an approved 30-day policy and a pending proposal for 90 days. Repeating the question increased the turn count. These samples measure completed answers. A trial with ten distinct questions and spontaneous speech is still pending.

| Provider and input | Total time | Audio frames sent |
| --- | ---: | ---: |
| Flash | 0.756 s | 0 |
| Live with voice, three attempts | 5.069 / 3.872 / 3.704 s | 23 each |
| Live during digital silence | 2.545 s | 0 |
| Live while paused | 3.298 s | 0 |

A 0.1.48 control took 15.49 s with voice and 10.76 s while paused. Delivering at the end of generation before trimming silence took 5.63 and 3.41 s. The default Live model uses the [generationComplete event](https://aistudio.google.com/api-reference/live#BidiGenerateContentServerContent). Token totals may be absent when they arrive later. Client counters remain independent. Trimming silence at the edges may save no bytes during continuous speech.

All three voice answers retained the agreement and the rejection. Two mentioned 90 days without citing the turn containing that number. The third omitted the proposed number. A subsequent duration warning was tested with digits and words in both languages. It leaves the citations intact. **Compare** also flags uncited groups. Open the references before acting. Two citations alone cannot establish that a conclusion is correct.

## Scope and distribution

The initial Gemini and Ollama measurements used validation build `059de98`, before adding the duration warning, correcting the input byte count and completing work on the index. The earlier 50-minute call is documented in [0.1.48](validacion-mac-0.1.48.en.md). History and permissions were compared against a backup made with the app closed.

The frontend passed 176 tests with one skipped. Rust passed 280 tests on `ceab934` with 19 optional tests excluded from the default run. Separate checks covered retrieval, permissions, scale, history, migration and Ollama. All 97 Chrome cases using a simulated Tauri bridge passed, along with native PDF, Vision and calendar tests and six offline packaging checks. Clippy reports the same 34 warnings as the baseline. The npm audit found no known vulnerabilities in the installed dependencies.

The first refresh of an old index can use significant CPU and delay other index writes. Bulk migrations stage metadata, validate each reference and rebuild FTS5 in a transaction per repository. Updating 2,048 synthetic passages took 533 ms individually and 23 ms in a batch. A partially migrated copy of five repositories refreshed in 77.51 s and the repeat took 239 ms. Each pass included an integrity check. Back up the application data before upgrading.

The [community distribution](DEVELOPMENT.en.md#package-for-apple-silicon) uses source and an ad hoc signed DMG. Checks covered signatures, resource manifests, image integrity and loading ONNX. The private local build stays separate. Developer ID and Apple notarization are outside the scope of this distribution. Nothing was submitted to Apple. The published download remains 0.1.48.

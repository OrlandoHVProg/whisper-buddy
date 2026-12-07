# WhisperBuddy 0.1.42 on Apple Silicon macOS

[Español](validacion-mac-0.1.42.md)

Tested on 2026-12-02. The [0.1.41 report](validacion-mac-0.1.41.en.md) documents the 50-minute pilot with the signed DMG and two native virtual inputs, separate from the Google Meet runs. In the final pilot, the app kept all 34 turns and gave nine useful automatic answers with citations in five seconds or less. The spoken Slack question transcribed as a statement. A manual query retrieved the restriction in 711 ms.

## Summary regression

On 0.1.41, the same meeting had the 30-day agreement and the 90-day proposal in SQLite. Both the Ollama draft and the local extraction missed those points. The draft's references were valid and pointed to other turns.

The fix checks the draft for missing explicit statements in Spanish or English when generation finishes. It retrieves each missing statement with its citation and flags it for review. It honors documented replacements and human reviews. It excludes questions and statements of uncertainty.

With the same 34 turns, both modes included the 30-day agreement under **Agreements** with a citation to 03:10 and the 90-day proposal under **Pending proposals** with a citation to 22:55. Both were flagged for review. Ollama saved the draft in 9.58 s with seven valid citations. Local extraction took 892 ms and saved nine valid citations. The test opened both retention citations from the interface, restored the Ollama draft, and exported it in 36 ms after confirming the destination. The Markdown matches the restored draft byte for byte. After reopening the meeting, **Summary** displayed the same content in 475 ms and all 34 turn IDs were preserved.

## Indexing during capture

The 0.1.41 app linked a folder with 12,500 fictitious notes during a 64-second recording from two native virtual inputs. From the first observed write to index completion took 15.79 s, polling every 100 ms. Each track saved one turn before indexing, two during indexing, and three afterward. The median from end of speech to persistence was 1.393 s and the maximum was 1.493 s. SQLite recorded zero gaps. A query retrieved 37 days and opened the exact file and line range.

## Whisper Turbo in the installed app

The fixed-Spanish part of the vocabulary comparison played through both virtual inputs on 0.1.42. The meeting had one fictitious note with the spelling `Vektaro`. The app saved all six turns from the two 23-second WAV files, three per track, with no gaps. All three uses of the name became `Vektaro`, two on the microphone and one on remote audio. Both uses of “vector” kept the original word. The median from end of speech to persistence was 2.584 s and the maximum was 3.309 s. The test used local Ollama with Auto-Answer disabled, so no content went to a remote provider. [Vocabulary comparison](validacion-mac-0.1.41.en.md#project-vocabulary-in-whisper-turbo).

## Final test suite

| Environment | Result |
|---|---|
| TypeScript and Vitest | Build passed. 100 tests passed and 1 was skipped. |
| Rust on Apple Silicon | 188 passed in 5.07 s. The 17 opt-in tests were outside the base suite. |
| Live Ollama with saved transcript | The Rust harness repeated the ten queries with Gemma 3 4B. All ten gave the right fact with a citation in 621–756 ms from submission. |
| Chromium with a simulated Tauri bridge | The five suites recorded 89 passes, including the 50-minute flow with a virtual clock, permission states, summary, and citations. The main flow took 68.81 s. |
| Native harness with fictitious inputs | PDFKit text in 37.6 ms, Vision for a scanned PDF in 358.1 ms, image OCR in 91.0 ms, and EventKit event serialization in 48.2 ms. |
| Docker Desktop and Chromium | 11 cases passed, including authentication, persistence after recreating the service, backup in 191 ms, and restoration in 2.79 s. |
| Signed installation | The arm64 DMG retained the signature requirement and the credential helper byte for byte. The installed app opened with SQLite schema 12 and reported integrity `ok`. Counts of meetings, turns, gaps, documents, answers, and drafts matched the earlier backup. |

SHA-256 of the validated DMG: `52a553046a83b0e493dd9636894c480dc990d31fb6afb29017e00ad3fe33026b`.

## Calendar

The 0.1.40 test selected a real event with the owner's permission and opened setup. The installed 0.1.42 kept the permission and showed the date groups in 502 ms. The native harness separately serialized a fictitious event without saving it. The simulated bridge passed authorization and selection. In this account, **New Calendar** and the ICS importer offered only synchronized destinations. The test stopped before import. To repeat with a store containing only fictitious events, use a local macOS account or a VM with no synchronized calendars. [0.1.40 package test](validacion-mac-0.1.40.en.md) · [Calendar walkthrough](integrations.en.md#calendar-in-an-isolated-account) · [Local macOS calendars](https://support.apple.com/guide/calendar/add-calendars-and-calendar-accounts-icl4308d6701/mac).

## Window capture

In the installed 0.1.42 app, the test opened and canceled the ScreenCaptureKit picker without creating an attachment. The native harness captured its own red window using the production function. It returned a 500 × 312 px PNG in 122.9 ms and verified the color. A second run sent the PNG to Vision and read “WhisperBuddy test window • 30 days” in 377.7 ms of OCR. The simulated bridge checked previewing, attaching, discarding, reopening, and following an OCR citation. With an external window, the picker returned the filter and macOS denied the image. [Reproduction and fix in 0.1.43](validacion-mac-0.1.43.en.md).

## Reproduce the tests

1. Replay the [fictitious call](call-fixture.en.md) in the signed app and check for both tracks, 34 turns, and retention references. If the fictitious session is already saved, reopen it from the library.
2. Select Ollama with `gemma3:4b` and generate the summary. Repeat with **Local · no model**. Check the 30 days in **Agreements** and the 90 days in **Pending proposals**. Follow both links to the original turns and verify that both items are flagged for review.
3. Restore the previous revision, export to Markdown, and reopen the session. Check that the citations are intact and SQLite retains the same IDs.
4. Run the [automated suites](validation.en.md#build-and-run-local-tests). In Rust, `cargo test --locked --lib whisperbuddy::summary::` includes the regression for a provider that returns valid JSON while omitting agreements, requirements, and proposals.

## Field check

The controlled pilot and [test with annotated human speech](validacion-mac-0.1.41.en.md#bilingual-audio-with-a-human-reference) cover two tracks, noise, language changes, citations, and timings. A spontaneous bilingual Meet call lets two authorized participants verify numbers and negatives and assess whether sources improve technical proposals.

Mark a segment in advance that includes a negative, a number, and project terms. Compare the confirmed text with both voices and compare a technical query with and without an authorized source. If you use your usual Bluetooth headphones, switch output once during the test and verify that remote audio returns while the microphone keeps saving. Only the Mac speakers, the external display, and virtual routes were available for this review.

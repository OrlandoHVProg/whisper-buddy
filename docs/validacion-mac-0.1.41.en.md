# WhisperBuddy 0.1.41 on Apple Silicon macOS

[Español](validacion-mac-0.1.41.md)

Follow-up to the [0.1.40 validation](validacion-mac-0.1.40.en.md). Browser cases with a simulated bridge and tests against live services are recorded separately.

## Local answers

Gemma 3 4B, served by Ollama on this Mac, passed all ten queries with correct content and citations across five runs of the 50-minute corpus. The last 0.1.40 run failed all ten. The 0.1.41 answer near the end preserves the 30-day decision and cites the turn proposing 90 days. Source selection took 624–797 ms with the model loaded. Targeted tests cited a fictitious note and a Git repository in 757–827 ms. In a generative test about whether to combine nine pipelines, the model proposed parallel checks, isolation where needed, and a way to test a failed check, in 2.66 s. [Per-question results and reproduction](validacion-ollama-0.1.41.en.md).

The app validates the identifiers and assembles the answer from the original passages. It marks an edited summary as reviewed when used as a source. When loading history, it reevaluates any inferred decision based on a statement that denies approval or leaves it in doubt. Explicit user reviews still take precedence. When Auto-Answer receives a question with an explicit correction, Ollama looks for the fact requested in the corrected question and the interface preserves the complete turn.

### Technical follow-up on concurrent inserts

When a retrieved source specifies the mechanism, local guidance preserves `INSERT … ON CONFLICT … DO NOTHING RETURNING …` with its citation. Under the default `READ COMMITTED` isolation level, the winning insert returns one row and the conflicting insert returns zero. With stricter isolation, retry the whole transaction if the database returns `40001`. The second pass reproduced the follow-up “¿Y cómo lo implementaríamos?” and fixed recognition of that opening when replying from a turn. The guidance retrieves the current version of the cited turn to follow up on concurrency. A query about the engine version and a question about signing in with SSO keep their usual paths.

Local PostgreSQL 17.10 confirmed 20 pairs of concurrent inserts against a unique key. Each pair left one row and the conflicting operation returned zero rows. The longest pair took 28.6 ms, including the final read. Rolling back the first transaction let the second insert its row. Repeating the race under `REPEATABLE READ` and `SERIALIZABLE` produced `40001`. [PostgreSQL reference](https://www.postgresql.org/docs/17/sql-insert.html).

## Google Meet comparison

In the first run, on 0.1.40, two test accounts joined a private Meet call in Chrome 157.0.8103.79 on macOS 26.6.2. One fictitious WAV fed the local microphone. The second client's virtual microphone sent the other file through Meet and the host captured it from the audio output. Both cameras and the host's Meet microphone were muted. Timings align to the start of the WAV files after subtracting the setup period.

The first run confirmed all 34 expected turns with no extras. Strict word error rate was 5.21% in Spanish and 8.33% in English. From end of speech to SQLite, the median was 1.476 s and the p95 was 1.621 s. Gemini Flash-Lite supplied nine useful answers with citations, five in five seconds or less end to end. The final answer took 4.87 s and cited the agreement at 03:00, confirmation at 03:13, proposal at 22:45, and deferral at 23:00.

| Comparison case | Result |
|---|---|
| Provider error | The fictitious session deliberately selected a nonexistent Gemini model. Google returned HTTP 404 in 195 ms. The app offered a retry and continued saving turns from both tracks. After restoring Flash-Lite, a manual query returned 27 issues, citing the remote turn in the interval, in 784 ms. |
| Output switch | At 30:28, the test selected a virtual input delivering silence. The microphone turn at 30:32 persisted. The Meet output was restored at 30:55 and the app captured the remote turn at 31:00. PCM remained continuous and the database logged no gap. |
| Spoken question saved as a statement | The saved 14:01 turn read “Podemos activar la integración de Slack.” Auto-Answer skipped the statement. A manual query on that exact line through 0.1.41's Ollama path cited the condition at 12:59 requiring Security approval, in 628 ms. |

The 0.1.41 Ollama path also scored **10 out of 10** in **628–779 ms** using the 34 turns saved in the first Meet call and each query's exact text. Replaying the compound question received by Auto-Answer also passed all ten cases. The correction about export format returned CSV with the citation at 01:34 in 770 ms. This measurement starts with retrieval from the saved transcript and ends with validated text.

## Second live 50-minute call on 0.1.41

The installed app replayed the same WAV files at normal speed with Gemma 3 4B and Auto-Answer. The table measures from end of speech to persistence of an answer with the expected content and citations. The first two measurement columns are Meet runs. The last uses two native virtual inputs.

The app confirmed all 34 expected turns, 14 microphone and 20 remote, with no extras. Strict word error rate was 5.21% in Spanish and 9.31% in English. From end of speech to SQLite, p50 was 1.515 s and p95 was 1.669 s. The pause split the recording into two parts per track. All four 16 kHz mono WAV files were retained.

| Case | Cited fact | 0.1.40, Meet with Flash-Lite | 0.1.41, Meet with Ollama | Final 0.1.41, virtual inputs with Ollama |
|---|---|---:|---:|---:|
| Invoice | ABC74, 04:17 | 7.83 s | 5.30 s | 3.58 s |
| Owner | Camilla, 06:48 | 7.96 s | 3.24 s | 3.24 s |
| Budget | 58 euros, 10:02 | 3.14 s | 3.09 s | 3.09 s |
| Slack permission | Security approval, 12:59 | No automatic request | Manual query in 666 ms | Manual query in 711 ms |
| Export format after correction | CSV, 01:34 | 3.18 s | 3.27 s | 3.37 s |
| Sending invoice by email | Do not forward, 04:17 | 3.28 s | 3.23 s | 3.27 s |
| Audit | 27 issues, 24:55 | 9.07 s | 3.20 s | 3.22 s |
| Retries | Six, 25:20 | 8.76 s | 3.16 s | 3.58 s |
| Checklist date | December 4, 2026, 06:48 | 3.26 s | 5.28 s | 3.77 s |
| Retention | 30 days confirmed and 90 days proposed, 03:00 and 22:45 | 4.87 s | 3.42 s | 3.64 s |

The Ollama run produced nine useful automatic answers. Seven arrived in five seconds or less against an initial goal of eight. The spoken Slack question transcribed as a statement. A manual query with the exact text opened the citation for the restriction. Auto-Answer saved one answer for the corrected export question. During the call, the budget changed from a draft of 42 euros to a final turn superseding 42 and approving 58. The app saved one turn.

Answering the date question started another Ollama process after capture resumed. The app warmed up with the server's default context size, then requested 8,192 tokens for the query. In two controlled comparisons, the earlier setting warmed 131,072 tokens and replaced the process on the first question. Warming with 8,192 tokens kept the process in both runs. The full query with the same citation fell from 2.27 s to 0.57 s. The A/B test starts at submission. The Meet columns show timings from before the adjustment.

With the final app bundle, the four audio clips for the invoice and the date played for 65 s through two native virtual inputs. The app warmed Gemma with 8,192 tokens from an unloaded state and kept the same process through pause and resume. Both answers were saved with citations. The invoice took 3.10 s end to end and 897 ms from submission. The date took 3.16 s end to end and 813 ms from submission. The app saved all four expected turns and one pause gap per track. This rerun measures only the two cases that exceeded five seconds in Meet.

## Full pilot with the final package

The 50 minutes played again at 1× using the final DMG and two native virtual Mac inputs. **Nine out of ten** questions received useful automatic answers with citations in five seconds or less. Median latency was 3.369 s and p95 was 3.768 s from end of speech to saving the answer. The final query cited the 30-day agreement, its ratification, and the 90-day proposal in 3.635 s. The Slack question again transcribed as a statement. A manual query on the exact line cited Security approval in 711 ms.

The app saved 34 out of 34 turns with distinct IDs, 14 microphone and 20 remote, with no extras. From end of speech to SQLite, the median was 1.485 s and p95 was 1.635 s. Strict word error rate was 5.73% in Spanish and 9.80% in English. The meeting reopened in 601 ms with the same turns, gaps, and citations. SQLite returned `ok`.

The same Gemma process kept its 8,192-token context after the outage and pause. The local failure returned HTTP 404 in 27 ms and left **Retry** available. After restoring the model, the recovery query cited 27 issues in 1.042 s. The remote source switch kept the microphone recording. A separate pause created two gaps of 7.849 s and 7.851 s. A turn about which decisions remained open stayed unclassified after capture.

Ollama saved the summary in 11.11 s with four citations, but missed the 30-day agreement and the 90-day proposal. Local extraction also missed both. We kept the same session for [validation of the fix](validacion-mac-0.1.42.en.md).

| Check in the second Meet call | Result |
|---|---|
| Answer service | With a nonexistent local model, Ollama returned HTTP 404 in 7 ms and **Retry** appeared. The app saved two turns during the failure. Once the model was restored, the spoken audit question cited only the relevant turn and gave the correct count. |
| Sources and pause | The remote source changed for 27.02 s without pausing. The microphone kept transcribing and remote audio returned. A separate pause during scripted silence opened and closed two gaps of 7.12 s and 7.13 s on the original clock. |
| Citation from Assistant | Opening the citation for six attempts focused the exact turn. The return action focused the same answer. |
| Reopening and Markdown | The meeting reopened in 991 ms with all 34 turns and the same retention citations. The app saved Transcript, Minutes, Tickets, and Brief in 715 ms after destination confirmation. |

The first export kept 34 anchors and 49 valid references. It marked a comment at 46:29 about separating decisions from open issues as an agreement. The fix leaves that reference to earlier decisions unclassified and preserves agreements reviewed by the user. Reopening history in the final package kept the turn in the transcript and removed the comment from the minutes, tickets, and brief. Minutes kept 30 days under Agreements and 90 under Pending proposals. The four regenerated files retain 34 anchors and 44 valid links.

## Privacy and what the viewer receives

The second client confirmed three screen-sharing paths. On the full Retina display, the floating window disappeared with privacy on, appeared when turned off, and disappeared again when turned back on during the same presentation. When sharing a window or tab, the viewer saw only the chosen test surface, including in checks with privacy disabled. A native 3456 × 2234 capture confirmed both states. In the fixed area occupied by the floating window, the aggregate RGB difference against the same uncovered background was 0.00032 points with privacy and 186.51 without it. [Screen-sharing paths and scope](screen-sharing.en.md).

## Window and setup

| Case | Check |
|---|---|
| Two displays | Native AppKit test on the 1× external display and the built-in 2× Retina display in both directions. The interface test restores frame and position when leaving floating mode, including on a smaller area with a negative origin. |
| Setup focus | Focus returned late to **Name** and could receive keystrokes intended for **Context**. The fix changed when focus is assigned. Five runs of editing and Calendar passed after the fix. |
| Deliverables | The WKWebView accessibility tree exposed the dialog, tabs, and content. Right Arrow opened **Minutes**. Closing returned focus to **Deliverables**. |
| PDF | PDFKit extracted text and Vision processed a scanned PDF, retaining page 1. Interface tests with a simulated bridge verified queries and opening citations. |
| Settings after a history query | The second inspection saw the native dialog and saved the deliverables even when the inspection tool returned an empty tree. WebKit opened and closed Settings 25 times after an answer in a finished meeting, with the dialog visible and accessible and no page errors. |

## Automated build checks

| Environment | Result |
|---|---|
| TypeScript and Vitest | Build passed. 100 tests passed and 1 was skipped. |
| Rust on Apple Silicon | 186 tests passed in 5.12 s. The base suite skips 17 opt-in cases. The three Ollama tests ran separately with the live model. |
| Chromium with a simulated Tauri bridge | 89 cases passed across interface, UX, summary, sources, and session lifecycle suites. The Calendar flow passed five additional runs. |
| WebKit with a simulated bridge and native AppKit | Targeted checks for scaling changes, geometry, floating window, and focus. |
| Docker Desktop and Chromium | 11 cases passed, including authentication, persistence, backup in 202 ms, and restoration in 2.70 s. |

## Installation

The arm64 DMG, its signature, and included notices were verified. The signature requirement and credential helper match the previous installation. After saving 0.1.40 and a SQLite copy, the update at `/Applications/WhisperBuddy.app` took 3.63 s. Version 0.1.41 opened with the same 15 meetings, 2,292 turns, 11 gaps, 36 answers, and 4 drafts. SQLite kept schema 12 and reported integrity `ok`. These counts include the fictitious sessions already on the Mac at installation.

The pilot build installed in 3.76 s. The final install included the warm-up adjustment and corrected labels. Its SHA-256 is `659d5324c96973ca7ba7b12ca87c8d77cc2a99c9d813e70bb89e68c135aa4fd6`. It preserved the 18 meetings, 2,330 turns, 13 gaps, 49 answers, and 4 drafts present at installation. SQLite kept schema 12 and returned `ok`.

## Checks in the installed app

| Case | Result |
|---|---|
| Short Meet call with two voices | The app saved the agreement on the microphone track and the second client's confirmation on the remote track. Selecting Chrome as the audio app during the call also captured a new greeting from the second client. |
| Saved Gemini key | Flash-Lite used the existing key without showing a prompt after the update. |
| Flash-Lite rationale | The first test answered 30 days in 2.28 s and added a reason absent from the sources. For explicit questions about decisions and approvals, Flash-Lite now selects identifiers and the app builds the answer from the cited text. Repeating the exact query after the change confirmed 30 days with the original citation in 781 ms, without the added reason. |
| Echo through the Mac speakers | The WAV files confirmed that the physical microphone also heard the voice from the speakers. Correlation between the signals was 0.886 at +40 ms. The app discarded the microphone duplicate and saved exactly one turn on the remote track. |
| VoiceOver | VoiceOver controls moved from Transcript to Minutes and exposed Agreements. Closing returned focus to Deliverables. The Mac preference was restored. The check covered accessibility navigation and focus. |
| Text and scanned PDF citations | We imported two fictitious one-page PDFs, with 0 and 1 OCR pages respectively. Ollama answered 30 days to both queries and cited only the two PDFs. Each citation opened page 1 of its file. The English answer took 6.46 s and the Spanish one 1.94 s. Part of the enabled note search reached the 400 ms budget and the interface indicated it. |
| SQL guidance from a turn | In the final package, “¿Y cómo lo implementaríamos?” returned local guidance in 413 ms. It explained zero rows on conflict, `READ COMMITTED`, and retries on `40001` at stricter isolation. The citation at 00:06 opened the reviewed turn with the exact syntax. |

## Bilingual audio with a human reference

Two 39.7-second tracks played at 1× in the native engine harness built from `d4af68d`. The sample contained nine turns from annotated conversations and one synthetic control. Both engines used automatic language detection and received the same audio. Errors on human turns were measured separately. [Bangor Miami Corpus, Deuchar and Parafita Couto, 2011](https://talkbank.org/biling/access/Bangor/Miami.html).

| Engine | Confirmed turns | Overall word error rate | Human speech error rate | P95 after end of speech |
|---|---:|---:|---:|---:|
| Parakeet Ultra | 10/10 | 17.8% | 18.9% | 1.82 s |
| Whisper Turbo | 10/10 | 19.2% | 20.5% | 10.61 s |

Both engines substituted “can” for “can't” in the same human turn. Neither produced text during silence. These timings apply to this debug harness and excerpt. A field test still needs a spontaneous Meet conversation with two participants, language switching, and manual verification of numbers and negatives. [Playback method](../scripts/whisperbuddy-stt-headtohead.py).

## Project vocabulary in Whisper Turbo

The generator pronounced “vector” in the turns intended to say “Vektaro.” The input now synthesizes the name as “Vectaro” and retains “vector” in control turns. The comparison used identical two-track WAV files in fixed Spanish and fixed English. Applying context at confirmation improved correct spelling from 0/6 to 6/6 and reduced overall error from 12.0% to 4.3%. Both runs kept all 12 turns. The vocabulary change left all four uses of “vector” intact. Confirmation p95 was 2.43 s without context and 2.45 s with it. [Generator](../scripts/whisperbuddy-stt-vocabulary-fixture.py).

## Reproduce the tests

1. Run the [reproducible test suites](validation.en.md).
2. Run the [Ollama suite](validacion-ollama-0.1.41.en.md) with the two WAV files and Parakeet output from the reference call.
3. Use two Meet clients and the [fictitious 50-minute call](call-fixture.en.md) to test the audio path. Verify each [screen-sharing mode](screen-sharing.en.md) in the receiving client. Record the capture clock offset against the start of the tracks.
4. To rerun the vocabulary comparison, set up Whisper Turbo and ONNX Runtime with the [development instructions](DEVELOPMENT.en.md). Run from the repository root.

```bash
fixture="$(mktemp -d /tmp/whisperbuddy-vocabulary.XXXXXX)"
python3 scripts/whisperbuddy-stt-vocabulary-fixture.py "$fixture" --rounds 3
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
export WB_COMPARE_ENGINE=whisper-turbo WB_COMPARE_LANGUAGES=es,en WB_COMPARE_SPEED=1
export WB_COMPARE_FIXTURES="$fixture"
export WB_COMPARE_MODEL="$HOME/Library/Application Support/com.orlandohurtado.whisperbuddy/models/whisper_cpp/ggml-large-v3-turbo-q5_0.bin"
unset WB_COMPARE_WHISPER_CONTEXT WB_COMPARE_WHISPER_CONTEXT_ES WB_COMPARE_WHISPER_CONTEXT_EN WB_COMPARE_WHISPER_CONTEXT_PREVIEWS
(cd src-tauri && cargo test --locked --lib compare_local_transcribers_in_real_time -- --ignored --nocapture)
export WB_COMPARE_WHISPER_CONTEXT_ES="$(cat "$fixture/context-es-verified.txt")"
export WB_COMPARE_WHISPER_CONTEXT_EN="$(cat "$fixture/context-en.txt")"
(cd src-tauri && cargo test --locked --lib compare_local_transcribers_in_real_time -- --ignored --nocapture)
python3 scripts/whisperbuddy-stt-headtohead.py "$fixture/schedule.json" \
  "$fixture/whisper-turbo.jsonl" "$fixture/whisper-turbo-context.jsonl" \
  --json "$fixture/resultados.json" --markdown "$fixture/resultado.md" --evidence "$fixture/medicion.json"
```

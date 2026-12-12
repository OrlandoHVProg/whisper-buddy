# WhisperBuddy 0.1.48 · Apple Silicon validation

[Español](validacion-mac-0.1.48.md) · December 12, 2026 · Base 357b1de · macOS 14.2 or later

[**Release 0.1.48**](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.48) · A confirmed decision and a pending proposal have separate review states. Including the decision in a ticket requires another explicit choice.

## Before upgrading

Keep a [full backup](whisperbuddy.en.md#data-and-backups) with the app closed. First launch migrates the meeting store to schema 13 and the source index to schema 3. Restoring an older build requires its original databases. Copies were tested before upgrading.

The saved provider is preserved. Choose **Settings → Assistant → Default for new meetings** to set a preference. Configuring a provider does not change the active session. Gemini summaries require transcript permission on each attempt. Existing profile PDFs stay local until authorized for Gemini in an individual session. Profile notes and repositories retain their separate profile permissions.

Earlier reviews keep their text. Reconfirm classifications before opting into tickets because previous releases could treat a speaker edit as approval. A mixed turn has one confirmed classification. Several turns can share a topic. For old citations without a stored revision, only observable differences can be detected. Timing for older WAV tracks is approximate.

## Audit coverage

| [Audit](auditoria-producto-0.1.47.md) item | Check and limits |
| --- | --- |
| 01 · Sources | Setup lists inherited sources and supports exclusions and individual PDF permissions. Changing the profile resets draft grants. The provider rechecks access before sending, retrying and saving. Existing profile grants for notes and code still apply to that profile. |
| 02 · Audio | The ten-second test creates no meeting. Pausing, changing provider, stopping and revoking consent invalidate Live audio. Transport tests inspect synthetic frames, cancellation and reconnection. |
| 03 · Classification | Editing a speaker or transcript cannot confirm a decision. A contradictory summary cannot approve a rejection. Mixed turns allow a supported clause to be selected. Each turn keeps one confirmed classification. |
| 04–05 · Live assistance | Reply waits for the selected remote turn. Auto explains missing consent. Setup checks the model, effective language and audio devices. Each provider keeps its own model. Session changes are saved separately. |
| 06–07 · Review | An uncertain reply leaves a question open. History flags changed sources. Supersessions are reversible. The summary keeps manual edits and flags changes to the review. Only selected decisions become tickets. |
| 08–09 · Interaction | The empty library opens sample citations. Tests cover quick and advanced setup, split view, Clarify, Compare and the floating controls under View. |
| 10 · Follow-up | Tests cover playing a clip, deleting audio alone, separate screenshots, series follow-up and interview review. Nearby replies require human verification. |

## Release results

The application code is at `ce6eb16`. The [reproducible checks](validation.en.md) distinguish Chrome using a simulated Tauri bridge from the signed app and real providers.

| Area | Observed result |
| --- | --- |
| Interface | TypeScript and Vite passed. Vitest passed 136 tests and skipped one requiring privately labelled phrases. Chrome passed 96 unique cases in five scripts (58 interface, 9 usability, 7 summary, 16 lifecycle and 6 sources). Sizes included 760 × 580, 1280 × 900 and floating windows at 510, 650 and 690 px. |
| Rust | 252 tests passed both in parallel and serially. Of the 17 optional tests, 16 ran separately during validation, including a local Graphify benchmark. The private summary replay was excluded. Cargo check passed. Clippy completed with 34 warnings. Global formatting checks still report differences in both new and pre-existing code. |
| Integrations | The nine previously blocked local networking cases and the WebSocket tests passed. The local bundle passed eight native checks and the signed Calendar entitlement check. Vision read the scanned PDF in 1,230.9 ms and the synthetic screenshot in 91.6 ms. The Keychain helper passed an upgrade using a fictional credential. Docker and Chrome passed eleven checks covering authentication, persistence, backup and restore. |
| Speech | In a separate set, Whisper Turbo recovered 24/24 turns and 40/40 critical facts across two tracks per fixed language. Median confirmation time was 2.31 s. No text appeared during 12 noises. On other clips, Base altered one greeting and Parakeet v3 transcribed “sí” as “See”. |
| Sources | The synthetic pilot returned 8/8 citations in first place and respected 9/9 exclusions. Reusing the same index triggered duplicate-source protection. With a fresh index, a real Ollama query cited both a note and Git in 1.20 s. |
| Dependencies | After the Cargo lockfile and license notices were updated, npm and Cargo reported zero vulnerabilities. Cargo separately reported six maintenance warnings and one soundness warning in glib, absent from the Apple Silicon dependency graph. No credentials were detected in the new commits. The full tree scan flagged four existing test strings used to check redaction and file exclusions. |

### Indexing and search

In the initial runs with 10,000 notes and 100 queries, indexing took 11.66, 13.60 and 18.58 s. Median lookup times were 4.89, 6.00 and 6.50 ms, with p95 values of 8.75, 65.27 and 21.16 ms. Machine load varied.

The same benchmark was repeated with the 0.1.47 and 0.1.48 test binaries, using the same compiler, debug profile and flags. One warm-up per version was discarded before running A, B, B, A. The figures below are medians across the two measured runs per version, before the final symbol and long-line retrieval changes.

| Version | Index build | Search p50 | Search p95 |
| --- | ---: | ---: | ---: |
| 0.1.47 | 4.438 s | 3.108 ms | 3.899 ms |
| 0.1.48 | 5.740 s | 3.161 ms | 3.914 ms |

Search times were close. Indexing was 29% slower in this sample. Machine load rose during the second 0.1.48 run and the warm-ups showed the reverse order. Two measurements do not establish the cause.

The final code was also compared during the test call. A warm-up A, B was followed by A, B, B, A, B, A, A, B. With four measured runs per version, median indexing time rose from 5.308 to 5.675 s. Median p50 moved from 3.468 to 4.085 ms and median p95 from 5.860 to 9.622 ms. All ten runs passed. Both controlled comparisons show variation in indexing cost and tail latency.

### Markdown and Git sources

With the [reproducible sample data](validation.en.md#native-markdown-and-git-retrieval), the expected passage ranked first in 40 of 43 searches and in the top five in 43 of 43. All 11 checks for exclusions, scope and missing evidence passed. Cases cover aliases, headings, Obsidian links, profile permissions, uncommitted changes and both languages.

- In a real Ollama request using two fictional sources, the answer cited 37 days in the note and three attempts in the working tree, compared with two at the last commit. Both citations resolved. The same search for a cloud provider with no permission returned no passages.
- Request construction tests kept both the note calling for five attempts and the implementation using three, even with five current turns and previous meeting context. The tests inspected inputs prepared for all three providers. A valid citation alone cannot guarantee that the model explains the discrepancy correctly.
- Searching this repository and three project notes returned 11 of 12 exact passages in the top five. For the remaining shortcut question, the first result was the [interface guide](interface.en.md#reply-during-a-call), which documents the correct shortcut. The expected passage was in the README. All four out-of-scope searches returned no passages. The temporary index stayed local and the notes were never sent to a provider. A run during compilation exceeded the 100 ms test threshold with a p95 of 132 ms. The final rerun measured 76 ms.

We repeated 18 questions against this repository with FTS5 and with a current Graphify graph at `3bcabf8`. We checked whether an expected implementation line appeared in the first five results. A separate review assessed whether those results supported an answer, including alternative evidence in guides or tests. Both paths had the same coverage.

| Question | Exact line | Expected file | Sufficient evidence |
| --- | ---: | ---: | ---: |
| Callers of a named function | 5/5 | 5/5 | 5/5 |
| The same tasks without the symbol name | 2/5 | 4/5 | 3/5 |
| Additional usage questions held out for evaluation | 1/8 | 2/8 | 3/8 |

Initial lexical retrieval found one of the five named call sites. After changes to ranking and call recognition, it found all five. The initial vocabulary was chosen without seeing the held-out questions. Returned citations were current. Cloud searches with no grant returned nothing. These figures measure retrieval. To verify specific behaviour, include a function name, path or note title and check the original passage. Missing results do not prove that the implementation is absent.

### Settings and Float

The five preference sections each fit at 760 × 580 in their base states. With a session open, **This session** distinguishes applied audio devices from pending edits. With Live paused, it showed text only and retained the audio permission. The view showed grants for 1 of 2 PDFs, 0 of 1 screenshots and 1 of 2 sources. A pending model edit left the session model unchanged. At 510 px, the pane scrolls vertically.

In Chrome, the transcript and reply panes each measured 247, 317 and 337 px in windows of 510, 650 and 690 px. Both use 15 px Instrument Sans at weight 450 with 21.3 px line height. Review status has its own line to leave room for the speaker and controls. In the native 510 px window, the Spanish speaker label can wrap onto two lines and the top strip shortens long questions. The full text remains in the transcript.

## Answer quality

The detector reached 98.7% precision and 100% recall across 158 phrases. On the historical 76-phrase set, precision rose from 86.0% to 88.1% with recall at 92.5%. Retrieval found the expected turn in 27/27 and 12/13 cases. Local classification scored 12/14 and 5/6 with one extra detection in the first set. These are regressions on known examples.

The [50-minute bilingual fixture](call-fixture.en.md) ran in accelerated mode with Parakeet Ultra. The first run lost three turns under load. The second captured 34/34 with 30 differences in 396 words. Warm Gemma 3 4B scored 9/10 on the incomplete transcript and 10/10 on the complete one. The last run took 943–1,349 ms, with a median of 1,139 ms. These timings start after transcription.

### From the end of speech

Three signed-app runs played normal-speed speech with pauses shortened to fit 335 seconds. The first two used virtual inputs. The third used a virtual microphone and system output through Core Audio. Approximate latency starts at the scheduled end of speech and ends when the complete answer is observed in storage, sampled every 100 ms. The target was 8/10 useful answers with evidence in under five seconds.

| Run | Useful within target | Observations |
| --- | --- | --- |
| First | 1/10 | One answer permitted forwarding an invoice despite a prohibition. Retention and date questions retrieved a retry limit. |
| Second | 8/10 | Retrieval of evidence preceding a question improved. The format clarification still cited an unrelated budget. |
| Third | 9/10 | Retrieval excluded the clarification itself as evidence. All 34 turns were captured without gaps. Median transcript persistence delay was 1.54 s, p95 1.88 s. |

| Question | Cited answer on the third run | Time |
| --- | --- | ---: |
| Identifier | ABC 74 | 3.40 s |
| Owner | Camila, transcribed as “Camilla” | 3.36 s |
| Budget | 58 instead of 42. Transcription dropped the unit on the second figure | 3.35 s |
| Slack | Speech recognition lost question punctuation. The turn was held for manual review | No request |
| Corrected format | CSV | 3.39 s |
| Email | Forbidden | 3.23 s |
| Incidents | 27, explicitly ruling out 17 | 3.56 s |
| Retries | Six | 3.19 s |
| Date | December 4, 2026 | 3.21 s |
| Retention | 30 days agreed and 90 proposed | 3.73 s |

Usefulness credits an answer that identifies the person or amount even if spelling or currency needs checking. Review kept 90 days out of the ticket, linking only the approved 30-day statement. In the first run, all four exported Markdown files shared a revision and all 46 links resolved to the 37 transcript turns, including three device checks.

### Real-time 50-minute call

Two Google Meet clients ran the bilingual script at normal speed with synthetic voices and no outside guests. The installed app used a virtual microphone, Core Audio system output, Parakeet Ultra and Gemma 3 4B via Ollama. This run preceded the final changes to local indexing, Live counters and packaging. The questions tested conversation recall without attached documents.

All 34 turns aligned, 14 from the microphone and 20 from system audio. There were 29 edits across 396 words, no extra turns and no recorded gaps. Time from scheduled speech end to observed transcript storage was 1.88 s at the median, 2.05 s at p95 and 2.57 s at most, sampled every 100 ms. Closing and reopening the app restored 34 turns and ten answers, including one manual answer.

**9 out of 10** questions received a useful cited answer in under five seconds. The median for those nine was 3.84 s. The Slack question again lost its punctuation and stayed pending for manual review. The name spelling and missing budget unit persisted. Speech recognition used an imprecise term for the six-attempt limit. At 47 min 40 s, the assistant recovered the initial 30-day statement and the later 90-day proposal with separate citations in 4.27 s. The first was marked for review and the second as a proposal.

- **Provider.** The test Ollama process was stopped for 100 s. A manual request showed the failure and both tracks continued. After restart, Retry recovered the 27 incidents mentioned during the outage in 2.85 s. This request is excluded from the ten automatic questions.
- **Device.** Remote audio switched to another output for 11 s and back again. The local turn during the change and both surrounding remote turns survived. The script contained no remote speech while the other output was selected.

### Gemini and installation checks

After the third run, Gemini was tested in the installed app with a short fictional interview without documents, sources or prior context. This preceded the last visual changes to Settings and Float. Flash distinguished the two retention periods with three citations in 530 ms for a typed prompt and 680 ms for ⌘↩ on the remote turn while Finder kept focus. An initial automation input lost its spaces and produced an incomplete answer. The test was repeated after checking the exact input.

With consent and synthetic audio, Live correctly cited the restriction on emailing the invoice. The first fragment arrived in 4.50 s and the answer completed in 9.99 s. The same question while paused took 6.20 s. Client input dropped from 388,864 to 5,056 bytes. Gemini reported 520 and 222 audio modality tokens respectively. The remote counter alone cannot confirm the absence of audio while paused. Local WebSocket frame tests and the client branch with no PCM cover this condition.

### Source comparison, privacy and final installation

A separate isolated session linked a Markdown note and a Git working tree for a fictional project with cloud access off. Ollama returned two citations in 1.14 s. Both opened in the app. The note required five attempts and the local function made three. In the same session, **Compare** took 4.42 s from the already transcribed query. It distinguished the 30-day agreement from the pending 90-day proposal and flagged a mismatch between the 45 days in the note and the 21 in code. It linked both files but omitted direct citations for the two statements from the conversation. This test preceded the final review dialog adjustment.

The Live counters were tested in a fictional interview using virtual inputs with no prior context, attachments or profile sources. We checked that the session had no access to the regular profile's files. The question asked whether the retention change had been approved. All three answers kept 30 days and left the extension pending. These provider request times exclude transcription.

| Provider | First fragment | Completion | Audio frames written | PCM bytes |
| --- | ---: | ---: | ---: | ---: |
| Flash | 597 ms | 729 ms | N/A | N/A |
| Live with consent | 4,589 ms | 15,494 ms | 60 | 383,840 |
| Live paused, consent still granted | 1,328 ms | 10,764 ms | 0 | 0 |

The server reported 520 and 222 audio tokens respectively. The local counter measures completed client writes without retaining samples. Live exceeded the five-second target. These figures reflect one query per state in the build preceding the last UI adjustment.

When reopening completed meetings, WebKit could display a blank window when asked to show review or settings. After separating the dialogs from meeting content, we tested saved sessions of five and 34 turns in the installed app. Note and local code citations opened correctly. Settings, turn review and delivery worked in the long session. The four Markdown documents shared one revision. All 30 links resolved to 16 of the 34 turns. The ticket cited only the selected 30-day agreement. The 90-day proposal remained pending in the minutes and outside the confirmed scope of the brief. Chrome passed the 96 cases again and restored focus in all three dialogs with 500 simulated turns.

Both disk images contain the same arm64 build with different signatures. We checked both images for integrity, verified app signatures and entitlements and reopened the library. The public DMG is ad hoc signed, unnotarized and excludes the private Keychain helper. Published DMG SHA-256 `94c18810e4457d2d800eb42c63c8350a491c695e65f0310d3bf2549ca983d00a`.

This test did not cover a spontaneous conversation with other people, physical Bluetooth disconnection, a full VoiceOver walkthrough or the screenshot picker with fresh permissions. Accuracy and latency depend on the machine, model and authorized files.

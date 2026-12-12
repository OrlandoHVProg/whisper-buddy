# WhisperBuddy 0.1.48 · Apple Silicon validation

[Español](validacion-mac-0.1.48.md) · December 12, 2026 · Base 357b1de · macOS 14.2 or later

**Local release candidate, unpublished.** A confirmed decision and a pending proposal have separate review states. Including the decision in a ticket requires another explicit choice.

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

## Candidate results

The application code is at `f235de3`. The [reproducible checks](validation.en.md) distinguish Chromium using a simulated Tauri bridge from the signed app and real providers.

| Area | Observed result |
| --- | --- |
| Interface | TypeScript and Vite passed. Vitest passed 136 tests and skipped one requiring privately labelled phrases. Chromium passed 96 unique cases in five scripts (58 interface, 9 usability, 7 summary, 16 lifecycle and 6 sources). Sizes included 760 × 580, 1280 × 900 and floating windows at 510, 650 and 690 px. |
| Rust | 243 tests passed both in parallel and serially. Of the 17 optional tests, 15 ran separately during validation. The private Graphify manifest and private summary replay were excluded. Cargo check passed. Clippy completed with 34 warnings. Global formatting checks still report differences in both new and pre-existing code. |
| Integrations | The nine previously blocked local networking cases and the WebSocket tests passed. The local bundle passed eight native checks and the signed Calendar entitlement check. Vision read the scanned PDF in 304.7 ms and the synthetic screenshot in 74.4 ms. The Keychain helper passed an upgrade using a fictional credential. Docker and Chromium passed eleven checks covering authentication, persistence, backup and restore. |
| Speech | In a separate set, Whisper Turbo recovered 24/24 turns and 40/40 critical facts across two tracks per fixed language. Median confirmation time was 2.31 s. No text appeared during 12 noises. On other clips, Base altered one greeting and Parakeet v3 transcribed “sí” as “See”. |
| Sources | The synthetic pilot returned 8/8 citations in first place and respected 9/9 exclusions. Reusing the same index triggered duplicate-source protection. With a fresh index, a real Ollama query cited both a note and Git in 1.20 s. |
| Dependencies | After the Cargo lockfile and license notices were updated, npm and Cargo reported zero vulnerabilities. Cargo separately reported six maintenance warnings and one soundness warning in glib, absent from the Apple Silicon dependency graph. Local secret scanning found no matches. |

Three runs of 10,000 notes and 100 queries passed. Indexing took 11.66, 13.60 and 18.58 s. Median lookup times were 4.89, 6.00 and 6.50 ms, with p95 values of 8.75, 65.27 and 21.16 ms. The earlier reference was 4.02 s, 3.09 ms and 3.37 ms. All three runs were slower under varying machine load. Attribution needs a comparison of both versions under equivalent conditions.

### Settings and Float

The five preference sections each fit at 760 × 580 in their base states. With a session open, **This session** distinguishes applied audio devices from pending edits. With Live paused, it showed text only and retained the audio permission. The view showed grants for 1 of 2 PDFs, 0 of 1 screenshots and 1 of 2 sources. A pending model edit left the session model unchanged. At 510 px, the pane scrolls vertically.

In Chromium, the transcript and reply panes each measured 247, 317 and 337 px in windows of 510, 650 and 690 px. Both use 15 px Instrument Sans at weight 450 with 21.3 px line height. Review status has its own line to leave room for the speaker and controls. In the native 510 px window, the Spanish speaker label can wrap onto two lines and the top strip shortens long questions. The full text remains in the transcript.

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

### Gemini and installation checks

After the third run, Gemini was tested in the installed app with a short fictional interview without documents, sources or prior context. This preceded the last visual changes to Settings and Float. Flash distinguished the two retention periods with three citations in 530 ms for a typed prompt and 680 ms for ⌘↩ on the remote turn while Finder kept focus. An initial automation input lost its spaces and produced an incomplete answer. The test was repeated after checking the exact input.

With consent and synthetic audio, Live correctly cited the restriction on emailing the invoice. The first fragment arrived in 4.50 s and the answer completed in 9.99 s. The same question while paused took 6.20 s. Client input dropped from 388,864 to 5,056 bytes. Gemini reported 520 and 222 audio modality tokens respectively. The remote counter alone cannot confirm the absence of audio while paused. Local WebSocket frame tests and the client branch with no PCM cover this condition.

In the final signed bundle, four bilingual turns were played through both virtual tracks with local Ollama and Finder in front. The ⌘↩ shortcut retrieved the 30-day statement pending review and marked 90 days as a proposal. The native floating window was checked at all three widths and the saved Gemini settings were verified after reopening the regular library.

Both disk images passed integrity verification. The apps share the same arm64 build UUID and passed strict signature checks. The installed bundle matches the locally signed copy and retains the existing credential helper. After reopening, history, documents and source permissions matched the backups. The input, output, provider and models were preserved. The fictional session was removed.

**SHA-256 of the distribution DMG, ad hoc signed and unnotarized**
`15a536a552ab2c1915f08032dd05b6fb70f88e65f9fad83c5361535f690abd46`

**Recommendation.** Candidate for local use. Before stable publication, measure a complete 45–60 minute call with another person and compare index performance on an idle machine. This round did not cover an external Meet call, a full VoiceOver session, physical Bluetooth hardware or confirmation of an external window in the macOS picker. Ollama met the latency target in the shortened fixture. Live has yet to meet it.

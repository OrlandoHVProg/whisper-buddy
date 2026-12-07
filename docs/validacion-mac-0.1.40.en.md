# WhisperBuddy 0.1.40 on Apple Silicon macOS

[Español](validacion-mac-0.1.40.md)

Validated on 2026-12-02. This release addresses the [0.1.39 audit](auditoria-mac-0.1.39.en.md). [Reproducible tests](validation.en.md) lists the commands to rerun the cases.

## Integration and second review

| Workflow | Result and method |
|---|---|
| Per-meeting settings | A meeting using Ollama and Whisper Turbo retains its selection when another meeting using Gemini and Parakeet opens. The migration requires provider confirmation before enabling cloud access in older meetings. Changing providers discards the previous check. Tested with SQLite and the simulated interface. |
| Gemini Live consent | The client preserves the last saved setting if the change fails. The backend checks the effective permission during the query. A local WebSocket with delayed setup confirmed that no context or audio frames went out after revocation. Capture continued. |
| Live transcription | The draft keeps its row when it becomes final and receives the persisted version over IPC, without rereading the entire meeting. A native decode-error test verified both WAV files byte for byte, a gap on the affected track, and independent recovery of that track. |
| Search and attachments | Index errors and partial results preserve excerpts already verified. Screenshot OCR can cite its timestamp and open the image. Sending text requires permission for the specific screenshot. Replacing it resets permission. Removing it invalidates its citations. |
| Library and setup | Escape keeps setup edits until you confirm discarding them. Calendar returns focus to the control that opened it. A group keeps its title when only one session matches. You can download a missing engine from the meeting. |
| Recurring calendar events | Two occurrences share a group. Two independent events with the same title retain separate identities. WebKit and Chromium tested the setup flow. EventKit verified the keys with synthetic dates. |
| Exports and summary | Preview, saving, and publishing use the same revision even if another turn comes in. **Refresh snapshot** updates the revision. The arrow keys work in the tab list. The previous summary draft survives reopening and can be restored. |
| Motion and window | Brief motion remains on the chevron, setup, and incoming answers. The second pass found brief movement in the Deliverables controls. The fix held them in place and WebKit verified the same geometry when opening the dialog and switching tabs or formats. |

### Interface timings

The timings are for automated interactions with a simulated IPC bridge and include browser waits.

| Case | Observed time |
|---|---:|
| Draft to final in the same row | 11.7 ms |
| Simulated track failure and recovery | 39.9 ms |
| Preview, save, publish, and refresh after a new turn | 411.0 ms |
| OCR attachment, citation, and sending permission | 684.8 ms |
| Screenshot replacement and stale citation resolution | 235.6 ms |
| Per-meeting settings, stale preflight, and failed consent update | 2.57 s |
| Setup editing, Escape, focus, and reduced motion | 530 ms |
| Recurrences and independent events | 469 ms |
| Missing engine download and explicit capture start | 783 ms |
| Restore the summary revision after reopening | 1.79 s |

The 650 × 540 px window collapsed to 650 × 154 px and returned to 650 × 540 px. At 32% opacity, the lowest measured contrast was **5.28:1 on white**, **12.83:1 on black**, and **9.06:1 over a high-contrast pattern**. The frame-interval p95 stayed between 16.7 and 16.8 ms with 30, 1,200, and 1,800 turns in Chromium. No tasks exceeded 50 ms during those three-second samples.

## Native checks

| Case | Result |
|---|---|
| Apple Silicon DMG | Both image verification and arm64 signature verification passed. The signature requirement and credential helper match 0.1.39. The Mac update took 3.47 s. We kept a copy of the previous app and SQLite database. |
| Launch and migration | The library opened in WKWebView. SQLite migrated from schema 8 to 12 and reported integrity `ok`. The app preserved all 13 meetings, 2,250 turns, 9 gaps, 22 answers, and 3 drafts from the pre-test backup. |
| macOS Calendar | EventKit returned 17 visible event options. Selecting an event opened setup without saving changes. The fictitious-event harness serialized and checked the keys and permission states. |
| PDF and screenshot text | PDFKit extracted the text PDF in 40.2 ms. Vision extracted the scanned PDF in 336.4 ms and text from a fictitious PNG in 81.0 ms. Page citations remained valid. |
| Native window capture | ScreenCaptureKit captured its own test window as a 500 × 312 px PNG in 126.1 ms with the expected color. |
| Floating focus and corners | The AppKit test kept the foreground application focused while interacting with the test window. Five geometry checks passed, including the left corners and fitting the screen area. The harness took 1.66 s. |
| TypeScript | Build passed. Vitest recorded 100 passes and 1 skip. |
| Rust | 175 cases passed in 5.07 s. The 18 opt-in cases require fixtures, services, or manual checks. |
| Chromium with simulated IPC | Five suites recorded 87 passes, including 52 in the main flow. That flow replayed the 50-minute timeline in 55.1 s. The acceptance check distinguishes the confirmed requirement from the later proposal and reopens their citations from history. |
| WebKit 26.5 with simulated IPC | 34 main-flow cases passed in 27.3 s. Library, summary, and floating-window tests also passed at 510 × 330 px. Confirming draft text kept the reading position in a long timeline. |
| Private archive | 11 cases passed in Docker. Publishing all four Markdown documents took 9.5 ms, backup 198 ms, and restoration 2.56 s. The suite also checked authentication, read permissions, persistence after recreating the service, and rejection of a damaged backup. |

### Transcription comparison

Parakeet Ultra processed the same 34 seconds at normal speed on two tracks in 0.1.39 and 0.1.40. The six English and Spanish turns ended with identical final text. Strict comparison found 11 differences across 88 words, including acronym and identifier spelling. Neither run produced duplicates or turns in silence. Median first-draft latency was 979 ms before and 969 ms after. Median end-of-speech to confirmation was 1,396 ms before and 1,409 ms after. One run per release verifies continuity and equivalence in this excerpt. Peak memory rose from 2.13 to 2.16 GiB.

The 0.1.40 native engine processed both full 50-minute WAV files with PCM delivered at 8× speed. It confirmed all **34 turns**, 14 microphone and 20 remote, with **4.88% word error rate** (3.65% in Spanish and 6.09% in English). The 30-day agreement at 03:00, the 90-day proposal at 22:45, and the question at 47:40 retained their meaning. No turns appeared during silence, and the engine split no turns in this sample. The test ran for 387.49 s and reached 2.34 GiB of resident memory. The accelerated measurements stress the engine. The 1× excerpt supplies the speech latency figures. The UI bridge simulates the provider outage and source switch in the long call.

Another 18-second excerpt at normal speed combined speech in both languages, the macOS screenshot sound, synthetic typing, and background noise. The engine recognized 27 out of 27 words across two sentences and produced no drafts or final turns during noise or silence. The draft appeared in 0.97–1.25 s and the final text in 1.44–1.53 s after each sentence ended. Resident memory peaked at 2.22 GiB.

### Live providers with fictitious inputs

| Provider | Case | First text | Total |
|---|---|---:|---:|
| Gemini Flash-Lite | Identified the PostgreSQL unique constraint per event and proposed checking duplicates. Cited both relevant turns, one per track. | 0.96 s | 4.09 s |
| Gemini Live | Retrieved the spoken code “Faro Azul, número 74” while the draft still said 70. There was no confirmed transcript citation for that fact at the time. | 4.88 s | 10.08 s |
| Gemini Flash-Lite after restart | Reopened the test meeting, used the saved key, and cited the turn at 00:17. No new Keychain prompt appeared during the flow. | 0.94 s | 1.29 s |
| Ollama with Gemma 3 4B | Retrieved the 37 days in the note and the three retries in local code. Both citations opened their verified sources. | 0.99 s | 1.57 s |

The installed app opened two independent virtual inputs and retained 136.907 s at 16 kHz in each WAV. It saved the English and Spanish turns. Gemini queries used the previously authorized key and only the fictitious interview. At the end, we revoked audio permission for the meeting and restored the original sources.

The local summary appeared on the Mac in 476 ms measured from the control to the preview, with a remote-turn citation. The WKWebView test also switched from Transcript to Minutes with the right arrow.

### Ollama quality limit in this release

Gemma 3 4B returned text for all ten questions from the accelerated call in 1.24–2.84 s. In the last run, none passed both strict content and citation checks. On the final question it recognized the approved 30 days and the pending 90 days. It cited the agreement and the later turn that kept the proposal open. It missed 22:45, where the 90 days were proposed. Recognizing `[cite N]` markers kept valid references accessible. Code citations and out-of-range references remained excluded.

In a technical follow-up about concurrent requests, Gemma 3 4B proposed a read-before-write approach that loses the atomic mechanism's guarantee. Qwen3 4B hit the output limit in an equivalent test. The local provider remains configurable. This quality check remained open at the time of this release.

### Meet coverage still open in this release

The remaining check was a 45–60-minute pilot with a second person on another Meet client. This would test changing the call output, speaker echo, and what the other client receives when sharing a tab, window, or entire screen. The accelerated test, the short call with virtual inputs, and AppKit tests cover the engine, capture, and focus under controlled conditions. Spoken accessibility needs a VoiceOver walkthrough. Scaling needs a second monitor of a different density.

## Reproduce the tests

1. Generate both fictitious tracks and the manifest from the [50-minute call](call-fixture.en.md).
2. Run the interface, Rust, and deployment suites. Interface artifacts record one row per case and the execution time.
3. Mount the DMG read-only, verify the signature and architecture, back up history, install the app, and verify the library and permissions.
4. On another account or machine, check the [screen-sharing flows from the viewer's side](screen-sharing.en.md) to see what Meet receives.

To repeat the stress test, copy or link the WAV files as `auto-mic.wav` and `auto-remote.wav` in the fixture directory. Load the build environment and run from `src-tauri/`.

```sh
WB_COMPARE_ENGINE=parakeet-ultra-int8 \
WB_COMPARE_MODEL=/ruta/modelo \
WB_COMPARE_FIXTURES=/ruta/dos-pistas \
WB_COMPARE_LANGUAGES=auto \
WB_COMPARE_SPEED=8 \
cargo test --locked --lib compare_local_transcribers_in_real_time -- --ignored --nocapture
```

# WhisperBuddy architecture

[Español](ARCHITECTURE.md)

WhisperBuddy runs on Apple Silicon with a Rust process and a React interface in WKWebView. Tauri provides the inter-process communication (IPC) layer. [Provenance and licenses](provenance.en.md) · [Development environment](DEVELOPMENT.en.md).

## Entry points

| Layer | Entry point | Responsibility |
| --- | --- | --- |
| Interface | `src/main.tsx` → `src/whisperbuddy/Workspace.tsx` | Library, setup, live session, history, review, and summary. The same `launcher` window switches to floating mode during capture. |
| IPC | `src/whisperbuddy/api.ts` and `src-tauri/src/lib.rs` | TypeScript types, registered commands, and events. WhisperBuddy commands use the `wb_` prefix. |
| macOS startup | `src-tauri/src/lib.rs`, `build.rs`, `tauri.conf.json` | Capture and deletion recovery, the local index, window configuration, and building the Objective-C bridges. Registers `single-instance` and `dialog`. |
| Shared capture, model, and credential code | `src-tauri/src/audio/`, `stt/`, `credentials/` | CPAL and Core Audio, Parakeet with ONNX Runtime, Whisper.cpp, model installation, and Keychain access. |

### macOS window

Since 0.1.57, `launcher` keeps a titled `NSWindow` so AppKit can manage zoom, the Window menu and Spaces. `lib.rs` sets `__WB_MAC_TITLEBAR__` only on macOS. `overlay_macos.m` hides the native buttons at startup and when leaving full screen. `WindowControls.tsx` adds close, minimize and maximize or restore to the main and live toolbars. `capabilities/launcher-macos.json` limits those permissions to this window. Option-click maximize to enter full screen. In full screen, the same button exits and the app disables toolbar dragging, minimizing and switching to the floating view.

The floating view reuses the same window without borders or app activation. The `overlay.rs` bridge saves the style and Spaces behavior, tries to preserve focus during style changes and restores the window on exit. It rejects the transition from full screen or if AppKit lacks `_setPreventsActivation:`. Styles live in `src/whisperbuddy/workspace.css`, capture exclusion in `privacy.rs` and global shortcuts in `answer_shortcut.rs`. [Design](../DESIGN.en.md).

## Capture and memory

In Settings, `AudioProbe.tsx` calls `capture/probe.rs` to check both selected sources for ten seconds. It shares the capture lock and device workers. It reports one state per track based on signal level and sample arrival. Cancellation and completion release the devices. The probe never starts the recognizer, recorder or Live audio buffer.

With Whisper Turbo and a fixed language, `whisperbuddy/vocabulary.rs` selects a project name from the available sources in the background. The title, setup, and attachments guide the selection. Both tracks share the text hint and check the permission when confirming a turn. Voice activity detection runs before the app applies the vocabulary. [Local context design](local-context-design.en.md#graphify-and-citation-verification).

`transcript_context.rs` keeps technical spellings from up to 16 recent turns in the same meeting. Both engines can use them across the microphone and remote tracks. It learns spellings when a confirmed turn is saved. It restores capitalization and word boundaries when the letters and digits match. Replacing one letter requires the same turn's draft to contain the term and its technical spelling to be unambiguous. Restored spellings do not become new evidence. SQLite keeps the original text for review. On resume, context starts with the most recent turns of that meeting.

```mermaid
flowchart LR
    Mic[CPAL microphone] --> Cap[Per-track capture and VAD]
    Remote[Core Audio remote track or virtual input] --> Cap
    Cap --> STT[Parakeet Ultra or Whisper Turbo]
    STT -->|Draft| UI[Workspace]
    STT -->|Confirmed| DB[(meetings.sqlite3)]
    DB -->|wb-caption and history query| UI
    DB --> Assist[Assistant and summary]
    LC[(local-context.sqlite3)] --> Assist
    Assist -->|Answers with citations| UI
```

1. `capture.rs` opens the sources and tracks elapsed session time. Each track is resampled with continuous phase and an anti-aliasing filter. Sonora segments the turns and Silero VAD checks for speech before each inference. The engine generates drafts from accumulated audio and decodes the whole turn on confirmation, keeping the same ID. Parakeet Ultra detects the language on both tracks. It normally waits for one second of silence, with a 20-second turn limit and a 450 ms pause threshold after 14 seconds. Whisper Turbo can lock the language selected for the meeting and uses Metal on Apple Silicon. Whisper checks decoder evidence and removes the draft if it rejects the final turn. Audio sources can change during the call. If the output format or sample rate changes, `macos_system_capture.rs` reopens the Core Audio tap with the current format and marks the first recovered block. `capture_loop` measures the gap between blocks, and the engine separates turns across the gap. If the engine stops, `capture_loop` restarts it with new IDs. `echo.rs` discards overlapping speech on the microphone track when it repeats the remote track.
2. `memory.rs` stores each confirmed turn with its ID, timestamp, track, and speaker when known. The confirmation event includes the saved row and replaces the draft with the same ID. Checkpoints allow gaps to be closed after an interruption. The level meter and retained WAV keep receiving samples if the transcriber stops. Each track can recover its transcriber independently.
3. `memory/exports.rs` generates a snapshot of the four Markdown files with citations. The preview, clipboard, saved files, and publication all use that content until the snapshot is refreshed. `summary.rs` reads the confirmed transcript and restores any explicit agreements, requirements, and proposals missing from the draft, with citations. It marks those points for review and takes saved edits and reviews into account. `summary_export.rs` saves the reviewed draft to the selected destination. The PDF renderer uses AppKit and Core Text.

The transcription selector uses the language to determine which model to recommend and to resolve retired or unknown model IDs in saved settings. It preserves a valid selection when the language changes. The weights of retired engines stay in `models/`, and transcription benchmarks can load them from their test assets. [Choose a transcription engine](interface.en.md).

## Assistant and sources

`providers.rs` combines search over the whole session, recent context, PDF pages, and relevant OCR text from up to three screenshots per query. Vision processes each PNG outside the audio path. Gemini permission for screenshot text applies to that screenshot ID and resets when the screenshot is replaced.

Transcript search merges two lists: the ten best turns by words (FTS5) and the ten best by meaning, according to the bundled E5 model. They are ordered by their position in both, and each one brings the turn that follows. A question in other words or another language can then reach its answer. The previous meeting in a series uses the same order. Each turn is prepared when it is confirmed during capture. In a finished meeting, the first question loads the model. If the model is unavailable, keyword search remains.

The `accessible_documents` view enforces PDF scope and session exclusions. Gemini retrieval also requires a grant for the session and document before ranking and limiting pages. Copies receive a new ID and a fresh permission choice. The provider rechecks the attachments used by both the current query and the proposal being refined, including on retries.

macOS identifies nouns in the question locally. FTS5 and a second query through the same permission view shortlist at most 20 pages in total. The bundled E5 encoder compares up to 48 spans without a network request. The in-memory cache holds up to 4,096 passage vectors keyed by content hash. It has no document identifiers, raw text or queries. A cache hit requires re-reading that exact text with current permissions. Keyword search remains available if the model cannot load.

In Interview mode, `memory/pdf_search.rs` distinguishes field lookups from calculations across sources. It ranks up to three primary passages by topic, word proximity and document role. It can add two supporting passages. A sixth requires at least three files with a maximum of two passages each. A seventh or eighth also requires four files and additional evidence of relevance. Direct lookups have a combined limit of 4,200 characters. Comparisons requiring synthesis allow up to 7,200. The search checks the association between subject, value and unit before expanding a passage. The selected turn stays first in anchored replies. A filename can guide ranking. Claims must be backed by authorized text. [Interview PDF retrieval](pdf-retrieval.en.md).

An Interview question answered by a cloud provider, whether typed or detected by Auto-Answer, completes that search with `pdf_search::complete`. If the authorized PDFs of the meeting add up to at most 60 pages and 60,000 characters, they are sent whole. Larger sets fill that same size: the pages already found, then the short documents whole, up to half of it, and then the pages that full-text search ranks first. PDFs from earlier meetings are unchanged. The prompt asks the model to decide first what is being asked. Questions about the trade are answered from general knowledge, and only facts about the candidate, the job or a project require a citation. `language_rule` in `providers/flash_code.rs` names the answer language from the question, even when the documents use another one.

`local_context/` retrieves FTS5 candidates separately from authorized notes and repositories. It keeps partial results when a search times out or fails. If a repository has a current Graphify graph, it follows relationships to locate code. It verifies citations against the current file and uses FTS5 if the graph is missing or stale. [Local context design](local-context-design.en.md).

When time remains in a manual query’s 400 ms budget, `local_context/supplement.rs` checks for missing implementations, helpers and rules in another language. It searches within the original grants and verifies the revision on disk before adding a citation. Up to one Git passage and one note may be added within the eight-source cap. The [English–Spanish dictionary](licenses/NOTICE-WordNet.txt) works offline. Translations are search hints only. Citations retain their original text. [Retrieval checks in Spanish](validacion-recuperacion-tecnica.md).

### Gemini Flash code questions

`providers/flash_code.rs` distinguishes tracing an execution from proposing a change. The question comes last, separate from code and notes, which are treated as untrusted data. `memory/technical.rs` can build a guide to symbols and calls. Structured requests omit the full guide. When sources are combined, `local_context/completion.rs` completes the ones already chosen. It sends short files and notes whole. The function named in the question, or the best match, arrives with its whole body up to 4,000 characters, even when its signature takes several lines. It then adds the definitions that code uses from its own file and from JavaScript or TypeScript imports, values first and then types. It follows relative paths, the `paths` and `baseUrl` of the closest `tsconfig.json` or `jsconfig.json`, and up to three index files that pass a name on. It adds up to six passages for the leading function, or four for the rest, within the eight-source cap, the same deadline and the same grants. If the list is full, the last match from an unrelated file gives up its place. It also follows packages of the same repository by the name in their `package.json`. In other languages, `local_context/definitions.rs` looks for the declaration of each name the function uses, first in its own file and then in the rest of the source, and skips it when several are equally likely. If the search misses the function that the question names, it is looked up by name and up to two are accepted. A question about tests adds up to three tests that call the function or, if there are none, the table of cases in its folder. `build` folders are read when Git tracks them. When a question describes code of a large repository without naming anything, `providers/search_terms.rs` first asks Gemini Flash-Lite for up to twelve words that the code could use. That request carries only the question, is tried once and waits 2.5 seconds at most. The search then runs again on the Mac with those words. If several pieces belong to one file of up to 4,000 characters, the whole file is sent. If it fails, the first results stand. A turn that names a function or describes code gets the same sources as a written question, in Auto-Answer too. The log keeps it in `textTiming.termSearch`. Excerpts aligned to an enclosing function use that function’s name. As of 0.1.59, the client retains keys for potential helper definitions in authorized passages from the same repository and marks import-only excerpts. It checks the candidate call before linking keys. Structured requests use LOW thinking for both Gemini 3.5 and 3.1 Flash-Lite. They ask for Markdown spans and fenced code blocks. The reader keeps separate examples and line breaks without changing saved text or references. Routing separates a general formula subject to constraints from a calculation and a proposed change from an existing implementation. Asking for a new test preserves production code retrieval. A request to compare results against a guideline can retain the note even when it also asks for current behavior. Detailed answers retain their own budget. The client deducts time since headers arrived from the 503 delay, including errors inside a stream. `providers/code_answer.rs` splits each authorized source, up to 4,000 characters for Git and 1,600 for notes and transcript, into up to four verbatim passages with request-specific identifiers.

This path requires Flash-Lite, a manual code question in Brief or Standard mode, Git excerpts and optional Markdown notes. It excludes requests with a selected turn, a brief, a previous exchange, other sources or a factual lookup. In revision 24, the request separates Git behavior (`actual`), documented rules (`decisions`) and missing facts (`missing`). In a trace, every cited rule requires `outcomes` to apply the rule to each case, including those where the code agrees. When a question requests a change and a test, both are required. The request reserves `actual` for the original calculation and `verification` for corrected results. The `goal` field captures the requirements and `proposal` describes the change. The schema only includes `witness` for a change that also requests a test. Strings should use parentheses for numeric lists. Measurement plans include `missing` even if the answer is an empty string.

The reader never runs or evaluates code. `providers/code_answer/declaration.rs` recognizes the signature and return of a short JS or TS function to check the result type, stated numeric limits and some direct violations of cost, number of passes, order or mutation. It abstains when the shape is ambiguous.

The stream can preview an initial passage with a Git citation after validating that passage and checking access again. Partial JSON remains hidden. Retries clear drafts and the app never saves them. The app records `citedPreviewMs` separately from the first text received from Gemini and the completed answer.

Rust waits for `STOP`, rechecks sources and validates references by type before delivering the final answer. It rejects embedded references and distinguishes ambiguous numeric groups (`inline_numeric_group`). These checks cannot establish the correctness of every claim. `providers/request_stats.rs` measures bytes in the JSON body, its components and the output, and counts sources and passages. Size metrics exclude content. Decoded parts need not add up to the serialized body size.

Up to 0.1.76 a local evaluator calculated the results of simple functions. Revision 79 removed it to simplify how answers are read.

If the question also asks which inputs are needed or missing, selection retains linked notes. The reader continues to check citations against the original passages. Internal revision 66 asks for an exact replacement and the expected outputs for every example, including unchanged results.

0.1.74 stops inferring from the wording whether a question needs notes. `select_technical_sources` drops a note only when another one is tied to the code or `excludes_notes` finds an express request. With a note, `flash_code.rs` always adds `COMPARE`, and `ANSWER_EACH` asks for every question to be answered. Any change to selection or instructions is measured first with `offline_question_bank`, 40 questions written by an independent session, and with `offline_answer_replay` over stored answers.

0.1.73 asks for the limit in the note before the required results of a test. `contradicts_own_limit` in `contracts.rs` rejects the answer if those results follow neither the limit it states nor its opposite. An express answer to yes or no questions is requested in traces and explanations, not in changes with fixed fields.

0.1.72 adds `RULE_IN_FORCE` to explanations and requirements that have both code and notes: the rule in force is the one in the note. `you_would` in `objectives.rs` recognizes any Spanish conditional verb in a request for tests, so no code change is demanded.

0.1.71 lets the description of current behavior cite the note if it only states which part of the rule the code lacks. `restates_rule` in `fields.rs` requires an omission cue, and every amount and term must appear in the note.

From 0.1.77 (revision 80), manual technical answers in Standard use MEDIUM thinking and a limit of 4,096 tokens shared by reasoning and answer. Brief, Auto-Answer, the structured reply and a short read of a single implementation keep LOW. From revision 81 the length of an excerpt does not change the format. The structured reply remains for excerpts without readable text to cite.

`fields.rs` accepts repeated example headings for distinct inputs. A final comparison in the current behavior section can cite the sole requested rule when the code already has its own citation.

### Providers and context

Ollama receives requests over loopback. Gemini Flash uses HTTPS with SSE and reuses the query HTTP client for the lifetime of the process. The metrics record local preparation time, when the request was sent, when headers and the first text arrived, when response reading ended for each attempt, and counts of excerpts and citations by type. `responseReadEndMs` marks the return of the reader, including stream errors. Cancelled or skipped reads omit this field. For structured technical answers, `verificationMs` measures local verification duration. Persistence follows this audit. The time to headers includes transport and time spent waiting for the endpoint. Gemini Live opens a WebSocket per request. The backend uses the provider and model saved for the meeting. It checks audio permission before every Live request and cancels pending work when the permission is revoked. Local excerpts and full transcripts for summaries have separate permissions. [Provider setup and data](whisperbuddy.en.md#answer-providers-and-permissions).

When answering from a line, the selected turn remains the first citation and context can include up to four preceding turns from both tracks within the previous 40 seconds. Their combined text guides the search across the meeting, PDFs, and authorized sources. The answer length setting adjusts instructions for each provider and sets the output limit for text answers from Flash and Ollama.

The assistant suggests how to contribute to the conversation. A proposal starts with a position the user can express and can explain a technical mechanism, its risks, and how to verify it. It drafts questions for participants on request. Typed, turn-anchored, and automatic generative queries share this instruction.

For factual queries with Ollama and explicit questions about past decisions with Flash-Lite, `providers/factual.rs` requests a short list of identifiers. Rust validates the identifiers against the retrieved sources and builds citations using the original text. When a question concerns an agreement and a proposal, it can also include the proposal turn if the relationship is clear. For proposals about concurrent inserts where the evidence identifies the PostgreSQL mechanism, `providers/technical.rs` uses a verified local answer to explain the conflict and which row is returned. A follow-up question can retrieve a turn cited in the previous answer from the same meeting by ID.

`autoAnswer.ts` waits for the confirmed remote turn and filters questions quoted in a story when the same turn gives the outcome. `providers.rs` saves each displayed final answer with verified citations, including references grouped in the same brackets. `wb_answers` retrieves answer history and checks the current citation permissions.

`summary.rs` extracts evidence-backed points and combines them across all chunks. The synthesis keeps the exact wording that supports each commitment and can add a second citation to identify the object of an action when the reference is clear. Suggested classifications are part of the draft. Transcript reviews remain in SQLite.

### Flash retries and availability

The default text model is `gemini-3.5-flash-lite`. Since 0.1.57, users can select `gemini-3.1-flash-lite` with the same structured path. A 503 without a cooldown displays “Gemini is temporarily unavailable (503). Try again in a few seconds.” `Workspace.tsx` recognizes `(503)` and offers a switch from 3.5 to 3.1 or from any other Flash model to 3.5 if the failed model is still selected. The explicit choice applies only to that meeting. **Retry** is a separate action. Questions scoped to selected files require selecting those files again.

- **Transport.** `providers.rs` retries with the same model and rechecks permissions. HTTP or SSE errors 500, 502, 503 and 504 allow up to two retries, after 500 and 1,000 ms plus 0–125 ms of jitter. A 429 signals a usage limit and requires `Retry-After` for a retry. The longer delay applies. Delays over 2 s are ineligible, and more than 2 s of the 45 s deadline must remain after the delay. Failed drafts are cleared.
- **Structured code in 0.1.62.** At most one retry, never for 429. Elapsed time plus the delay must be under 2,150 ms for an HTTP or SSE 503, or under 908 ms for other eligible failures. As of 0.1.70, a later 503 is also retried if more than 2 s of the 45 s deadline remain after the delay. Any partial content from the previous attempt is discarded. The budget is checked again after waiting. The 5 s target guides retry decisions. An ongoing generation can take longer.
- **Cooldown since 0.1.57.** `providers/availability.rs` tracks manual and automatic Flash queries by model in memory, up to 32 models per process. Two consecutive queries ending in 503 trigger a 30 s pause. In 0.1.69 two consecutive 503 responses to the same query also count, including errors inside an HTTP 200 stream. The first failure expires 5 min after its waiting period. A different outcome breaks the streak. Any remaining `Retry-After` applies even on the first 503. During a pause, new sends and retries are blocked with “Gemini is unavailable (503). Wait {n} s or switch models.” The wait is rounded up to whole seconds. The pause excludes summaries and Gemini Live.

## Persistence and integrations

`integrations_macos.m` takes one usable frame of the content selected in the ScreenCaptureKit picker, then stops the capture. Only that frame is converted to PNG for the preview. The app creates the attachment and performs OCR when the user confirms the preview. [Screenshot workflow](integrations.en.md#attach-a-screenshot).

Local data lives in `~/Library/Application Support/com.orlandohurtado.whisperbuddy/`.

- `meetings.sqlite3` (schema 13) stores meetings, their groups and calendar occurrences when known, session setup, turns, gaps, PDFs, session grants, and screenshots with their OCR. It also stores the summary draft and its previous revision, answers with citation references, and the `segment_fts` and `page_fts` indexes.
- `local-context.sqlite3` (schema 3) stores local source excerpts, permissions, and session exclusions. Grant selection precedes FTS5 retrieval. Each path is indexed once. Meeting and profile permissions for the same path share a `root_id`. After the first pass on startup, refresh skips files whose size and timestamps have not changed. Git state is reused until `HEAD`, the index, or the branch changes. One instance coordinates writes to source links and index updates. Scanning stays outside transactions.
- `models/` holds downloaded models, and `recordings/<id>/` holds the WAV tracks users choose to keep.
- The Keychain can hold encrypted keys and tokens. Gemini also supports a file protected with Argon2id and XChaCha20-Poly1305 that the user unlocks with a password for the current run. In locally signed builds, a stable signed helper holds the Gemini key. The app and helper verify each other's signatures and communicate over private pipes. Settings offers an explicit migration of the old item. The helper keeps its fingerprint across app updates so Keychain permission remains valid.

`integrations_macos.m` uses PDFKit and Vision for PDFs and OCR, EventKit to read the calendar, and ScreenCaptureKit for the screen picker. The optional private archive in `deploy/` receives only meetings published from the app. [Integrations](integrations.en.md) · [Mac backups](whisperbuddy.en.md#data-and-backups) · [Private archive](self-hosted.en.md).

Deletion commits the removal of the session first and records pending cleanup. The local index revokes the session's permissions and removes fragments for paths with no permissions left. If at least 5,000 fragments are removed, FTS5 is rebuilt in the same transaction. Cleanup then removes the session's own files. If interrupted, the app retries cleanup at startup. [Deletion validation](validacion-mac-0.1.44.en.md).

## Desktop updates

`Updates.tsx` checks the latest stable release when the library mounts and records the local opt-out in `whisperbuddy.updates.disabled`. The app passes only the selected version to the install command. `updates.rs` queries GitHub again, checks the release assets and restricts destinations to fixed repository paths. Private and custom-signed builds stay on the manual path.

The native Tauri updater requires both an archive signature and a signed version. A mutex prevents concurrent installations. The app checks capture state before downloading and blocks new capture starts during the bundle swap and restart request. [Distribution and rehearsal](DEVELOPMENT.en.md#prepare-community-updates).

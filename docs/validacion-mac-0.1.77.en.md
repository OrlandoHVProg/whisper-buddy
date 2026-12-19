# WhisperBuddy 0.1.77 · Mac

2026-12-19 · Apple Silicon · macOS 14.2+ · [Español](validacion-mac-0.1.77.md)

Brings together the changes made since [0.1.76](validacion-mac-0.1.76.en.md). The assistant uses internal revision 80.

## What changes

- **Meeting search.** The closest turns by words and by meaning are merged, also across languages. Each one brings the turn that follows. It uses the E5 model bundled with the app, offline.
- **Auto-Answer.** English statements that only begin with a question word are no longer treated as questions. It recognizes questions with repeated words, a final preposition or a closing phrase.
- **Technical answers.** In Standard, typed questions to `gemini-3.5-flash-lite` use medium thinking and up to 4,096 tokens. Brief and Auto-Answer keep low. [Architecture](ARCHITECTURE.en.md)
- **Profile sources.** A new PDF or source joins only the session where it is added.
- **Local calculation.** The evaluator that calculated results of simple functions has been removed.

## What was checked

- 612 Rust tests passed (37 ignored by default, three of which were run separately), 31 Python, 210 Vitest and the six interface scripts in Chrome with a simulated native bridge.
- In the 810-question audit, requests kept the 2,466 expected passages. This is an offline check of the sources sent, not of generated answers.
- The signed package was installed and started on a Mac with its history intact.

## Limits

- A Standard technical answer takes a few seconds longer than Brief. During a call, choose Brief if you need the first sentence as soon as possible.
- In a finished meeting, the first question takes about 3 s longer while the search model loads.
- The DMG is ad hoc signed and not notarized by Apple.

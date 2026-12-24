# WhisperBuddy 0.1.79 · Mac

2026-12-24 · Apple Silicon · macOS 14.2+ · [Español](validacion-mac-0.1.79.md)

Brings together the changes made since [0.1.78](validacion-mac-0.1.78.en.md). The assistant uses internal revision 87.

## What changes

- **Interview notes.** With Gemini Flash, a model reads the authorized documents once and marks in each sentence what the interviewer should not know. Anything left undecided is treated as private. [Architecture](ARCHITECTURE.en.md)
- **What stays private.** The screen shows those marks and saves your changes on the Mac, for that interview only. They come before what Gemini marks. [Interface guide](interface.en.md)
- **Model that reads the notes.** Gemini 3.5 Flash-Lite or Gemini 4 Hydrogen, apart from the response model. If Hydrogen is unavailable, Flash-Lite reads and the app says so.
- **Read notes before starting.** It is a separate permission and starts off. It sends the whole previous conversation and note folders of up to 40 files.
- **Documents.** They are sent whole up to 300,000 characters, about 140 pages. In larger sets, the order combines words and meaning, which is computed on the Mac.
- **Waiting.** If Gemini has not started to answer in 5 or 10 seconds, depending on the thinking level, a second request goes out and the first one to arrive answers.
- **Scanned PDFs.** If the fast text recognition fails, the page is read on the CPU.
- **Cleanup.** Finished experiments, rules written for single cases and test material no longer in use are removed.

## What was checked

- 649 Rust tests passed (33 ignored by default), 31 Python, 217 Vitest and the six interface scripts in Chrome with a simulated native bridge.
- In the 810-question audit, requests kept the 2,466 expected passages. This is an offline check of the sources sent, not of generated answers.
- The signed package was installed and started on a Mac with its history intact.

## Limits

- Separating what is private is a help, not a guarantee. Go through the marks and each answer before you say it, and do not authorize a PDF that Gemini should not read.
- Without **Read notes before starting**, only excerpts of the previous conversation and Obsidian are used.
- Gemini 4 Hydrogen takes longer to read and has fewer free readings a day.
- Once opened with this version, the history cannot be used with 0.1.78. [Data and backups](whisperbuddy.en.md#data-and-backups)
- The DMG is ad hoc signed and not notarized by Apple.

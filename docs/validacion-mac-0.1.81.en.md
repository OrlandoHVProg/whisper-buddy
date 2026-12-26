# WhisperBuddy 0.1.81 · Mac

2026-12-26 · Apple Silicon · macOS 14.2+ · [Español](validacion-mac-0.1.81.md)

Brings together the changes made since [0.1.80](validacion-mac-0.1.80.en.md). The assistant uses internal revision 93.

## What changes

- **Earlier session in an interview.** What another person asks or remarks right before or after a private sentence is set apart with it, because it gives that sentence away. The microphone track tells who the candidate is. This covers what Gemini reads together. With **Read notes before starting** it reads the conversation ahead, within the size limits, and otherwise the excerpts that each answer uses. If you hide a sentence yourself, decide about the ones around it too. [Architecture](ARCHITECTURE.en.md)
- **Notes inside a repository.** In an interview, the texts of a repository (`.md`, `.txt`, `.rst` and README) get the same reading and the same decisions as the note of a linked folder as soon as an answer uses them. **Read notes before starting** does not read them ahead. Only the other files, such as code, configuration or data, leave a repository whole.
- **Files left out.** They count by their name and by their place on the disk. Git can keep another case or another way to write accents.

## What was checked

- 680 Rust tests passed (33 ignored by default), 31 Python, 217 Vitest and the six interface scripts in Chrome with a simulated native bridge.
- In the 810-question audit, requests kept the 2,466 expected passages. This is an offline check of the sources sent, not of generated answers.
- The history stays at schema 16 and the local sources index at 4.
- The signed package was installed and started on a Mac with the history intact.

## Limits

- With **Whole files**, Gemini may receive files that you don't mention. Use it only for folders that may leave the Mac.
- Without that permission, a question in one language may not find notes written in another.
- Setting apart what is private is a help, not a guarantee. Check each answer before saying it.
- Answers can contain mistakes. Open the citations before relying on them.
- The DMG is ad hoc signed and not notarized by Apple.

# WhisperBuddy 0.1.82 · Mac

2027-01-02 · Apple Silicon · macOS 14.2+ · [Español](validacion-mac-0.1.82.md)

Brings together the changes made since [0.1.81](validacion-mac-0.1.81.en.md). The assistant uses internal revision 95.

## What changes

- **Questions answered from notes.** A written question that only finds Obsidian notes has its own instruction and the same level of reasoning as one about code. This is decided once everything that is sent is known: if code from a source with **Whole files** follows the notes, the question keeps its usual route, which already reasons. If the question combines notes and conversation, the model reasons too, except in brief answers. [Architecture](ARCHITECTURE.en.md)
- **Reading ahead in an interview.** If there are notes or an earlier conversation that Gemini Flash may receive, the app asks during setup whether it may read them in full. The interview is not created without an answer. You can change it later in **Read notes before starting**. [Interface](interface.en.md)
- **"Ignore the notes".** The request holds in any written question, also with conversation, with **Whole files** and in every answer length. The notes that you choose for that question stay.
- **Notes of a repository in an interview.** A README or another text of a repository counts as a note, and an answer about code recalls that some notes are not to be told.
- **Answers without citations.** A finished answer about code or notes that cites nothing is shown with its notice. A citation that matches no source is still rejected, also with a space after the bracket.

## What was checked

- 686 Rust tests passed (33 ignored by default), 31 Python, 218 Vitest and the six interface scripts in Chrome with a simulated native bridge.
- In the 810-question audit, requests kept the 2,466 expected passages. This is an offline check of the sources sent, not of generated answers.
- The history stays at schema 16 and the local sources index at 4.
- The signed package was installed and started on a Mac with the history intact.

## Limits

- With **Whole files**, Gemini may receive files that you don't mention. Use it only for folders that may leave the Mac.
- Without that permission, the answer relies on the excerpts that the search finds. It may miss a note, above all one written in another language.
- Setting apart what is private is a help, not a guarantee. Check each answer before saying it.
- Answers can contain mistakes. Open the citations before relying on them.
- The DMG is ad hoc signed and not notarized by Apple.

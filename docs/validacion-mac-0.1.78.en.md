# WhisperBuddy 0.1.78 · Mac

2026-12-20 · Apple Silicon · macOS 14.2+ · [Español](validacion-mac-0.1.78.md)

Brings together the changes made since [0.1.77](validacion-mac-0.1.77.en.md). The assistant uses internal revision 85.

## What changes

- **Interviews with PDFs.** Small sets are sent whole. Larger sets add the pages closest to the question. Standard uses medium thinking and up to 4,096 tokens with `gemini-3.5-flash-lite`. Brief and Auto-Answer keep low.
- **Code.** Whole functions, the definitions they import and related tests are sent, in more languages. If the question describes code without naming it, a short request to Gemini proposes search words. It carries only the question, and the search is repeated on the Mac. [Architecture](ARCHITECTURE.en.md)
- **Language.** The app detects on the Mac whether the question is in Spanish or English and asks for the answer in that language.
- **Auto-Answer.** Spoken questions about code use the same sources as typed ones. A general answer without a citation is shown with its notice.

## What was checked

- 638 Rust tests passed (38 ignored by default, three of which were run separately), 31 Python, 210 Vitest and the six interface scripts in Chrome with a simulated native bridge.
- In the 810-question audit, requests kept the 2,466 expected passages. This is an offline check of the sources sent, not of generated answers.
- The signed package was installed and started on a Mac with its history intact.

## Limits

- A Standard answer takes a few seconds longer than Brief. During a call, choose Brief if you need the first sentence as soon as possible.
- Gemini receives the preparation notes you attach to an interview and can use any detail in them. Leave out what you do not want mentioned.
- The DMG is ad hoc signed and not notarized by Apple.

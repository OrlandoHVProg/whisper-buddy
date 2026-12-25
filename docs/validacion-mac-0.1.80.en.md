# WhisperBuddy 0.1.80 · Mac

2026-12-25 · Apple Silicon · macOS 14.2+ · [Español](validacion-mac-0.1.80.md)

Brings together the changes made since [0.1.79](validacion-mac-0.1.79.en.md). The assistant uses internal revision 90.

## What changes

- **Whole files.** It is a separate permission from sending to the cloud, and it starts off. With Gemini Flash, entire files are added after the chosen sources, up to about 150,000 characters. If not everything fits, the files that were found go, with the ones related to them. [Architecture](ARCHITECTURE.en.md)
- **Sources that were already linked.** They keep sending excerpts. When the library opens, the app asks once about each folder allowed in the cloud, with none selected beforehand.
- **Interviews.** This permission does not send your notes whole, even if a linked repository holds them too. **Read notes before starting** does that, after setting apart what is private.
- **Answers based on notes.** A written question about people, agreements or texts can be answered with the notes alone. The answer says that the code was not checked.
- **Notes in large repositories.** The second search keeps the notes that the first one found.
- **Search words.** The request that comes before the answer uses the least reasoning available and is repeated if it is slow, within the same 2.5 seconds.
- **Room for the answer.** With Flash-Lite, the reasoning and the answer to a question about code share 8,192 tokens in Standard, instead of 4,096.
- **Index updates.** After a commit, the files with the same text keep their passages. A non-ASCII symbol next to a parenthesis no longer stops a repository from being read.

## What was checked

- 676 Rust tests passed (33 ignored by default), 31 Python, 217 Vitest and the six interface scripts in Chrome with a simulated native bridge.
- In the 810-question audit, requests kept the 2,466 expected passages. This is an offline check of the sources sent, not of generated answers.
- The index moved from schema 3 to 4 without losing sources or passages, and no source got the new permission without an answer to the question.
- The signed package was installed and started on a Mac with its history intact.

## Limits

- With **Whole files**, Gemini may receive files that you don't mention. Use it only for folders that may leave the Mac.
- Without that permission, a question in one language may miss notes written in another.
- Answers can contain mistakes. Open the citations before relying on them.
- The local sources index cannot be used with 0.1.79. To go back to it, restore your [copy of the data](whisperbuddy.en.md#data-and-backups) too.
- The DMG is ad hoc signed and not notarized by Apple.

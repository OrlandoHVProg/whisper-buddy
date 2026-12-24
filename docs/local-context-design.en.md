# Local Markdown and Git context

[Español](local-context-design.md)

From **Local sources**, WhisperBuddy indexes Markdown files and folders and Git repositories. Each citation points to a note section or a range of code lines.

## Permissions

Link a path to a meeting or profile. Each link has one permission to send excerpts to cloud providers and a separate one to send entire files. The index and permissions stay on your Mac. With Ollama, the assistant can use every active link for the meeting. With Gemini, it filters sources before searching and checks permission again before sending context. Revoking a link or editing a source updates which citations are available.

In **Local sources**, you can check indexing status and refresh the index. You can choose any folder of `.md` files, including an Obsidian vault, and any repository you have cloned. [User guide](whisperbuddy.en.md#use-markdown-notes-and-git-repositories).

## Retrieval

In 0.1.50, `semantic.rs` supplements FTS5 with a sparse representation of operations in Spanish and English. It runs locally. No embedding service receives the index. A standard manual Flash request can use up to eight sources in total, shared with the meeting. Short excerpts from a helper or a matching decision can fill spare slots. Searches anchored to a turn still use at most three local excerpts. Each excerpt retains its own authorization, revision and line range. An incomplete match can still miss a helper or a policy. [Measured limitations](validacion-mac-0.1.50.en.md).

| Source | Unit | Citation |
| --- | --- | --- |
| Transcript | Confirmed turn and nearby turns | Timestamp and speaker if available |
| PDF | Page extracted with PDFKit or Vision OCR | Physical page number |
| Markdown | Note split by headings, with links and aliases | Note and section |
| Git | Code or documentation excerpt, with path and symbols when available | File, line range, and revision |

SQLite FTS5 searches passages by term and uses related terms in both languages. When you request a reply to a turn, that turn provides the search topic and keeps the first citation. Each source type can use a small in-memory index. Git tries exact terms before widening the search to prefixes. Notes and code share a 400 ms search deadline. If it expires, the assistant keeps passages it has already checked. **Details** shows how much context the provider received from each source type. Open a citation to see the retrieved passage. Flash receives up to 1,600 characters of text per reference. The cited line range can include more text.

In 0.1.49 refresh older repositories to index the words in compound identifiers and the enclosing routine. For descriptive questions the index considers up to 128 candidates per source type. It weighs distinct concepts, proximity and nearby declarations. These signals order the results. For behavior questions, the search recognizes SQL filters and gives more weight to a condition that complements the immediately preceding passage in the same file. It ranks authorized IDs first, then loads text and metadata only for the selected candidates. Both passages retain their original line ranges and are checked separately. It can return a third passage from one implementation file when it matches the question closely. Notes and test files keep the two-passage limit. Only verified passages can reach the provider. A source may be relevant even if the answer omits it. **Compare** flags missing citations by source type. Check each passage for the condition that actually governs the behavior.

**Clarify** and **Compare** search for the subject of the selected turn. With previous meeting context, available notes and code each get space for a passage. Compare asks the provider to separate the request, the documented requirement and the implementation. Check the revision and open the citations before resolving a discrepancy. Missing search results cannot establish that a feature is absent.

Refresh sources indexed by older versions to include omitted text. Lines over 1,450 characters are indexed in several passages with independent citations pointing to the same physical line. When looking for a caller, include the exact function name and, if possible, the file path. For example, try `Who calls retryInvoice in production?`.

Spanish questions can use type and collection names even when identifiers are in English. Ranking rewards concepts that occur together in an operation or adjacent asynchronous calls. Term frequencies come only from authorized candidates. To check a specific condition, include the module or function name and open the cited line. [Results on unseen questions](validacion-mac-0.1.49.en.md).

For a behavior question, search can follow a call to a declaration in the same repository. It considers up to 12 compound names, checks up to 32 definitions and may include one from the fourth position onward. The file contents and the grant must still be current. A name shared by multiple functions does not prove which implementation ran.

When the comment and declaration fit together in 42 lines and 1,450 characters, the citation can include the original lines documenting the function. Search skips this extension for fenced examples or ambiguous boundaries. Earlier saved citations keep their original ranges. Search runs on the Mac without requesting an additional model translation. Each source’s cloud permission still determines what Gemini can receive.

In per-source meeting searches, a verified code passage can expand to a short function, one adjacent helper it calls and nearby constants it uses. The range stays within the same file, 42 lines and 1,450 characters. This only applies to recognized top-level declarations in TypeScript, JavaScript and Rust. Ambiguous cases keep the original passage. Citations ending in `:routine1` recheck the file when opened. The app flags revision changes. Older citations retain their original ranges. A descriptive flow query can use this expansion if the graph yields no candidates for that repository. For manual Flash questions with code, the app filters the previous proposal by references to the topic, question length and shared terms. Short questions can still carry over a proposal after a topic change.

A new citation may include up to three lines of plain prose comments immediately above the function, for example to preserve currency units. Saved citations retain their original range. When comparing code and decisions, a note about a pending alternative may displace a secondary code result if it shares a topic with both the decision and the implementation. The combined shortlist still contains at most five passages before meeting context selection.

When several functions match, retrieval distinguishes initial values, guards, reads and state changes. For Rust it considers whether a method can mutate its receiver, whether it returns a value and whether an example illustrates the explanation. A direct callee in the same file can move up when its score is close to the leading results. Ranking uses authorized excerpts only.

When a local declaration splits a branch, a `:body1` citation can include the rest of the function from the same file. Its end must be unambiguous and the excerpt must fit within 42 lines and 1,450 characters. Older citations retain their original ranges. A `:file1` citation holds the whole file when it fits within 60 lines and 1,450 characters, and is verified again when opened. The engineering prompt asks for current behavior, a change and a test with an observable result. For retries it asks the model to distinguish pending work from completed operations.

Gemini Flash receives numbered references as data and the question in a separate final part. Code questions ask for the relevant branches, boundaries and units. Engineering requests ask for observed behavior with citations, a proposed mechanism and a test. Local diagnostics record the answer mode, instruction size, requested thinking level, output limit and whether a previous exchange was included. These fields contain no questions, excerpts or local paths.

Notes from the same file are kept, as are notes from the same folder that share at least three terms with the main note, even when they use another language. Files declaring what the chosen code uses are kept too, along with case tables named after it.

## Graphify and citation verification

In a repo with a compatible Graphify artifact, WhisperBuddy can follow relationships for architecture queries. The source must still match the revision described by the graph. When the graph is missing or stale, search continues with FTS5. The app checks citations against the current file before including an excerpt.

Project vocabulary can help Whisper Turbo spell terms correctly when a session uses a fixed language. WhisperBuddy builds vocabulary suggestions in the background from currently linked sources and applies them when confirming a spoken turn. [Architecture and persistence](ARCHITECTURE.en.md) · [Test with sample sources](validation.en.md#sources-and-permissions).

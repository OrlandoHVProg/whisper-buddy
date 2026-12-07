# WhisperBuddy 0.1.44 on macOS Apple Silicon

[Español](validacion-mac-0.1.44.md)

## Delete a session with a large index

In 0.1.43, deleting a fictitious session was committed in the meeting history and marked for cleanup. The dialog stayed on “Deleting…” while SQLite removed 87,501 fragments from 12,500 linked notes from FTS5 one by one. A process sample confirmed that the worker was still performing secure deletion on the index.

When at least 5,000 fragments are affected, 0.1.44 removes the index records and rebuilds FTS5 once in the same transaction. Sources with an active permission retain their excerpts and citations. The original notes and repositories stay outside the deleted index. The app resumes pending cleanup on startup. If cleanup fails after SQLite commits the deletion, the dialog queries the history again and shows the session's current status.

In an isolated SQLite index with the same configuration and 12,500 single-fragment files, removing the fragments individually took 4.69 s and rebuilding the index in bulk took 35 ms. Both paths preserved shared search matches and passed integrity checks. The app workflow was measured separately.

Opening the signed 0.1.44 build completed the pending cleanup from 0.1.43 in about 5 s. It removed the permission, index files, and pending-cleanup marker. The session stayed out of the history and FTS5 kept secure deletion enabled.

In a second native test, another fictitious session was deleted with 12,500 notes, 87,501 fragments, and one meeting-level permission. Times were measured from confirmation by polling SQLite every 100 ms.

| Check | Result |
| --- | --- |
| History | The session row disappeared at 124 ms. |
| Index | The permission and its indexed files were removed at 2.83 s. |
| Cleanup complete | The pending marker disappeared at 3.14 s. |
| Library | The deletion notice and working search were both visible when checked at 5.98 s. |
| Integrity | The fingerprints of all 54 unrelated permissions stayed the same. The names and contents of the 12,500 original notes matched their previous fingerprint. Both databases returned `ok` and FTS5 kept secure deletion enabled. |

## Build and tests

| Environment | Result |
| --- | --- |
| Rust on Apple Silicon | 189 tests passed in 6.31 s. The base suite excluded the 17 tests that require explicit opt-in. |
| TypeScript and Vitest | The build succeeded. 100 tests passed and one was skipped. |
| Chromium with simulated Tauri bridge | 16 checks passed. The interface distinguished a failure that leaves the session in place from pending cleanup after the session left the history. That case took 207 ms. |
| Installed package | arm64 DMG with the signing requirement and credential helper from the previous release. On launch, the SQLite schema was still version 12 and its integrity check returned `ok`. |

Validated DMG SHA-256 `55a07019b364a840f118a2ec7397cd0eb4952be6a2e36b43b4a54aaf941d99b7`.

## Reproduce the test

In a fictitious session, link a folder of notes as a source for that session and wait for indexing to complete. From the library, open **Delete session** and confirm. Check that the dialog closes, the fragments unique to that source are removed, and the notes, other sessions, and profile sources are preserved. Reopen the app and verify that the session is gone.

`cargo test --locked --lib deleting_a_meeting_with_a_large_index` checks a source exclusive to a session with more than 5,000 fragments and a shared source. It also checks foreign keys, FTS5 matches, and the secure-delete format. The [interface suite](validation.en.md#interface-with-fictitious-data) covers both possible outcomes of a deletion failure.

# WhisperBuddy 0.1.50 · Public release validation

[Español](validacion-mac-0.1.50.md) · 2026-12-13 · macOS Apple Silicon

Revision `03e9566` passed 415 Rust tests. The default run skipped 27, including five multilingual checks and the signed update test that passed separately. Local PDF retrieval is covered in the [interview PDF evaluation](pdf-retrieval.en.md).

## Changes and installation

This release includes the local changes from [0.1.49](validacion-mac-0.1.49.en.md). For JavaScript and TypeScript, individual excerpts can carry local reminders about array mutation, stable sorting, or rounding. The assistant separates code behavior from proposed changes and asks for a check using the inputs in the question. Local retrieval links related code and notes, with permission checks for each excerpt. Source numbers are clickable. Open the source to verify the claim.

Back up your data and quit the app before upgrading. For 0.1.48 and earlier, install the DMG once and refresh older repositories. The community build is ad hoc signed and not notarized. Future signed update packages are checked before installation. Custom-signed builds keep their own update process.

## Local retrieval test

On the same 170 known queries across four repositories, `4bf552a` found the target line in the first five results 138 times, against 134 for `50ac75c`. Difficult cases improved from 5/12 to 8/12. The meeting path with a current graph took 13.02 ms at the median and 19.02 ms at p95. The CLI returns five passages. This test does not measure manual expansion to eight or the quality of generated answers. Private source material is excluded.

On the three unseen `field` projects the separate local pilot recovered all 104 target lines for 30 questions in the top five, including 58 Git and 46 Markdown targets. The first three passages sufficed for 27 questions. Three required the fifth. The pilot repeats the lookup per expected reference to check its rank. This measures local retrieval only, independently of what Gemini receives or answers.

## Packaging and limitations

415 Rust tests passed and 27 were ignored. 189 frontend tests passed and one was skipped. The separate signed update round trip, native integrations, disk image integrity and package comparison passed. Local static analysis still reports 34 Clippy warnings. No Apple Developer subscription is required for this build. Verify calculations, concurrent updates and the precise scope of a rule before acting on an answer.

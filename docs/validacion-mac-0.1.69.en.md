# WhisperBuddy 0.1.69 · Mac

2026-12-17 · Apple Silicon · macOS 14.2+ · [Español](validacion-mac-0.1.69.md)

Version 0.1.69 ships internal assistant revision 67. Trial revision numbers refer to the request and response processing logic. They are separate from public app versions.

## Checks

- A local audit of 810 questions across 81 synthetic source pairs retained all 2,466 expected passages in the requests. [0.1.68](validacion-mac-0.1.68.en.md) already had full coverage.
- We replayed 1,659 responses in two modes. Revision 67 retained the labeled positives that revision 66 accepted. In both modes it recovered a valid response about an omitted charge and blocked a partial answer. These are two distinct cases across 3,318 replays.
- 638 Rust tests, three additional technical suites, 31 Python tests and 199 frontend tests passed. The signed updater test used a local server and included a tampered package and an incorrect version.
- We mounted the community DMG read-only and checked the ad hoc signature, version, architecture, permissions, resources and executable against the build. Native tests covered text and scanned PDFs.

## Interpreting the results

Coverage measures the information sent to the model. Replay measures how the app handles a fixed response. Neither measures the accuracy or latency of a new generation. Expression checks cover supported operations and do not execute repository code.

The [paired trials of revisions 57, 66 and 67](ingenieria-67-20261217.md) include all failed attempts. Gemini returned a 503 for both sides of the first pair comparing 57 with 67. The results cannot establish an online accuracy gain for 67 or confirm the target of 24/30 correct, cited answers saved in under five seconds in each of two consecutive sets. [Earlier comparisons](ingenieria-57-64-20261217.md)

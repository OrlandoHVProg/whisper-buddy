# WhisperBuddy 0.1.45 on Apple Silicon macOS

[Español](validacion-mac-0.1.45.md)

## Call controls

Confirmed turns during a call show two buttons. The speech bubble with an arrow asks the assistant for a suggestion anchored to that line and its context. The pencil opens editing for the text, speaker, and classification used in the minutes. Each button has a tooltip and an accessible name that includes the timestamp.

On the floating toolbar, the light bulb shows or hides Assistant. The ⌘⇧J shortcut and the activity indicator remain available. Assistant and Transcript can open separately.

## Fictitious-data tests

| Check | Result | Time |
|---|---|---:|
| Request a suggestion from a line | Icons and tooltips are visible. The keyboard activates the suggestion. Replies from microphone and remote audio cite the selected turn | 458 ms |
| Edit a turn | Enter on the pencil opens the editor. It saves the decision and proposal with different classifications and returns focus to the button | 198 ms |
| Floating toolbar | Unlabeled light bulb at 690 and 510 px, independent panels, and the same shortcut. Both turn actions appear in the split panel | 9.38 s |
| Interface suite | 53 Chromium cases with a simulated Tauri bridge and 7 additional interface flows | 60.85 s for the first suite |

TypeScript compiled successfully. Vitest passed 100 tests, with one skipped. Rust passed 189 tests on Apple Silicon, with 17 opt-in tests outside the base suite. The [reproducible interface suite](validation.en.md#interface-with-fictitious-data) generates `whisperbuddy-ui-floating-turn-actions-simulated.png`.

## Mac installation

The arm64 DMG passed image verification, matched the previous release's signature requirement, and included the required license notices. We backed up the history database and the previous bundle. The first 0.1.45 window appeared in 1.07 s. History counts matched the backup and the SQLite integrity check returned `ok`.

SHA-256 of the validated DMG: `9688e4d0569dd8cea0e684b541c1587266e9b281f454e61a6115de7bbe8e58e3`.

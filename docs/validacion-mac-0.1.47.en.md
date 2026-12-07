# WhisperBuddy 0.1.47

[Español](validacion-mac-0.1.47.md)

## Interface language

The app follows the first supported language in macOS. You can choose **System**, **Español**, or **English** in **Settings → Appearance → Interface language**. The app defaults to English if neither language appears in your system preferences. Your choice is saved across launches, and you can change it during a meeting.

Choose the transcription language during session setup. Saved turns and citations keep their original content. The app's controls, notices, and dialogs use the interface language. macOS permission prompts follow the system settings and the translations included in the bundle.

## Results

| Check | Result |
| --- | --- |
| Automatic language and persistence | The app launched in English with an English system locale. Switching to Spanish and back to English persisted across relaunch. |
| Capture and floating window | The interface language changed during a fictitious Spanish capture. The turn and its language were preserved. The English toolbar controls fit at 510 px. |
| Chromium with a simulated Tauri bridge | 55 general cases, including the two above, and 36 cases for sources, history, summary, and UX. |
| TypeScript and Vitest | Build passed. 100 tests passed and one was skipped. |
| Rust and AppKit on Apple Silicon | 191 Rust tests passed and 17 opt-in tests were outside the suite. Eight native integration cases passed, including switching languages for native errors. |

[Reproducible tests](validation.en.md#interface-with-fictitious-data) · [English user guide](whisperbuddy.en.md).

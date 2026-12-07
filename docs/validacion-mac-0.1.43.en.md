# WhisperBuddy 0.1.43 on Apple Silicon

[Español](validacion-mac-0.1.43.md)

Single-window screenshot test run on macOS 26.6.2 on 2026-12-02. The test window used a red background and the text “WhisperBuddy test window · 30 days”.

## Reproduce the failure

Version 0.1.42 received the test window filter from the native macOS picker. The screenshot manager rejected the image with code `-3801`, leaving the app without a preview. The isolated test harness reproduced the error with both ScreenCaptureKit image APIs after confirming the filter contained only the test window. macOS prompted for full screen and system audio recording access. The test left that permission disabled.

With the same picker and global permission disabled, `SCStream` returned a complete 500 × 312 px frame. Version 0.1.43 uses this path and stops capture as soon as it receives the frame. The window screenshot uses a separate capture from the meeting audio tracks. [ScreenCaptureKit content picker](https://developer.apple.com/videos/play/wwdc2023/10053/?time=1475).

## Select, attach, and reopen

The installed app listed **WhisperBuddy Screenshot Fixture** in the native picker. After selection, the preview showed the red background and test text. Once attached, Vision recognized “WhisperBuddy test window · 30 days”. Permission to send text to a remote provider stayed off. After returning to the library and reopening the same meeting, searching for the recognized text opened the attached image at 01:17. The first PNG measured 500 × 312 px.

The test repeated capture and attachment from the final DMG. The 500 × 312 px image kept its sRGB IEC61966-2.1 profile, used 17,284 bytes, and left remote sharing disabled. In a sample interview with an empty transcript and no linked sources, Ollama received an OCR excerpt and answered “30 days” with a citation to the screenshot at 00:00 in 1,006 ms. The first text arrived in 935 ms and local retrieval took 15 ms. The citation opened the image and still worked after reopening the meeting.

The test canceled another selection in the native picker. On a third selection, it opened the replacement preview and clicked **Discard**. The first attachment retained its ID, SHA-256 checksum, OCR text, and saved citation.

In a separate case, Ollama received the OCR with two transcript excerpts and five code excerpts. The 7.10 s request returned two code citations unrelated to the test window. The OCR stayed available and meeting search still opened the correct image.

## Final checks

| Environment | Result |
|---|---|
| TypeScript and Vitest | Build passed. 100 tests passed and 1 was skipped. |
| Rust on Apple Silicon | 188 passed in 10.92 s. The base suite excluded 17 opt-in tests. |
| Chromium with simulated Tauri bridge | The main flow passed in 57.82 s. It covered screenshot selection, discard, replacement, and opening citations. |
| Native harness with sample data | Seven cases passed. Screenshot OCR took 75.3 ms, scanned PDF OCR 353.1 ms, and calendar event serialization 44.1 ms. |
| Callback order and PNG conversion | Three targeted Objective-C checks. A frame arriving before capture start, cancellation before delayed start, and BGRA-to-PNG conversion preserved a single callback and the expected color. |
| Signed installation | The arm64 DMG kept its signing requirement and credential helper. The app opened with the SQLite database intact at schema 12. |

Validated DMG SHA-256 `9593fd6be16dbf72b9736fa6adc92fc85f1365177d0f5d81e3fcd2050caed690`.

## Repeat the test

Follow the [test window selection and attachment procedure](integrations.en.md#select-and-attach-a-test-window) in a sample meeting. Check the preview before confirming. Ask Local Ollama about the retention period shown in the window and follow the citation to the image. Reopen the meeting and verify the attachment persists. Check that canceling in the picker and discarding the preview both preserve the existing attachment.

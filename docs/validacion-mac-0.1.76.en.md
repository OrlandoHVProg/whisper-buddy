# WhisperBuddy 0.1.76 · Mac

2026-12-18 · Apple Silicon · macOS 14.2+ · [Español](validacion-mac-0.1.76.md)

Brings together the changes made since [0.1.69](validacion-mac-0.1.69.en.md). The assistant uses internal revision 78.

## What changes

- **New meeting.** PDFs and sources saved to the profile appear unselected. "Set up another session" keeps those the original session used.
- **Library.** Meetings with one session and with several share the margin, the details line and the column of controls. The group shows the date of its latest session.
- **Header.** The library, meeting and capture screens share a 68 px bar. Progress notices float over the content.
- **Scrollbar.** The library, transcript, answers, meeting setup and Settings reserve its width (`scrollbar-gutter: stable`). With scrollbars always visible, content lost 13 px when one appeared.
- **Selectors.** All 22 are still `select` elements. Their list uses `appearance: base-select` and the app's colors. Choosing where to search in the library leaves the focus on the selector.
- **Technical answers.** Improvements to note selection, citations and instructions for code questions. [Architecture](ARCHITECTURE.en.md)
- **Gemini.** Code questions are retried once after a 503, even a late one, within the 45 s deadline.

## What was checked

- 654 Rust tests passed (36 ignored), 31 Python, 200 Vitest and the six interface scripts in Chrome with a simulated native bridge.
- In the 810-question audit, requests kept the 2,466 expected passages. This is an offline check of the sources sent, not of generated answers.
- In the WebKit of macOS 27.3, the library has the same width with and without a scrollbar. The list opens with mouse and keyboard, and Escape closes the list first and the dialog second.
- In the floating window at 510, 650 and 690 px wide, every provider in the list fits.
- In a local rehearsal, the updater rejected an altered file and a wrong version, then installed the signed package.

## Limits

- A new source saved to the profile is also added to the meetings that already exist in it. Only new meetings receive it unselected.
- Lists in the app's style were tested on macOS 27.3. Where WebKit does not support them, the system list opens.
- The DMG is ad hoc signed and not notarized by Apple.

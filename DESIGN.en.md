---
name: WhisperBuddy
description: Meeting assistant for macOS.
---

# WhisperBuddy design

[Español](DESIGN.md)

The library groups sessions, setup configures them in two steps, and the live view combines transcription and assistance. The floating window keeps the controls within reach and lets you collapse each panel. [Interface](docs/interface.en.md).

## Settings and live controls

Settings groups audio, transcription, the assistant, window and language, and publishing in a sidebar. Use the arrow keys to switch sections, Home or End to jump, Tab to enter the controls and Escape to return. The sidebar shows the default provider for new meetings. Selecting another provider to edit its model leaves that default unchanged.

In the floating window, the top bar keeps Reply, capture, pause and end within reach. With the assistant open, its selector shows the provider and the bar shows the channel or an outstanding permission. Closing the assistant brings the provider back to the bar.

## Reading answers

The assistant, floating panel and saved suggestions share a reader. Each example keeps its own line and grouped citations stay with the claim. When a technical proposal starts with cited facts, “From the sources” and “Proposal” separate the evidence from the recommendation. Short verification pairs appear on separate lines.

Inline expressions use the system monospace font. Code blocks preserve indentation and offer a “Copy code” action. At widths up to 380 px, code wraps visually without changing the copied text. Blocks labeled TypeScript, JavaScript, Python or Rust distinguish keywords, strings and comments.

## Appearance

The dark theme uses charcoal surfaces and lavender for selection, focus, and primary actions. Amber indicates issues. Coral marks recording and destructive actions. The floating window's background opacity setting ranges from 32% to 100%. The app respects the system's reduced transparency setting.

Instrument Sans is bundled under the SIL OFL. Timestamps use a monospaced font. Keep keyboard focus, track status, and citations visible. [Styles](src/whisperbuddy/workspace.css) · [Font license](docs/licenses/instrument-sans-OFL.txt).

In the library, the selected example and its quote show the same timestamp. Live timestamps use tabular figures and shortcuts sit in keycaps next to the button label. The floating panes share 15 px text, weight 450 and a line height of 1.42. An amber timestamp and a status label mark provisional text.

**Default provider** sets the assistant for new meetings. **Configure provider** lets you edit another provider without changing that default. Each PDF permission in setup identifies the file and its position for duplicate names.

## Motion

The library chevron rotates when you collapse a meeting. When you open a setup step or dialog with the pointer, its contents can shift up to 4 px. A new answer receives a 120 ms highlight while its card is visible. Focus, audio actions, and native controls respond immediately. CSS handles these transitions and disables motion when the system's reduced motion setting is on. [Interface](docs/interface.en.md).

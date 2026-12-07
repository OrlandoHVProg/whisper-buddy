---
name: WhisperBuddy
description: Meeting assistant for macOS.
---

# WhisperBuddy design

[Español](DESIGN.md)

The library groups sessions, setup configures them in two steps, and the live view combines transcription and assistance. The floating window keeps the controls within reach and lets you collapse each panel. [Interface](docs/interface.en.md).

## Appearance

The dark theme uses charcoal surfaces and lavender for selection, focus, and primary actions. Amber indicates issues. Coral marks recording and destructive actions. The floating window's background opacity setting ranges from 32% to 100%. The app respects the system's reduced transparency setting.

Instrument Sans is bundled under the SIL OFL. Timestamps use a monospaced font. Keep keyboard focus, track status, and citations visible. [Styles](src/whisperbuddy/workspace.css) · [Font license](docs/licenses/instrument-sans-OFL.txt).

## Motion

The library chevron rotates when you collapse a meeting. When you open a setup step or dialog with the pointer, its contents can shift up to 4 px. A new answer receives a 120 ms highlight while its card is visible. Focus, audio actions, and native controls respond immediately. CSS handles these transitions and disables motion when the system's reduced motion setting is on. [Interface](docs/interface.en.md).

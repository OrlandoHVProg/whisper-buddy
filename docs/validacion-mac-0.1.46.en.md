# WhisperBuddy 0.1.46

[Español](validacion-mac-0.1.46.md)

## Clean installation

A clean Apple Silicon checkout installed npm and Cargo dependencies with empty caches. The build retrieved ONNX Runtime from PyPI and verified its SHA-256 checksum. Parakeet Ultra and Whisper Turbo were available without credentials. [Build from source](DEVELOPMENT.en.md#build-from-a-clean-checkout) · [Install from the DMG](whisperbuddy.en.md#install-on-apple-silicon).

The arm64 DMG is ad hoc signed. The checks verified the disk image, the bundle's signature, the license notices, and loading the bundled ONNX Runtime library. The public build uses only public dependencies.

## Markdown sources

The test used both a regular notes folder and an Obsidian vault. Opening the source preserves its block link when the app recognizes a vault and uses the macOS text editor otherwise. Saving a note in a regular folder and in a vault produces the same Markdown. The checks confirmed that the vault configuration directory stays protected and that saving another revision preserves the prior file.

## Tests

| Check | Result |
| --- | --- |
| TypeScript and Vitest | Build passed. 100 tests passed and one was skipped. |
| Rust on Apple Silicon | 190 tests passed. The 17 opt-in tests were outside the base suite. |
| Chromium interface with a simulated Tauri bridge | 53 general cases with a fictitious 50-minute meeting and 29 targeted source, history, and summary cases passed. |
| Docker Compose from a checkout with restrictive permissions | Eight cases passed with test data, covering startup, authentication, persistence, backup, and restoration. |

[Reproducible tests](validation.en.md).

# WhisperBuddy

<img src="docs/media/whisperbuddy-banner.webp" alt="WhisperBuddy" width="100%">

WhisperBuddy is a meeting assistant for Apple Silicon Macs with an English and Spanish interface. It transcribes the microphone and the call audio separately in Spanish and English. Ask what the team agreed on or get a suggestion for what to say next. Citations link to a moment in the meeting, a PDF page, a Markdown note, or a line in a repository you authorized.

[Download for Mac](https://github.com/OrlandoHVProg/whisper-buddy/releases/latest) · [Detailed user guide](docs/whisperbuddy.en.md) · [Español](README.md) · [WhisperDev](https://whisperdev.es/)

## First meeting

1. On an **Apple Silicon Mac with macOS 14.2 or later**, download the DMG and drag **WhisperBuddy** into **Applications**. The build is ad hoc signed and unnotarized. See [installation and verification](docs/whisperbuddy.en.md#install-on-apple-silicon) or [build it from source](docs/whisperbuddy.en.md#build-and-verify).
2. WhisperBuddy follows your preferred macOS language. To select English yourself, open the settings icon and use **Appearance → Interface language → English**. This preference is independent of the transcription language.
3. Click **New meeting**, give it a name, and click **Continue**. Download **Parakeet Ultra** for Spanish and English or **Whisper Turbo** for a single language.
4. Select **Simulator** for example responses without credentials, or configure a provider in **Settings → Assistant**. Transcription runs on your Mac without an API key.
5. Click **Create meeting**, then **Start capture**. Grant microphone and system-audio permissions when macOS asks. **Reply ⌘↩** suggests a reply and **Float** opens the floating controls.
6. After the call, open **Summary** and save it as a PDF, a Markdown file, or a dated Markdown note in a folder. **Deliverables** includes the transcript, minutes, ticket drafts, and brief.

![WhisperBuddy session settings in English with bilingual transcription and local Ollama](docs/media/whisperbuddy-setup-en.webp)

*Session setup using a fictional meeting.*

| Provider | Setup |
| --- | --- |
| Ollama | Start [Ollama for macOS](https://docs.ollama.com/macos), run `ollama pull gemma3:4b`, then select **Local Ollama**. |
| Gemini Flash | Create your own key in [Google AI Studio](https://aistudio.google.com/apikey). Select **Gemini Flash · text**, paste your key, and click **Save**. |
| Gemini Live | Select **Gemini Live · audio** with your own key and allow recent audio for that meeting. |

[Back up your meetings](docs/whisperbuddy.en.md#data-and-backups) · [Run a private Docker archive](docs/whisperbuddy.en.md#run-an-optional-private-archive) · [Architecture (Spanish)](docs/ARCHITECTURE.md) · [Contributing (Spanish)](CONTRIBUTING.md).

WhisperBuddy is MIT-licensed and builds on NexQ v2.37.0. [License](LICENSE) · [Provenance](docs/provenance.md) · [Third-party notices](docs/licenses/README.md).

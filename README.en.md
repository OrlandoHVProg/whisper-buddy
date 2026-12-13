# WhisperBuddy

<img src="docs/media/whisperbuddy-banner.webp" alt="WhisperBuddy" width="100%">

WhisperBuddy is a meeting assistant for Apple Silicon Macs with an English and Spanish interface. It transcribes the microphone and the call audio separately in Spanish and English. Ask what the team agreed on or get a suggestion for what to say next. Citations link to a moment in the meeting, a PDF page, a Markdown note, or a line in a repository you authorized.

[Download for Mac](https://github.com/OrlandoHVProg/whisper-buddy/releases/latest) · [Detailed user guide](docs/whisperbuddy.en.md) · [Español](README.md) · [WhisperDev](https://whisperdev.es/)

[What's new in 0.1.48](docs/validacion-mac-0.1.48.en.md#before-upgrading) · [Tests and known limitations](docs/validacion-mac-0.1.48.en.md#release-results)

From 0.1.49, **Settings → Updates** lets you check GitHub for a new release or turn off startup checks. If you have 0.1.48 or earlier, install the new DMG once. [How to update](docs/whisperbuddy.en.md#update-whisperbuddy).

## First meeting

1. On an **Apple Silicon Mac with macOS 14.2 or later**, download the DMG and drag **WhisperBuddy** into **Applications**. The build is ad hoc signed and unnotarized. You can install it or build from source without a paid Apple developer membership. See [installation and verification](docs/whisperbuddy.en.md#install-on-apple-silicon) or [build it from source](docs/DEVELOPMENT.en.md).
2. WhisperBuddy follows your preferred macOS language. To select English yourself, open the settings icon and use **Window & language → Interface language → English**. This preference is independent of the transcription language.
3. Click **New meeting**, give it a name, and click **Continue**. Download **Parakeet Ultra** for Spanish and English or **Whisper Turbo** for a single language.
4. Select **Simulator** for example responses without credentials, or configure a provider in **Settings → Assistant**. Use **Default for new meetings** to keep Gemini Flash, Gemini Live or Ollama selected. Transcription runs on your Mac without an API key.
5. Click **Create and start capture**, or use **Create meeting** to check sources before recording. Grant microphone and system-audio permissions when macOS asks. **Reply ⌘↩** suggests a reply and **Float** opens the floating controls.
6. Open **Review and deliver** after the call. Confirm decisions and choose which ones to include in tickets. **Prepare delivery** includes the transcript, minutes, ticket drafts and brief. You can also save an edited summary as PDF, Markdown or a dated note.

![WhisperBuddy session settings in English with bilingual transcription and local Ollama](docs/media/whisperbuddy-setup-en.webp)

*Session setup using a fictional meeting.*

In **Settings → This session**, check the provider, models, audio devices and Gemini permissions for the session you opened. Under **Assistant**, choose the defaults for new meetings. **Float** starts with equal space for the transcript and the reply. You can collapse either panel.

<details>
  <summary>See the live view and floating window with sample data in Spanish</summary>
  <p><img src="docs/media/whisperbuddy-live.webp" alt="The assistant cites a 30-day agreement and a separate proposal for 90 days" width="960"></p>
  <p><img src="docs/media/whisperbuddy-floating.webp" alt="Transcript and reply side by side in the floating window" width="780"></p>
</details>

| Provider | Setup |
| --- | --- |
| Ollama | Start [Ollama for macOS](https://docs.ollama.com/macos), run `ollama pull gemma3:4b`, then select **Local Ollama**. |
| Gemini Flash | Create your own key in [Google AI Studio](https://aistudio.google.com/apikey). Select **Gemini Flash · text**, paste your key, and click **Save**. |
| Gemini Live | Select **Gemini Live · audio** with your own key and allow recent audio for that meeting. |

## Documentation

| To… | Read |
| --- | --- |
| Set up meetings, link local sources or attach a screenshot | [User guide](docs/whisperbuddy.en.md) · [Integrations](docs/integrations.en.md) |
| Configure shortcuts or screen-sharing privacy | [Controls and shortcuts](docs/interface.en.md) · [Screen sharing](docs/screen-sharing.en.md) |
| Host a private archive | [Docker Compose, backup and restore](docs/self-hosted.en.md) |
| Understand the code or contribute | [Architecture](docs/ARCHITECTURE.en.md) · [Development](docs/DEVELOPMENT.en.md) · [Validation](docs/validation.en.md) · [Contributing](CONTRIBUTING.en.md) |
| Report a problem | [Issues](https://github.com/OrlandoHVProg/whisper-buddy/issues) · [Privacy and security](SECURITY.en.md) |

## License

WhisperBuddy is MIT-licensed and builds on NexQ v2.37.0. The project keeps the original notices, including those for dependencies and models. [MIT license](LICENSE) · [Provenance](docs/provenance.en.md) · [Third-party notices](docs/licenses/README.en.md).

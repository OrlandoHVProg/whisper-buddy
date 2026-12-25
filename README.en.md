# WhisperBuddy · Local meeting transcription for macOS

<img src="docs/media/whisperbuddy-banner.webp" alt="WhisperBuddy by WhisperDev" width="100%">

**[WhisperDev](https://whisperdev.es/#whisperbuddy)** builds this open-source meeting and interview assistant for Apple Silicon Macs. Transcribe the microphone and system audio separately in English and Spanish. Ask a question during a call and open the citation to check what was agreed, review a PDF page or read the original line of code.

[**Download for Mac**](https://github.com/OrlandoHVProg/whisper-buddy/releases/latest) · [What's new in 0.1.80](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.80) · [Product demo](https://whisperdev.es/#whisperbuddy) · [User guide](docs/whisperbuddy.en.md) · [Español](README.md)

![A sample meeting with the live transcript alongside an answer citing the agreed 30 days and a pending proposal for 90](docs/media/whisperbuddy-live.webp)

## Meeting notes, interview preparation and code search

| Ask during a call | What you can check |
| --- | --- |
| “Did we agree to 30 days or 90?” | Jump to the original turn, then confirm the decision for your meeting minutes and action items. |
| “Which experience on my CV meets this requirement?” | Compare an English résumé with a Spanish job posting. Open cited pages in the original PDFs, including scans with OCR. |
| “Does the code match our decision?” | Compare the transcript with Obsidian or Markdown notes and the implementation in a Git repository. Follow the citation to the relevant lines. |

Transcription runs on your Mac. For AI answers, choose a local model through Ollama or configure Gemini with your own key. You control which sources may send excerpts to Gemini and which may also send entire files. Gemini Live requires separate permission for audio. [Data and permissions](docs/whisperbuddy.en.md#answer-providers-and-permissions) · [Reproduce the code tests](src-tauri/tests/fixtures/technical-qa/README.md)

## What's new in 0.1.80

Each notes folder or repository can have a new permission, **Whole files**. With it, Gemini Flash reads entire files as well as excerpts, and answers about your code and notes improve. It starts off, and the app asks you once about the sources that could already send excerpts to Gemini.

Questions about large repositories also take the related notes into account, and the index of a repository updates much sooner after a commit.

Before updating, close the app and keep a [full copy](docs/whisperbuddy.en.md#data-and-backups). Your meetings keep their format. The local sources index moves to schema 4, and 0.1.79 can no longer open it.

[Technical report](docs/validacion-mac-0.1.80.en.md) · [PDF search](docs/validacion-mac-0.1.52.en.md) · [Changelog](CHANGELOG.md)

## Updating WhisperBuddy

Finish any active capture before updating. [Update guide](docs/whisperbuddy.en.md#update-whisperbuddy)

- **Community builds from 0.1.50 onward.** Open the app and choose **Review update** in the library, then **Install and restart**. The app verifies the package signature. Use **Settings → Updates** to check manually or turn off startup checks.
- **0.1.48 or earlier.** Back up your data, quit the app and install the new DMG once. Refresh linked repositories to include the new search terms.
- **Older scans.** If the only text extracted from a PDF was the page number, attach the original again so OCR can check for text near the margins.

## First meeting

1. On an **Apple Silicon Mac with macOS 14.2 or later**, download the DMG and drag **WhisperBuddy** into **Applications**. The build is ad hoc signed and unnotarized. You can install it or build from source without a paid Apple developer membership. See [installation and verification](docs/whisperbuddy.en.md#install-on-apple-silicon) or [build it from source](docs/DEVELOPMENT.en.md).
2. WhisperBuddy follows your preferred macOS language. To select English yourself, open the settings icon and use **Window & language → Interface language → English**. This preference is independent of the transcription language.
3. Click **New meeting**, give it a name, and click **Continue**. Download **Parakeet Ultra** for Spanish and English or **Whisper Turbo** for a single language.
4. Select **Simulator** for example responses without credentials, or configure a provider in **Settings → Assistant**. Use **Default provider** to keep Gemini Flash, Gemini Live or Ollama selected. Transcription runs on your Mac without an API key.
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

## About WhisperDev

[WhisperDev](https://whisperdev.es/) is the independent studio behind WhisperBuddy. [Explore the interactive demo](https://whisperdev.es/#whisperbuddy) or [contribute to WhisperBuddy](CONTRIBUTING.en.md). Please use fictional material when filing an issue.

## License

WhisperBuddy is MIT-licensed and builds on NexQ v2.37.0. The project keeps the original notices, including those for dependencies and models. [MIT license](LICENSE) · [Provenance](docs/provenance.en.md) · [Third-party notices](docs/licenses/README.en.md).

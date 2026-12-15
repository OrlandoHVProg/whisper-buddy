# Provenance and licenses

[Español](provenance.md)

WhisperBuddy builds on the Git history of NexQ v2.37.0, pinned to commit `8913be8f7f2c70e26d656babeebaf73e83dc2e69`. The build preserves NexQ's MIT notice. WhisperBuddy uses its own bundle identifier, data directory, and credentials. [NexQ revision](https://github.com/naxhq/NexQ/commit/8913be8f7f2c70e26d656babeebaf73e83dc2e69) · [Bundled license](../LICENSE).

| Component | NexQ code retained in WhisperBuddy | Files |
| --- | --- | --- |
| Audio | CPAL microphone capture and Core Audio output capture. WhisperBuddy extended the tap to select an output device and process. | [Microphone](../src-tauri/src/audio/mic_capture.rs) · [System audio](../src-tauri/src/audio/macos_system_capture.rs) |
| Transcription and downloads | Parakeet/ONNX and Whisper.cpp adapters and the model manager. The feature extractor and model discovery retain the original NexQ files. WhisperBuddy added its own turn limits, draft captions, and weight catalog. | [Parakeet](../src-tauri/src/stt/ort_streaming/nemo.rs) · [Whisper](../src-tauri/src/stt/whisper_cpp.rs) · [Feature extraction](../src-tauri/src/stt/fbank.rs) · [Model discovery](../src-tauri/src/stt/local_engines/model_discovery.rs) |
| Credentials | Adapted Keychain backend. WhisperBuddy added a signed helper to keep access between versions. | [Keychain](../src-tauri/src/credentials/macos_keychain.rs) · [Helper](../src-tauri/src/credentials/macos_broker.m) |

The interface, meeting memory, source index with citations, provider integration, and archive server were implemented in WhisperBuddy. [Interface](../src/whisperbuddy/) · [Memory](../src-tauri/src/whisperbuddy/memory.rs) · [Providers](../src-tauri/src/whisperbuddy/providers.rs) · [Archive server](../deploy/).

The app bundle includes notices for ONNX Runtime and Instrument Sans. [Bundled dependency licenses](licenses/README.en.md).

WhisperBuddy uses voice activity detection from Sonora AGC2, a WebRTC port, before decoding with Whisper or Parakeet. The detection and SIMD modules were already in the dependency tree. Their three-clause BSD notice ships in the DMG. [Sonora and WebRTC license](licenses/sonora-BSD-3-Clause.txt).

Sonora segments turns. Silero VAD v6.0 confirms speech before Whisper or Parakeet decodes them. The bundled ONNX model is the faster-whisper v1.2.1 export pinned to commit `65882eee9f5cdbeeb2d877f1131d48cf241b327d`. Its SHA-256 is `4cbf549b8326f60f80f2536d9eefeb450a9abe83365a098031c89719f1be17d2`. The binary and DMG include the model and its MIT notices. [Original model](https://github.com/snakers4/silero-vad/releases/tag/v6.0) · [Pinned ONNX export](https://github.com/SYSTRAN/faster-whisper/blob/65882eee9f5cdbeeb2d877f1131d48cf241b327d/faster_whisper/assets/silero_vad_v6.onnx) · [MIT notices](licenses/silero-vad-MIT.txt).

Parakeet Ultra is Moondream's fine-tune of NVIDIA Parakeet TDT v3. WhisperBuddy downloads dmk500's INT8 archive pinned at `4c3075af4dfee7dbd06a6a28d2f61f2d86382148`. It includes the four files from Léo Gaudin's conversion and notices from NVIDIA, Moondream, and the ONNX export. The download checks SHA-256 `cc4f1cb2df74634515e2ae7ce2bc7a41fd91090b5a7e5f6634bf1f292fcd5587` and keeps `LICENSE-WEIGHTS` and `NOTICE.md`. The weights are distributed under CC BY 4.0 and downloaded separately from the app bundle. [Original model](https://huggingface.co/moondream/parakeet-ultra) · [Export and conversion recipe](https://huggingface.co/leogaudin/sherpa-onnx-nemo-parakeet-ultra-int8/tree/f7bc472677ff70be95cdb0ef9df509fee6f5ec0b) · [Pinned archive](https://huggingface.co/dmk500/parakeet-ultra-sherpa-onnx-int8/tree/4c3075af4dfee7dbd06a6a28d2f61f2d86382148).

Git and Markdown search uses [WordNet and Multilingual Central Repository lemmas](licenses/NOTICE-WordNet.txt) via [Open Multilingual Wordnet](https://omwn.org/omw1.html). The [generator](../scripts/build-bilingual-terms.py) checks both input archives, normalizes single-word lemmas and links translations that share a synset. It reads no questions, meeting content or private indexes.

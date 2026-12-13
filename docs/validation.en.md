# Reproducible WhisperBuddy tests

[Español](validation.md)

[Interview PDF retrieval](pdf-retrieval.en.md)

[Results and limitations for 0.1.50](validacion-mac-0.1.50.en.md) · [Prepare isolated Git and Markdown inputs](../src-tauri/tests/fixtures/technical-qa/README.md)

Run the test suite on an Apple Silicon Mac. The scripts generate fictitious content. Keep the artifacts in a temporary directory. [Set up the environment](DEVELOPMENT.en.md).

## Build and run local tests

```sh
npm ci
npm test
npm run build
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
node scripts/fetch-onnxruntime.mjs
(cd src-tauri && cargo test --locked --tests)
python3 docs/licenses/generate_runtime_notices.py --check
```

The Rust tests cover capture, voice boundaries, persistence, permissions, provider transport, citations, and export. Ignored tests declare the additional inputs they require. Transcription results depend on the engine and the quality of both audio tracks.

## Interface with fictitious data

Install Google Chrome, `uv`, FFmpeg, and the macOS voices used by the [fixture generator](call-fixture.en.md). All five interface scripts use Playwright’s `chrome` channel. From the repository root, generate the manifest and start the preview.

```sh
fixture="$(mktemp -d /tmp/whisperbuddy-call.XXXXXX)"
printf 'fixture="%s"\n' "$fixture"
python3 scripts/whisperbuddy-call-fixture.py "$fixture"
npm run preview -- --host 127.0.0.1 --port 5314
```

In another terminal at the repository root, paste and run the `fixture="…"` assignment printed by the previous block. Then run the suites below.

```sh
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-ui.py "$fixture/schedule.json" --url http://127.0.0.1:5314 --artifacts "$fixture/ui"
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-ux.py --url http://127.0.0.1:5314 --artifacts "$fixture/ux"
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-summary.py --url http://127.0.0.1:5314 --artifacts "$fixture/summary"
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-meeting-lifecycle.py --url http://127.0.0.1:5314 --artifacts "$fixture/lifecycle"
```

These tests run in Google Chrome with a simulated native bridge. They cover setup through reopening, error paths, shortcuts, citations, and exports. The log records the time for each case.

## Sources and permissions

```sh
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-local-context.py --url http://127.0.0.1:5314 --artifacts "$fixture/context"
```

Check that a query retrieves a note and fictitious code. Revoke a permission and repeat the query. A stale citation must show the issue, and you must be able to refresh the source from the panel.

### Native Markdown and Git retrieval

After setting up the build environment, run the pilot from the repository root. It creates temporary notes and a Git repository, then runs each query five times against the Rust index. The report includes citation ranks and access checks. This test makes no model requests.

```sh
work="$(mktemp -d /tmp/whisperbuddy-sources.XXXXXX)"
python3 scripts/test-whisperbuddy-local-context.py --pilot-fixture-dir "$work/mixed"
export WB_LOCAL_CONTEXT_PILOT="$work/mixed/pilot.json"
export WB_LOCAL_CONTEXT_PILOT_RESULT="$work/metrics.json"
(cd src-tauri && cargo test --locked --lib local_context_pilot -- --ignored --test-threads=1)
```

To measure the meeting search path, repeat the pilot in the same terminal. This variant searches notes and code in parallel with a shared 400 ms deadline and merges the results into five references. An interrupted search or a failure to meet the original thresholds fails the test. It uses the questions as written in the fixture, without opening the UI or generating answers.

```sh
(cd src-tauri && WB_LOCAL_CONTEXT_PARALLEL=1 WB_LOCAL_CONTEXT_PILOT_RESULT="$work/parallel.json" \
  cargo test --release --locked --lib local_context_pilot -- --ignored --test-threads=1)
```

To test the generated answer too, start a local Ollama server with `gemma3:4b` available. Run this block in the same terminal. Use a fresh directory for each run. The sample documents 37 days in Markdown and changes the number of attempts from two to three in the working tree. The test resolves both citations and checks the revision.

```sh
python3 scripts/test-whisperbuddy-local-context.py --fixture-dir "$work/pair" > "$work/pair.json"
export WB_MIXED_CONTEXT_FIXTURE="$work/pair"
(cd src-tauri && cargo test --locked --lib real_ollama_cites_the_note_and_working_checkout -- --ignored --test-threads=1)
```

## Native integrations and packaging

```sh
bash scripts/test-whisperbuddy-integrations.sh
./build-mac.sh --bundles app
codesign --verify --deep --strict src-tauri/target/release/bundle/macos/WhisperBuddy.app
```

The harness exercises PDFs and Vision OCR, PNG images, and an EventKit event constructed in memory. To check permissions and native capture, open the packaged app and follow the [fictitious two-track call](call-fixture.en.md) and the [integration walkthrough](integrations.en.md#validation). To use Gemini in a test, send only the fictitious question and sources you authorized.

## Self-hosted archive

The Docker suite uses disposable projects and volumes to test publishing, authenticated reading, persistence, backup, and restoration. [Archive commands](self-hosted.en.md#reproducible-tests).

## Release 0.1.40 results

[Integration report and second Mac review](validacion-mac-0.1.40.en.md).

## Release 0.1.41 results

[Validation of issues found in 0.1.40](validacion-mac-0.1.41.en.md) · [Ollama per-query measurements](validacion-ollama-0.1.41.en.md).

## Release 0.1.42 results

[Summary regression and integration review](validacion-mac-0.1.42.en.md).

## Release 0.1.43 results

[Capture a window selected in the native picker](validacion-mac-0.1.43.en.md).

## Release 0.1.44 results

[Delete sessions with large indexes](validacion-mac-0.1.44.en.md).

## Release 0.1.45 results

[Transcript controls and floating toolbar](validacion-mac-0.1.45.en.md).

## Release 0.1.46 results

[Installation, Markdown sources, and the self-hosted archive](validacion-mac-0.1.46.en.md).

## Release 0.1.47 results

[English and Spanish interface](validacion-mac-0.1.47.en.md).

## Release 0.1.48 results

[Permissions, audio, latency, review and upgrade tests](validacion-mac-0.1.48.en.md).

## Local validation of 0.1.49

[Code retrieval, citation coverage, Gemini Live and packaging](validacion-mac-0.1.49.en.md).

## Release 0.1.37 results

| Environment | Suite | Result |
| --- | --- | --- |
| Apple Silicon | TypeScript and Vitest | Build passed. 97 passed, 1 skipped |
| Apple Silicon | Rust | 166 passed, 18 skipped |
| Chromium, simulated native bridge | Fictitious 50-minute meeting | 45 cases passed. Full flow in 56.7 s |
| Chromium, simulated native bridge | Session lifecycle, summary, and sources | 22 cases passed |
| Chromium, simulated native bridge | Deliverables and Settings | Dialog stable at 400 and 1280 px. Key masked and encryption controls work. Text stays at 100% with the background at 32% |
| Apple Silicon, fictitious inputs | Native integrations | 5 cases passed. Text PDF in 45 ms, OCR in 680 ms |
| Docker Desktop and Chromium | Private archive | 11 cases passed. Backup in 214 ms and restoration in 3.1 s |
| Mac with the installed app | Signed DMG, launch, and history | Signature and SQLite integrity verified. The update preserves history and groups sessions in the library |

Timings are from the test machine. The Chromium flow simulates audio, permissions, and providers. The native tests in the table run the integrations with fictitious inputs.

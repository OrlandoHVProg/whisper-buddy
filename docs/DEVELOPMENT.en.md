# WhisperBuddy development

[Español](DEVELOPMENT.md)

WhisperBuddy builds for Apple Silicon on macOS 14.2 or later. [Architecture](ARCHITECTURE.en.md) · [Reproducible tests](validation.en.md).

## Build from a clean checkout

Install the Xcode command line tools (`xcode-select --install`), [Node.js 24](https://nodejs.org/en/download), [stable Rust](https://rustup.rs/), and [CMake](https://cmake.org/download/). If you use Homebrew for CMake, run `brew install cmake`. Then run these commands from Terminal.

```sh
git clone https://github.com/OrlandoHVProg/whisper-buddy.git
cd whisper-buddy
npm ci
./build-mac.sh --bundles app
open src-tauri/target/release/bundle/macos/WhisperBuddy.app
```

The build produces an ad hoc signed app at `src-tauri/target/release/bundle/macos/WhisperBuddy.app`. It uses public dependencies from npm, crates.io, and PyPI. The script downloads ONNX Runtime 1.24.2 for arm64 from Microsoft's official distribution and verifies the SHA-256 checksums of the archive and extracted library. WhisperBuddy downloads speech models when you select them in the app. [ONNX Runtime 1.24.2](https://pypi.org/project/onnxruntime/1.24.2/) · [First meeting](whisperbuddy.en.md#set-up-your-first-meeting).

Tauri development and macOS builds, including CI builds, run `node scripts/fetch-onnxruntime.mjs`. Run it before `cargo test` as well. On first use it downloads [Multilingual E5 Small and its tokenizer](licenses/NOTICE-Models.txt) from Hugging Face (129 MiB total). The script checks both SHA-256 digests and reuses valid files in the Git-ignored `src-tauri/ort/e5` directory. The app bundles them in `Contents/Resources/e5` for offline use. Run `bash scripts/stage-e5.sh --verify src-tauri/ort/e5` to check the local copies without downloading anything.

For development with live interface reloads, run `source scripts/macos-env.sh` and `npm run tauri -- dev`. Quit the installed app first if both builds share the distribution bundle ID. Use fictitious data or a dedicated macOS account to validate migrations.

## Run the tests

```sh
npm test
npm run build
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
node scripts/fetch-onnxruntime.mjs
(cd src-tauri && cargo test --locked --tests)
```

Rust cases marked `ignored` require the audio, engine, or service named in the test. For interface testing, serve `dist/` with `npm run preview -- --host 127.0.0.1 --port 5314` and follow the [validation guide](validation.en.md). For the self-hosted archive, follow the [Docker test](self-hosted.en.md).

For changes to transcript search, `cargo test --lib meeting_question_bank -- --ignored --nocapture` reads a JSON file named in `WB_MEETING_BANK` with `meetings` (turns per meeting: `id`, `startMs`, `endMs`, `text`) and `cases` (`id`, `meeting`, `question`). It prints the sources retrieved for each question and sends nothing.

## Package for Apple Silicon

Use `./build-mac.sh --bundles app,dmg` to create the DMG in `src-tauri/target/release/bundle/dmg/`. The script replaces the builder’s home directory with `/build` in the paths that Rust and Clang embed in the executable. This also applies to local delivery builds. License notices are copied into `Contents/Resources`. [Notices and regeneration](licenses/README.en.md).

The build runs a Python 3 check when it generates a public DMG at the standard location. To repeat the check before publishing, run `python3 scripts/test-whisperbuddy-public-dmg.py` from the project root. Keep the matching outputs from the same build in `bundle/macos/` and `bundle/dmg/`.

The check verifies the image with `hdiutil verify`, mounts it read-only and validates the signature with `codesign --verify --deep --strict`. It checks the version, arm64 architecture, resources and executable against the built app. It rejects embedded local paths and the private credential helper. ONNX Runtime retains its vendor’s build paths and must match the verified build input byte for byte. On success, the script prints one line with the SHA-256 digest and filename for `SHA256SUMS.txt`.

The project distributes source and an ad hoc signed DMG with a SHA-256 checksum. Neither installing the DMG nor compiling the code requires a paid Apple developer membership. The release workflow ends after local verification. Keep the private package made with `--local-delivery` and its machine-specific credential helper off the release page.

### Prepare community updates

Only maintainers need a [Tauri signing key](https://v2.tauri.app/plugin/updater/). It is independent of the macOS ad hoc signature. The public verifier lives in `tauri.conf.json`. Keep the private key and an encrypted backup outside the repository. Losing the key requires a manual installation to trust a replacement. For a separate distribution, change the repository in both `updates.rs` and the packaging script.

After building the public DMG, provide `TAURI_SIGNING_PRIVATE_KEY` and, for an encrypted key, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` through a secret store. On the maintainer Mac, use `--keychain` to read the local signing item. Never pass the key as an argument. Run the tests from the project root.

```sh
source scripts/macos-env.sh
python3 scripts/prepare-whisperbuddy-update.py
(cd src-tauri && cargo test --locked --lib signed_release_roundtrip -- --ignored)
```

The script validates the read-only mounted image and creates `src-tauri/target/release/bundle/updater/<version>/`. The rehearsal uses the native updater with a local server and a disposable app. It must reject modified bytes and a mismatched version before installing the valid package and checking its signature. Move the previous staging directory before running the script again.

Publish the DMG, its `SHA256SUMS.txt`, `latest.json` and `WhisperBuddy.app.tar.gz` together under the stable tag `v<version>`. The manifest contains the archive signature and a version-specific URL. Verify all four attachments before publishing the draft. Always exclude the private build. Notifications use [GitHub’s latest stable release](https://docs.github.com/en/rest/releases/releases#get-the-latest-release).

### Optional signing for independent distributors

This section is for maintainers of a separate distribution who already have a Developer ID. WhisperBuddy does not require these steps.

After building the ad hoc DMG, run the offline tests and rehearse packaging. The rehearsal sends nothing to Apple and writes an `UNNOTARIZED-…` image under `src-tauri/target/rehearsal/<version>/`.

```sh
python3 scripts/test-whisperbuddy-notary.py
python3 scripts/whisperbuddy_notary.py --rehearse
```

For [Developer ID Application](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/) distribution, install the identity and private key in Keychain. Create the profile interactively using `xcrun notarytool store-credentials WhisperBuddy`. The signature discloses the certificate holder. Check the name before public distribution. `--check` checks the identity and queries Apple’s submission history without sending a DMG. Use `--team` to choose a team or `--profile` for another profile.

```sh
python3 scripts/whisperbuddy_notary.py --check
```

Only when ready to upload to Apple, run `python3 scripts/whisperbuddy_notary.py --submit`. It validates the ad hoc image, signs ONNX in `Contents/Frameworks`, the hardened app and the disk image, then waits for [notarization](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow/). It requires acceptance with no issues, staples and validates the ticket, and checks Gatekeeper before placing the DMG and `SHA256SUMS.txt` under `src-tauri/target/notarized/<version>/`. Existing output directories are rejected. Test the download on another Mac before announcing it. Keep `target/delivery`, profiles and Apple’s log out of the release.

## Development data

WhisperBuddy stores its data in `~/Library/Application Support/com.orlandohurtado.whisperbuddy/`. The diagnostic log is at `~/Library/Logs/com.orlandohurtado.whisperbuddy/whisperbuddy.log`. Keep recordings, credentials, and databases outside the repository. [Mac backups](whisperbuddy.en.md#data-and-backups) · [Contributing](../CONTRIBUTING.en.md).

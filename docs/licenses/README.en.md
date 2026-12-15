# Third-party notices

[Español](README.md)

The macOS bundle includes the NexQ MIT notice, separate notices for the native components, typeface, and models, and an inventory of resolved Cargo and npm packages. [Bundle resources](../../src-tauri/tauri.macos.conf.json).

- [WordNet](NOTICE-WordNet.txt) The local English–Spanish lookup links Princeton WordNet lemmas with the Spanish Multilingual Central Repository via Open Multilingual Wordnet.
- [Dependency notices](THIRD-PARTY-NOTICES.txt) lists the packages in Cargo's normal dependency graph for Apple Silicon and npm's production dependencies, including their versions, source archives, and license texts. It includes build-time helper packages even if their code does not ship in the binary.
- [Model provenance](NOTICE-Models.txt) identifies the bundled Silero VAD and Multilingual E5 Small models. Whisper Turbo and Parakeet Ultra download separately. The Ultra archive keeps its own notices.
- [Multilingual E5 Small](https://huggingface.co/intfloat/multilingual-e5-small) ships with the [MIT notice](multilingual-e5-MIT.txt) from [Microsoft](https://github.com/microsoft/unilm/blob/0e31c7c09737df491e7ff74ded19614b884c52b4/LICENSE). The quantized ONNX model and tokenizer come from the [Xenova export](https://huggingface.co/Xenova/multilingual-e5-small/tree/761b726dd34fb83930e26aab4e9ac3899aa1fa78).
- The [whisper.cpp and ggml license](whisper-cpp-MIT.txt) comes from the whisper.cpp tree bundled in `whisper-rs-sys 0.15.0`. The [OpenAI Whisper](openai-whisper-MIT.txt) model weights use the MIT license from release `v20250625`. [Exact crate archive](https://static.crates.io/crates/whisper-rs-sys/whisper-rs-sys-0.15.0.crate) · [OpenAI license at the pinned revision](https://github.com/openai/whisper/blob/31243bad24cc746f07d4c8bfdd2d974872cb1803/LICENSE).
- The [ONNX Runtime](onnxruntime-LICENSE.txt) and [dependency notices](onnxruntime-ThirdPartyNotices.txt) match the official `onnxruntime 1.24.2` wheel for Apple Silicon byte for byte. [Official distribution](https://pypi.org/project/onnxruntime/1.24.2/#files).

## Regenerate the notices

Install Python 3, Node, and Rust, then run these commands from the repository root.

```sh
npm ci
cargo fetch --manifest-path src-tauri/Cargo.toml --locked --target aarch64-apple-darwin
python3 docs/licenses/generate_runtime_notices.py
python3 docs/licenses/generate_runtime_notices.py --check
```

The generator extracts notices from the installed distributions and keeps a single copy of identical texts. If a new package lacks a notice in its distribution, check its repository at the published revision before adding it. The inventory describes the pinned dependency graph. It doesn't list individual symbols retained in the executable.

The [upstream files](upstream/) come from dependencies without a notice at the root of their package.

| Dependency | Notice source |
| --- | --- |
| `alloc-stdlib 0.3.0` | [Repository at the package revision](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE) |
| `dasp_sample 0.11.0` | [MIT](https://github.com/RustAudio/dasp/blob/97c3bb9b2363c0b46ac1633858bf1054fd02a980/LICENSE-MIT) · [Apache notice](https://github.com/RustAudio/dasp/blob/97c3bb9b2363c0b46ac1633858bf1054fd02a980/LICENSE-APACHE) |
| `objc2` family | [Repository notice](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md), identical across all five pinned crate revisions |
| `selectors 0.38.0` | [Header at the package revision](https://github.com/servo/stylo/blob/572ecba2d1600e7c3d490586692a209faf703baa/selectors/lib.rs) · [MPL 2.0 text](https://www.mozilla.org/media/MPL/2.0/index.815ca599c9df.txt) |
| `whatlang 0.18.0` | [Repository at the package revision](https://github.com/greyblake/whatlang-rs/blob/584009bbdbd715681fc1c144ac986814104bedbc/LICENSE) |
| `whisper-rs-sys 0.15.0` | [Unlicense from the parent package `whisper-rs 0.16.0`](https://static.crates.io/crates/whisper-rs/whisper-rs-0.16.0.crate), distributed from the same revision |

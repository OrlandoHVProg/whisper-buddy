# Avisos de terceros

[English](README.en.md)

El paquete de macOS incluye el aviso MIT de NexQ, los avisos independientes de los componentes nativos, la fuente y los modelos, y un inventario de los paquetes resueltos por Cargo y npm. [Recursos del paquete](../../src-tauri/tauri.macos.conf.json).

- [WordNet](NOTICE-WordNet.txt) El diccionario local español-inglés enlaza lemas de Princeton WordNet y de la parte española del Multilingual Central Repository a través de Open Multilingual Wordnet.
- [Avisos de dependencias](THIRD-PARTY-NOTICES.txt) enumera los paquetes de la ruta normal de Cargo para Apple Silicon y los de producción de npm, sus versiones, los archivos de código fuente de cada versión y sus textos de licencia. Incluye paquetes auxiliares usados durante la compilación, aunque su código no forme parte del binario.
- [Procedencia de los pesos](NOTICE-Models.txt) identifica los modelos incluidos, Silero VAD y Multilingual E5 Small. Whisper Turbo y Parakeet Ultra se descargan aparte. El archivo comprimido de Ultra mantiene sus propios avisos.
- [Multilingual E5 Small](https://huggingface.co/intfloat/multilingual-e5-small) se distribuye con el [aviso MIT](multilingual-e5-MIT.txt) de [Microsoft](https://github.com/microsoft/unilm/blob/0e31c7c09737df491e7ff74ded19614b884c52b4/LICENSE). El modelo ONNX cuantizado y el tokenizador proceden de la [exportación de Xenova](https://huggingface.co/Xenova/multilingual-e5-small/tree/761b726dd34fb83930e26aab4e9ac3899aa1fa78).
- [Licencia de whisper.cpp y ggml](whisper-cpp-MIT.txt) proviene del árbol de whisper.cpp incluido en `whisper-rs-sys 0.15.0`. La licencia MIT de los pesos de [OpenAI Whisper](openai-whisper-MIT.txt) corresponde al lanzamiento `v20250625`. [Crate exacto](https://static.crates.io/crates/whisper-rs-sys/whisper-rs-sys-0.15.0.crate) · [Licencia de OpenAI en la revisión fijada](https://github.com/openai/whisper/blob/31243bad24cc746f07d4c8bfdd2d974872cb1803/LICENSE).
- Los avisos de [ONNX Runtime](onnxruntime-LICENSE.txt) y [sus dependencias](onnxruntime-ThirdPartyNotices.txt) coinciden byte a byte con los del wheel oficial `onnxruntime 1.24.2` para Apple Silicon. [Distribución oficial](https://pypi.org/project/onnxruntime/1.24.2/#files).

## Regeneración

Desde la raíz del código, con Python 3, Node y Rust instalados:

```sh
npm ci
cargo fetch --manifest-path src-tauri/Cargo.toml --locked --target aarch64-apple-darwin
python3 docs/licenses/generate_runtime_notices.py
python3 docs/licenses/generate_runtime_notices.py --check
```

El generador extrae los avisos de las distribuciones instaladas y conserva una sola copia de los textos idénticos. Si un paquete nuevo no trae aviso en su distribución, consulta su repositorio en la revisión publicada antes de añadirlo. El inventario documenta el grafo de dependencias fijado y no identifica los símbolos concretos retenidos en el ejecutable.

Los archivos de [upstream](upstream/) corresponden a dependencias cuyo paquete no trae un aviso raíz:

| Dependencia | Fuente del aviso |
| --- | --- |
| `alloc-stdlib 0.3.0` | [Repositorio en la revisión del paquete](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE) |
| `dasp_sample 0.11.0` | [MIT](https://github.com/RustAudio/dasp/blob/97c3bb9b2363c0b46ac1633858bf1054fd02a980/LICENSE-MIT) · [Aviso Apache](https://github.com/RustAudio/dasp/blob/97c3bb9b2363c0b46ac1633858bf1054fd02a980/LICENSE-APACHE) |
| Familia `objc2` | [Aviso del repositorio](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md), idéntico en las cinco revisiones de los crates fijados |
| `selectors 0.38.0` | [Encabezado en la revisión del paquete](https://github.com/servo/stylo/blob/572ecba2d1600e7c3d490586692a209faf703baa/selectors/lib.rs) · [Texto de la MPL 2.0](https://www.mozilla.org/media/MPL/2.0/index.815ca599c9df.txt) |
| `whatlang 0.18.0` | [Repositorio en la revisión del paquete](https://github.com/greyblake/whatlang-rs/blob/584009bbdbd715681fc1c144ac986814104bedbc/LICENSE) |
| `whisper-rs-sys 0.15.0` | [Unlicense del paquete principal `whisper-rs 0.16.0`](https://static.crates.io/crates/whisper-rs/whisper-rs-0.16.0.crate), distribuido desde la misma revisión |

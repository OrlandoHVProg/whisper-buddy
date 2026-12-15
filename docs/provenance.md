# Procedencia y licencias

[English](provenance.en.md)

WhisperBuddy parte del historial Git de NexQ v2.37.0, fijado al commit `8913be8f7f2c70e26d656babeebaf73e83dc2e69`. La compilación conserva el aviso MIT de NexQ. La aplicación usa un identificador, una carpeta de datos y credenciales propias. [Revisión de NexQ](https://github.com/naxhq/NexQ/commit/8913be8f7f2c70e26d656babeebaf73e83dc2e69) · [Licencia MIT en español](../LICENSE.es.md).

| Componente | Código de NexQ que conserva WhisperBuddy | Archivos |
| --- | --- | --- |
| Audio | Captura del micrófono con CPAL y de la salida con Core Audio. El tap se amplió para elegir dispositivo y proceso. | [Micrófono](../src-tauri/src/audio/mic_capture.rs) · [Audio del sistema](../src-tauri/src/audio/macos_system_capture.rs) |
| Transcripción y descarga | Adaptadores de Parakeet/ONNX y Whisper.cpp, y gestor de modelos. El extractor de características y el descubrimiento de modelos conservan los mismos archivos que en NexQ. WhisperBuddy añadió sus límites de turnos, provisionales y catálogo de pesos. | [Parakeet](../src-tauri/src/stt/ort_streaming/nemo.rs) · [Whisper](../src-tauri/src/stt/whisper_cpp.rs) · [Extractor](../src-tauri/src/stt/fbank.rs) · [Descubrimiento](../src-tauri/src/stt/local_engines/model_discovery.rs) |
| Credenciales | Backend del Llavero adaptado. WhisperBuddy añadió el auxiliar firmado para conservar el acceso entre versiones. | [Llavero](../src-tauri/src/credentials/macos_keychain.rs) · [Auxiliar](../src-tauri/src/credentials/macos_broker.m) |

La interfaz, la memoria de reuniones, el índice de fuentes con citas, la integración con proveedores y el servidor de archivo se implementaron en WhisperBuddy. [Interfaz](../src/whisperbuddy/) · [Memoria](../src-tauri/src/whisperbuddy/memory.rs) · [Proveedores](../src-tauri/src/whisperbuddy/providers.rs) · [Servidor de archivo](../deploy/).

El paquete incluye los avisos de ONNX Runtime y de Instrument Sans. [Licencias de dependencias empaquetadas](licenses/README.md).

WhisperBuddy usa el detector de voz de Sonora AGC2, un port de WebRTC, antes de decodificar con Whisper o Parakeet. Los módulos de detección y SIMD ya formaban parte del árbol de dependencias. El DMG incluye su aviso BSD de tres cláusulas. [Licencia de Sonora y WebRTC](licenses/sonora-BSD-3-Clause.txt).

Sonora delimita las intervenciones. Silero VAD v6.0 las confirma antes de decodificar con Whisper o Parakeet. El modelo ONNX incluido es el export de faster-whisper v1.2.1, fijado al commit `65882eee9f5cdbeeb2d877f1131d48cf241b327d`. Su SHA-256 es `4cbf549b8326f60f80f2536d9eefeb450a9abe83365a098031c89719f1be17d2`. El binario y el DMG incluyen la red y los avisos MIT correspondientes. [Modelo original](https://github.com/snakers4/silero-vad/releases/tag/v6.0) · [Export ONNX fijado](https://github.com/SYSTRAN/faster-whisper/blob/65882eee9f5cdbeeb2d877f1131d48cf241b327d/faster_whisper/assets/silero_vad_v6.onnx) · [Avisos MIT](licenses/silero-vad-MIT.txt).

Parakeet Ultra es un ajuste de Moondream sobre NVIDIA Parakeet TDT v3. WhisperBuddy descarga el archivo INT8 de dmk500 fijado a `4c3075af4dfee7dbd06a6a28d2f61f2d86382148`. Incluye los cuatro archivos de la conversión de Léo Gaudin y los avisos de NVIDIA, Moondream y la exportación ONNX. La descarga verifica el SHA-256 `cc4f1cb2df74634515e2ae7ce2bc7a41fd91090b5a7e5f6634bf1f292fcd5587` y conserva `LICENSE-WEIGHTS` y `NOTICE.md`. Los pesos se distribuyen con CC BY 4.0 y se descargan aparte del paquete. [Modelo original](https://huggingface.co/moondream/parakeet-ultra) · [Exportación y receta](https://huggingface.co/leogaudin/sherpa-onnx-nemo-parakeet-ultra-int8/tree/f7bc472677ff70be95cdb0ef9df509fee6f5ec0b) · [Archivo fijado](https://huggingface.co/dmk500/parakeet-ultra-sherpa-onnx-int8/tree/4c3075af4dfee7dbd06a6a28d2f61f2d86382148)

La búsqueda en Git y Markdown usa [lemas de WordNet y del Multilingual Central Repository](licenses/NOTICE-WordNet.txt) de [Open Multilingual Wordnet](https://omwn.org/omw1.html). El [generador](../scripts/build-bilingual-terms.py) verifica los dos archivos originales, normaliza lemas de una palabra y enlaza las traducciones que comparten un identificador de significado. No lee preguntas, reuniones ni índices privados.

# Desarrollo de WhisperBuddy

[English](DEVELOPMENT.en.md)

WhisperBuddy se compila para macOS 14.2 o posterior en Apple Silicon. [Arquitectura](ARCHITECTURE.md) · [Pruebas reproducibles](validation.md).

## Compilar desde una clonación limpia

Instala las herramientas de línea de comandos de Xcode (`xcode-select --install`), [Node.js 24](https://nodejs.org/en/download), [Rust estable](https://rustup.rs/) y [CMake](https://cmake.org/download/). Si usas Homebrew para CMake, ejecuta `brew install cmake`. Después, desde Terminal:

```sh
git clone https://github.com/OrlandoHVProg/whisper-buddy.git
cd whisper-buddy
npm ci
./build-mac.sh --bundles app
open src-tauri/target/release/bundle/macos/WhisperBuddy.app
```

La aplicación se genera en `src-tauri/target/release/bundle/macos/WhisperBuddy.app` con firma ad hoc. La compilación usa dependencias públicas de npm, crates.io y PyPI. El script descarga ONNX Runtime 1.24.2 para arm64 del paquete oficial de Microsoft y verifica el archivo y la biblioteca extraída por SHA-256. Los modelos de voz se descargan al elegirlos en la app. [ONNX Runtime 1.24.2](https://pypi.org/project/onnxruntime/1.24.2/) · [Primera reunión](whisperbuddy.md#primera-reunión).

Para trabajar con recarga de la interfaz, ejecuta `source scripts/macos-env.sh` y `npm run tauri -- dev`. Cierra antes la app instalada si ambas compilaciones usan el identificador de distribución. Usa datos ficticios o una cuenta de macOS dedicada para validar una migración.

## Ejecutar las pruebas

```sh
npm test
npm run build
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
node scripts/fetch-onnxruntime.mjs
(cd src-tauri && cargo test --locked --tests)
```

Los casos de Rust marcados `ignored` necesitan el audio, motor o servicio que indica el nombre de la prueba. Para la interfaz, sirve `dist/` con `npm run preview -- --host 127.0.0.1 --port 5314` y sigue el [guion de validación](validation.md). Para el archivo autoalojado, sigue la [prueba de Docker](self-hosted.md).

## Empaquetar para Apple Silicon

Usa `./build-mac.sh --bundles app,dmg` para crear el DMG en `src-tauri/target/release/bundle/dmg/`. El script sustituye la carpeta personal por `/build` en las rutas que Rust y Clang incorporan al ejecutable. La sustitución también se aplica al preparar la entrega local. Los avisos de licencia se copian a `Contents/Resources`. [Avisos y regeneración](licenses/README.md).

La compilación ejecuta una comprobación con Python 3 al generar el DMG público en la ruta habitual. Antes de publicar puedes repetirla desde la raíz del proyecto con `python3 scripts/test-whisperbuddy-public-dmg.py`. Conserva juntos los resultados de la misma compilación en `bundle/macos/` y `bundle/dmg/`.

La prueba verifica la imagen con `hdiutil verify`, la monta en modo de solo lectura y valida la firma con `codesign --verify --deep --strict`. Comprueba la versión, la arquitectura arm64, los recursos y que el ejecutable coincida con el de la app recién compilada. Rechaza rutas locales incrustadas y el auxiliar privado de credenciales. ONNX Runtime conserva las rutas del entorno de compilación del proveedor y debe coincidir byte a byte con la biblioteca verificada al preparar la compilación. Si todo coincide, el script imprime una línea con la suma SHA-256 y el nombre del archivo para `SHA256SUMS.txt`.

El DMG de compilación pública usa firma ad hoc. Para una distribución notarizada, configura tu identidad Developer ID, realiza la notarización y prueba el paquete con Gatekeeper en otro Mac. La opción explícita `--local-delivery` usa una identidad de desarrollo y un auxiliar de credenciales propios de ese equipo. [Firma de Tauri](https://v2.tauri.app/distribute/sign/macos/) · [Distribución de Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).

## Datos de desarrollo

La app guarda sus datos en `~/Library/Application Support/com.orlandohurtado.whisperbuddy/`. El registro técnico está en `~/Library/Logs/com.orlandohurtado.whisperbuddy/whisperbuddy.log`. Conserva las grabaciones, credenciales y bases de datos fuera del repositorio. [Copia del Mac](whisperbuddy.md#datos-y-copia-del-mac) · [Cómo contribuir](../CONTRIBUTING.md).

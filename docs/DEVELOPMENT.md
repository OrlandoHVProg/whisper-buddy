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

El proyecto distribuye el código y un DMG con firma ad hoc y suma SHA-256. Para instalarlo o compilarlo no hace falta una suscripción de pago de Apple. La preparación de la entrega termina al comprobar la imagen localmente. El paquete privado creado con `--local-delivery` y su auxiliar de credenciales vinculado a ese Mac quedan fuera de la publicación.

### Firma opcional para otros distribuidores

Esta sección solo se aplica a quienes mantienen su propia distribución y ya disponen de Developer ID. Para instalar, compilar o publicar la edición comunitaria de WhisperBuddy puedes omitirla.

Después de compilar el DMG ad hoc, ejecuta las pruebas sin credenciales y ensaya el empaquetado. El ensayo no envía nada a Apple. Se guarda como `UNNOTARIZED-…` en `src-tauri/target/rehearsal/<versión>/`.

```sh
python3 scripts/test-whisperbuddy-notary.py
python3 scripts/whisperbuddy_notary.py --rehearse
```

Para distribuir con [Developer ID Application](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/), instala la identidad con su clave privada en el Llavero y crea allí el perfil mediante `xcrun notarytool store-credentials WhisperBuddy` en modo interactivo. El nombre del titular será visible en la firma. Comprueba que sea el previsto para uso público. `--check` comprueba la identidad y consulta el historial de Apple sin enviar el DMG. Usa `--team` para elegir equipo o `--profile` para especificar otro perfil.

```sh
python3 scripts/whisperbuddy_notary.py --check
```

Solo cuando autorices la subida a Apple, ejecuta `python3 scripts/whisperbuddy_notary.py --submit`. El script verifica la imagen ad hoc, firma ONNX en `Contents/Frameworks`, la app con el entorno de ejecución reforzado y el DMG, y espera la [notarización](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow/). Exige aceptación sin incidencias, adjunta y valida el ticket y comprueba Gatekeeper. Solo entonces deja el DMG y `SHA256SUMS.txt` en `src-tauri/target/notarized/<versión>/`. El script rechaza un directorio de salida ya existente. Comprueba el paquete descargado en otro Mac antes de anunciar la distribución. Conserva los archivos de `target/delivery`, los perfiles y el registro de Apple fuera de la publicación.

## Datos de desarrollo

La app guarda sus datos en `~/Library/Application Support/com.orlandohurtado.whisperbuddy/`. El registro técnico está en `~/Library/Logs/com.orlandohurtado.whisperbuddy/whisperbuddy.log`. Conserva las grabaciones, credenciales y bases de datos fuera del repositorio. [Copia del Mac](whisperbuddy.md#datos-y-copia-del-mac) · [Cómo contribuir](../CONTRIBUTING.md).

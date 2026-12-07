# WhisperBuddy 0.1.46

[English](validacion-mac-0.1.46.en.md)

## Instalación desde cero

Una clonación limpia en Apple Silicon instaló las dependencias de npm y Cargo con cachés vacías. La compilación obtuvo ONNX Runtime de PyPI y comprobó su SHA-256. Los modelos Parakeet Ultra y Whisper Turbo estaban accesibles sin credenciales. Sigue el [arranque desde código](DEVELOPMENT.md#compilar-desde-una-clonación-limpia) o la [instalación del DMG](whisperbuddy.md#abrir-en-apple-silicon).

El DMG arm64 tiene firma ad hoc. Se verificaron la imagen, la firma del bundle, los avisos de licencia y la carga de la biblioteca ONNX Runtime incluida. La receta de build público solo usa dependencias públicas.

## Fuentes Markdown

Se probó una carpeta de notas corriente y un vault de Obsidian. La apertura conserva el enlace a un bloque cuando se identifica un vault y usa el editor de texto de macOS en los demás casos. Guardar una nota en una carpeta normal y en un vault produjo el mismo Markdown. Se comprobó que la carpeta de configuración del vault queda protegida y que guardar otra revisión conserva el archivo anterior.

## Pruebas

| Comprobación | Resultado |
| --- | --- |
| TypeScript y Vitest | Compilación correcta. 100 pruebas pasaron y una quedó omitida. |
| Rust en Apple Silicon | 190 pruebas pasaron. Las 17 de activación explícita quedaron fuera de la batería base. |
| Interfaz en Chromium con puente Tauri simulado | Pasaron 53 casos de la batería general con una reunión ficticia de 50 minutos y 29 casos dirigidos de fuentes, historial y resumen. |
| Docker Compose desde una copia con permisos restrictivos | Pasaron ocho casos de arranque, autenticación, persistencia, copia y restauración en datos de prueba. |

[Pruebas reproducibles](validation.md).

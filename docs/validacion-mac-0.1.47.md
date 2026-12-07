# WhisperBuddy 0.1.47

[English](validacion-mac-0.1.47.en.md)

## Idioma de la interfaz

La app sigue el primer idioma compatible de macOS y permite elegir **Sistema**, **Español** o **English** en **Ajustes → Apariencia → Idioma de la interfaz**. Usa inglés si las preferencias del sistema no incluyen ninguno de los dos idiomas. La elección se guarda para los siguientes arranques y se puede cambiar durante una reunión.

El idioma de transcripción se elige al preparar la sesión. Las intervenciones guardadas y sus citas conservan el contenido original. Los controles, avisos y cuadros de diálogo propios usan el idioma de la interfaz. Los permisos que presenta macOS usan las traducciones incluidas en el paquete y la configuración del sistema.

## Resultados

| Comprobación | Resultado |
| --- | --- |
| Idioma automático y persistencia | Arranque en inglés con locale del sistema en inglés. Cambio a español y de nuevo a inglés con persistencia tras reabrir. |
| Captura y flotante | Se alternó la interfaz durante una captura ficticia en español. La intervención y el idioma se conservaron. La barra inglesa ajustó sus controles a 510 px. |
| Chromium con puente Tauri simulado | 55 casos generales, incluidos los dos anteriores, y 36 casos de fuentes, historial, resumen y UX. |
| TypeScript y Vitest | Compilación correcta. 100 pruebas pasaron y una quedó omitida. |
| Rust y AppKit en Apple Silicon | 191 pruebas de Rust pasaron y 17 de activación explícita quedaron fuera. Ocho casos de integraciones nativas pasaron, incluido el cambio de idioma para errores nativos. |

[Pruebas reproducibles](validation.md#interfaz-con-datos-ficticios) · [Guía de uso](whisperbuddy.md).

# WhisperBuddy

WhisperBuddy es un asistente de reuniones para macOS en Apple Silicon. Transcribe el micrófono y el audio de la llamada por separado en español e inglés. Durante la conversación, recupera intervenciones, páginas de PDF, notas de Obsidian y código autorizado para responder con citas.

- **Transcripción local.** Parakeet Ultra para reuniones bilingües y Whisper Turbo cuando quieres fijar el idioma. Puedes elegir otro motor disponible en cualquier reunión.
- **Ayuda durante la llamada.** Preguntas manuales, Auto-Answer y una ventana flotante con Transcripción y Asistencia. Puedes usar Ollama en el Mac o configurar tu propia clave de Gemini.
- **Seguimiento.** Busca en reuniones anteriores, revisa acuerdos y propuestas y exporta una transcripción, un acta, borradores de tickets y un brief. Puedes archivar las exportaciones en tu propio servidor con Docker Compose.

## Empezar

Requiere un Mac con Apple Silicon y macOS 14.2 o posterior. El código se compila localmente con Node 24, Rust estable, CMake y las herramientas de línea de comandos de Xcode. [Compilar desde una clonación limpia](docs/DEVELOPMENT.md) · [Guía de uso](docs/whisperbuddy.md).

El audio se transcribe en el Mac. Guardar las pistas WAV es opcional. Si eliges un proveedor en la nube, revisa qué fuentes autorizas y pide el consentimiento de los participantes antes de capturar o compartir su contenido. [Qué recibe cada proveedor](docs/whisperbuddy.md#proveedores) · [Permisos de fuentes](docs/local-context-design.md#permisos).

## Documentación

- [Arquitectura](docs/ARCHITECTURE.md) · [Diseño de interfaz](DESIGN.md) · [Controles y atajos](docs/interface.md)
- [Calendario, PDFs y capturas](docs/integrations.md) · [Compartir pantalla](docs/screen-sharing.md)
- [Despliegue privado, copia y restauración](docs/self-hosted.md)
- [Pruebas reproducibles](docs/validation.md) · [Cómo contribuir](CONTRIBUTING.md) · [Reportar un problema de seguridad](SECURITY.md)

## Licencia

WhisperBuddy es software MIT derivado de NexQ v2.37.0. Conserva el aviso original y las licencias de sus dependencias y modelos. [MIT](LICENSE) · [Procedencia](docs/provenance.md) · [Avisos de terceros](docs/licenses/README.md).

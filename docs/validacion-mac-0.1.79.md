# WhisperBuddy 0.1.79 · Mac

2026-12-24 · Apple Silicon · macOS 14.2+ · [English](validacion-mac-0.1.79.en.md)

Reúne los cambios hechos desde la [0.1.78](validacion-mac-0.1.78.md). El asistente usa la revisión interna 87.

## Qué cambia

- **Notas de una entrevista.** Con Gemini Flash, un modelo lee una vez los documentos autorizados y marca de cada frase lo que quien entrevista no debe saber. Lo que queda sin decidir se trata como privado. [Arquitectura](ARCHITECTURE.md)
- **Lo que no se va a contar.** La pantalla enseña esas marcas y guarda tus cambios en el Mac, solo para esa entrevista. Mandan sobre lo que marque Gemini. [Guía de la interfaz](interface.md)
- **Modelo que lee las notas.** Gemini 3.5 Flash-Lite o Gemini 4 Hydrogen, aparte del modelo de respuestas. Si Hydrogen no está disponible, lee Flash-Lite y la app lo indica.
- **Leer las notas antes de empezar.** Es un permiso aparte y empieza desactivado. Envía enteras la conversación anterior y las carpetas de notas de hasta 40 archivos.
- **Documentos.** Se envían enteros hasta 300.000 caracteres, unas 140 páginas. En conjuntos mayores, el orden combina las palabras y el significado, que se calcula en el Mac.
- **Esperas.** Si Gemini no empieza a contestar en 5 o 10 segundos, según el razonamiento, se envía una segunda petición y responde la primera que llega.
- **PDF escaneados.** Si el reconocimiento de texto rápido falla, la página se lee con la CPU.
- **Limpieza.** Se retiran experimentos terminados, reglas escritas para casos concretos y el material de prueba que ya no se usaba.

## Qué se comprobó

- Pasaron 649 pruebas de Rust (33 ignoradas por defecto), 31 de Python, 217 de Vitest y los seis guiones de interfaz en Chrome con el puente nativo simulado.
- En la auditoría de 810 preguntas, las peticiones conservaron los 2.466 pasajes esperados. Es una comprobación sin red de las fuentes enviadas, no de las respuestas generadas.
- El paquete firmado se instaló y arrancó en un Mac con el historial intacto.

## Límites

- Separar lo privado es una ayuda, no una garantía. Repasa las marcas y cada respuesta antes de decirla, y no autorices un PDF que Gemini no deba leer.
- Sin **Leer las notas antes de empezar**, de la conversación anterior y de Obsidian solo se usan extractos.
- Gemini 4 Hydrogen tarda más en leer y tiene menos lecturas gratuitas al día.
- Una vez abierto con esta versión, el historial no se puede usar con la 0.1.78. [Copia del Mac](whisperbuddy.md#datos-y-copia-del-mac)
- El DMG tiene firma ad hoc, sin notarización de Apple.

# WhisperBuddy 0.1.81 · Mac

2026-12-26 · Apple Silicon · macOS 14.2+ · [English](validacion-mac-0.1.81.en.md)

Reúne los cambios hechos desde la [0.1.80](validacion-mac-0.1.80.md). El asistente usa la revisión interna 93.

## Qué cambia

- **Sesión anterior en una entrevista.** Lo que otra persona pregunta o comenta justo antes o después de una frase reservada se aparta con ella, porque la deja adivinar. La pista del micrófono indica quién se presenta. Vale para lo que Gemini lee junto. Con **Leer las notas antes de empezar** lee la conversación por adelantado, dentro de los límites de tamaño, y sin eso, los extractos que usa cada respuesta. Si ocultas tú una frase, decide también sobre las de alrededor. [Arquitectura](ARCHITECTURE.md)
- **Notas dentro de un repositorio.** En una entrevista, los textos de un repositorio (`.md`, `.txt`, `.rst` y README) reciben, en cuanto una respuesta los usa, la misma lectura y las mismas decisiones que la nota de una carpeta enlazada. **Leer las notas antes de empezar** no los adelanta. De un repositorio solo salen enteros los demás archivos, como el código, la configuración o los datos.
- **Archivos que se dejan fuera.** Cuentan por su nombre y por su sitio en el disco. Git puede conservar otras mayúsculas u otra forma de escribir los acentos.

## Qué se comprobó

- Pasaron 680 pruebas de Rust (33 ignoradas por defecto), 31 de Python, 217 de Vitest y los seis guiones de interfaz en Chrome con el puente nativo simulado.
- En la auditoría de 810 preguntas, las peticiones conservaron los 2.466 pasajes esperados. Es una comprobación sin red de las fuentes enviadas, no de las respuestas generadas.
- El historial sigue en el esquema 16 y el índice de fuentes locales en el 4.
- El paquete firmado se instaló y arrancó en un Mac con el historial intacto.

## Límites

- Con **Archivos completos**, Gemini puede recibir archivos que no mencionas. Úsalo solo en carpetas que puedan salir del Mac.
- Sin ese permiso, una pregunta en un idioma puede no encontrar notas escritas en otro.
- Apartar lo privado es una ayuda, no una garantía. Revisa cada respuesta antes de decirla.
- Las respuestas pueden contener errores. Abre las citas antes de darlas por buenas.
- El DMG tiene firma ad hoc, sin notarización de Apple.

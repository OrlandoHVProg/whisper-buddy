# WhisperBuddy 0.1.78 · Mac

2026-12-20 · Apple Silicon · macOS 14.2+ · [English](validacion-mac-0.1.78.en.md)

Reúne los cambios hechos desde la [0.1.77](validacion-mac-0.1.77.md). El asistente usa la revisión interna 85.

## Qué cambia

- **Entrevistas con PDF.** Los conjuntos pequeños se envían completos. En los grandes se añaden las páginas más cercanas a la pregunta. Estándar usa razonamiento medio y hasta 4.096 tokens con `gemini-3.5-flash-lite`. Breve y Auto-Answer mantienen el bajo.
- **Código.** Se envían funciones completas, las definiciones que importan y las pruebas relacionadas, en más lenguajes. Si la pregunta describe código sin nombrarlo, una petición corta a Gemini propone palabras de búsqueda. Solo lleva la pregunta y la búsqueda se repite en el Mac. [Arquitectura](ARCHITECTURE.md)
- **Idioma.** La app detecta en el Mac si la pregunta está en español o en inglés y pide la respuesta en ese idioma.
- **Auto-Answer.** Las preguntas habladas sobre código usan las mismas fuentes que las escritas. Una respuesta general sin cita se muestra con su aviso.

## Qué se comprobó

- Pasaron 638 pruebas de Rust (38 ignoradas por defecto, tres de ellas ejecutadas aparte), 31 de Python, 210 de Vitest y los seis guiones de interfaz en Chrome con el puente nativo simulado.
- En la auditoría de 810 preguntas, las peticiones conservaron los 2.466 pasajes esperados. Es una comprobación sin red de las fuentes enviadas, no de las respuestas generadas.
- El paquete firmado se instaló y arrancó en un Mac con el historial intacto.

## Límites

- Una respuesta en Estándar tarda unos segundos más que en Breve. Durante una llamada, elige Breve si necesitas la primera frase cuanto antes.
- Gemini recibe las notas de preparación que adjuntas a una entrevista y puede usar cualquier detalle que contengan. Deja fuera lo que no quieras mencionar.
- El DMG tiene firma ad hoc, sin notarización de Apple.

# WhisperBuddy 0.1.80 · Mac

2026-12-25 · Apple Silicon · macOS 14.2+ · [English](validacion-mac-0.1.80.en.md)

Reúne los cambios hechos desde la [0.1.79](validacion-mac-0.1.79.md). El asistente usa la revisión interna 90.

## Qué cambia

- **Archivos completos.** Es un permiso aparte del envío a la nube y empieza desactivado. Con Gemini Flash, los archivos se añaden enteros tras las fuentes elegidas, hasta unos 150.000 caracteres. Si no cabe todo, van los archivos encontrados y los relacionados con ellos. [Arquitectura](ARCHITECTURE.md)
- **Fuentes que ya estaban vinculadas.** Siguen enviando extractos. Al abrir la biblioteca, la app pregunta una vez por cada carpeta con envío a la nube y no marca ninguna de antemano.
- **Entrevistas.** Este permiso no envía tus notas enteras, aunque también estén en un repositorio vinculado. Para eso está **Leer las notas antes de empezar**, que aparta antes lo privado.
- **Respuestas apoyadas en notas.** Una pregunta escrita sobre personas, acuerdos o textos puede responderse solo con las notas. La respuesta avisa de que no se ha comprobado en el código.
- **Notas en repositorios grandes.** La segunda búsqueda conserva las notas que encontró la primera.
- **Palabras de búsqueda.** La petición previa a Gemini usa el menor razonamiento posible y se repite si tarda, dentro del mismo plazo de 2,5 segundos.
- **Espacio de respuesta.** Con Flash-Lite, el razonamiento y la respuesta de una pregunta sobre código comparten 8.192 tokens en Estándar, en lugar de 4.096.
- **Actualización del índice.** Tras un commit, los archivos con el mismo texto conservan sus pasajes. Un símbolo no ASCII junto a un paréntesis ya no detiene la lectura de un repositorio.

## Qué se comprobó

- Pasaron 676 pruebas de Rust (33 ignoradas por defecto), 31 de Python, 217 de Vitest y los seis guiones de interfaz en Chrome con el puente nativo simulado.
- En la auditoría de 810 preguntas, las peticiones conservaron los 2.466 pasajes esperados. Es una comprobación sin red de las fuentes enviadas, no de las respuestas generadas.
- El índice pasó del esquema 3 al 4 sin perder fuentes ni pasajes, y ninguna fuente quedó con el permiso nuevo sin responder a la pregunta.
- El paquete firmado se instaló y arrancó en un Mac con el historial intacto.

## Límites

- Con **Archivos completos**, Gemini puede recibir archivos que no mencionas. Úsalo solo en carpetas que puedan salir del Mac.
- Sin ese permiso, una pregunta en un idioma puede no encontrar notas escritas en otro.
- Las respuestas pueden contener errores. Abre las citas antes de darlas por buenas.
- El índice de fuentes locales no se puede usar con la 0.1.79. Para volver a ella, restaura también tu [copia del Mac](whisperbuddy.md#datos-y-copia-del-mac).
- El DMG tiene firma ad hoc, sin notarización de Apple.

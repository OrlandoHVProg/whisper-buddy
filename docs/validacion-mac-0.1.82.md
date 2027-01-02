# WhisperBuddy 0.1.82 · Mac

2027-01-02 · Apple Silicon · macOS 14.2+ · [English](validacion-mac-0.1.82.en.md)

Reúne los cambios hechos desde la [0.1.81](validacion-mac-0.1.81.md). El asistente usa la revisión interna 95.

## Qué cambia

- **Preguntas que se responden con notas.** Una pregunta escrita que solo encuentra notas de Obsidian tiene su propia instrucción y el mismo nivel de razonamiento que una de código. Se decide cuando ya se sabe todo lo que se envía: si detrás de las notas va código de una fuente con **Archivos completos**, la pregunta sigue la ruta de siempre, que ya razona. Si la pregunta combina notas y conversación, el modelo también razona, salvo en las respuestas breves. [Arquitectura](ARCHITECTURE.md)
- **Lectura previa en una entrevista.** Si hay notas o una conversación anterior que Gemini Flash puede recibir, la app pregunta al preparar la sesión si puede leerlas enteras. Sin respuesta no se crea la entrevista. Se cambia después en **Leer las notas antes de empezar**. [Interfaz](interface.md)
- **«Ignora las notas».** La petición vale en cualquier pregunta escrita, también con conversación, con **Archivos completos** y en todas las longitudes de respuesta. Las notas que eliges para esa pregunta se mantienen.
- **Notas de un repositorio en una entrevista.** Un README u otro texto de un repositorio cuenta como nota, y una respuesta sobre código recuerda que hay notas que no se cuentan.
- **Respuestas sin citas.** Una respuesta terminada sobre código o notas que no cita nada se muestra con su aviso. Una cita que no corresponde a ninguna fuente se sigue rechazando, también si lleva un espacio tras el corchete.

## Qué se comprobó

- Pasaron 686 pruebas de Rust (33 ignoradas por defecto), 31 de Python, 218 de Vitest y los seis guiones de interfaz en Chrome con el puente nativo simulado.
- En la auditoría de 810 preguntas, las peticiones conservaron los 2.466 pasajes esperados. Es una comprobación sin red de las fuentes enviadas, no de las respuestas generadas.
- El historial sigue en el esquema 16 y el índice de fuentes locales en el 4.
- El paquete firmado se instaló y arrancó en un Mac con el historial intacto.

## Límites

- Con **Archivos completos**, Gemini puede recibir archivos que no mencionas. Úsalo solo en carpetas que puedan salir del Mac.
- Sin ese permiso, la respuesta se basa en los extractos que encuentra la búsqueda. Puede no incluir una nota, sobre todo si está escrita en otro idioma.
- Apartar lo privado es una ayuda, no una garantía. Revisa cada respuesta antes de decirla.
- Las respuestas pueden contener errores. Abre las citas antes de darlas por buenas.
- El DMG tiene firma ad hoc, sin notarización de Apple.

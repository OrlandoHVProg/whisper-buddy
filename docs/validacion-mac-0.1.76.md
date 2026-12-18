# WhisperBuddy 0.1.76 · Mac

2026-12-18 · Apple Silicon · macOS 14.2+ · [English](validacion-mac-0.1.76.en.md)

Reúne los cambios hechos desde la [0.1.69](validacion-mac-0.1.69.md). El asistente usa la revisión interna 78.

## Qué cambia

- **Reunión nueva.** Los PDF y las fuentes guardados en el perfil aparecen sin marcar. «Preparar otra sesión» conserva los que usó la sesión de origen.
- **Biblioteca.** Las reuniones de una y de varias sesiones comparten margen, línea de datos y columna de controles. El grupo muestra la fecha de la última sesión.
- **Cabecera.** La biblioteca, la reunión y la captura comparten una barra de 68 px. Los avisos de progreso flotan sobre el contenido.
- **Barra de desplazamiento.** La biblioteca, la transcripción, las respuestas, la preparación y Ajustes reservan su ancho (`scrollbar-gutter: stable`). Con las barras siempre visibles, el contenido perdía 13 px al aparecer una.
- **Selectores.** Los 22 siguen siendo elementos `select`. Su lista usa `appearance: base-select` y los colores de la app. Al elegir dónde buscar en la biblioteca, el foco se queda en el selector.
- **Respuestas técnicas.** Mejoras en la selección de notas, las citas y las instrucciones para preguntas de código. [Arquitectura](ARCHITECTURE.md)
- **Gemini.** Las preguntas de código se reintentan una vez ante un 503, aunque llegue tarde, dentro del plazo de 45 s.

## Qué se comprobó

- Pasaron 654 pruebas de Rust (36 ignoradas), 31 de Python, 200 de Vitest y los seis guiones de interfaz en Chrome con el puente nativo simulado.
- En la auditoría de 810 preguntas, las peticiones conservaron los 2.466 pasajes esperados. Es una comprobación sin red de las fuentes enviadas, no de las respuestas generadas.
- En el WebKit de macOS 27.3, la biblioteca mide lo mismo con barra y sin ella. La lista se abre con ratón y teclado, y Escape cierra primero la lista y después el diálogo.
- En la ventana flotante de 510, 650 y 690 px de ancho caben todos los proveedores de la lista.
- El actualizador rechazó un archivo alterado y una versión incorrecta, e instaló el paquete firmado en un ensayo local.

## Límites

- Una fuente nueva que se guarda en el perfil se añade también a las reuniones que ya existen en él. Solo las nuevas la reciben sin marcar.
- Las listas con el estilo de la app se probaron en macOS 27.3. Donde WebKit no las admite, se abre la lista del sistema.
- El DMG tiene firma ad hoc, sin notarización de Apple.

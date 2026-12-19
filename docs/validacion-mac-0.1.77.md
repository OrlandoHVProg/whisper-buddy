# WhisperBuddy 0.1.77 · Mac

2026-12-19 · Apple Silicon · macOS 14.2+ · [English](validacion-mac-0.1.77.en.md)

Reúne los cambios hechos desde la [0.1.76](validacion-mac-0.1.76.md). El asistente usa la revisión interna 80.

## Qué cambia

- **Buscar en la reunión.** Se unen las intervenciones más cercanas por palabras y por significado, también de un idioma a otro. Cada una trae la siguiente. Usa el modelo E5 incluido en la app, sin conexión.
- **Auto-Answer.** Deja de tratar como pregunta las frases en inglés que solo empiezan con una palabra interrogativa. Reconoce preguntas con repeticiones, preposición al final o una coletilla de cierre.
- **Respuestas técnicas.** En Estándar, las preguntas escritas a `gemini-3.5-flash-lite` usan razonamiento medio y hasta 4.096 tokens. Breve y Auto-Answer mantienen el bajo. [Arquitectura](ARCHITECTURE.md)
- **Fuentes del perfil.** Un PDF o una fuente nueva se une solo a la sesión donde se añade.
- **Cálculo local.** Se retira el evaluador que calculaba resultados de funciones sencillas.

## Qué se comprobó

- Pasaron 612 pruebas de Rust (37 ignoradas por defecto, tres de ellas ejecutadas aparte), 31 de Python, 210 de Vitest y los seis guiones de interfaz en Chrome con el puente nativo simulado.
- En la auditoría de 810 preguntas, las peticiones conservaron los 2.466 pasajes esperados. Es una comprobación sin red de las fuentes enviadas, no de las respuestas generadas.
- El paquete firmado se instaló y arrancó en un Mac con el historial intacto.

## Límites

- La respuesta técnica en Estándar tarda unos segundos más que en Breve. Durante una llamada, elige Breve si necesitas la primera frase cuanto antes.
- En una reunión terminada, la primera pregunta tarda unos 3 s más mientras se carga el modelo de búsqueda.
- El DMG tiene firma ad hoc, sin notarización de Apple.

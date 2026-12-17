# WhisperBuddy 0.1.69 · Mac

2026-12-17 · Apple Silicon · macOS 14.2+ · [English](validacion-mac-0.1.69.en.md)

La 0.1.69 incluye la revisión interna 67 del asistente. Los números de revisión de los ensayos identifican la lógica de la petición y de la lectura de la respuesta. No son versiones públicas de la aplicación.

## Qué se comprobó

- En una auditoría local de 810 preguntas sobre 81 parejas de fuentes sintéticas, las peticiones conservaron los 2.466 pasajes esperados. La cobertura ya era completa en la [0.1.68](validacion-mac-0.1.68.md).
- Al volver a leer 1.659 respuestas en dos modos, la revisión 67 conservó las respuestas positivas ya aceptadas por la 66. En ambos modos recuperó una respuesta válida sobre un cargo omitido y rechazó otra que solo resolvía parte de lo pedido. Son dos casos distintos entre 3.318 reproducciones.
- Pasaron 638 pruebas de Rust, tres grupos técnicos adicionales, 31 pruebas de Python y 199 de interfaz. Se comprobó también el paquete de actualización firmado con un servidor local, incluidas las pruebas de paquete modificado y versión incorrecta.
- El DMG comunitario se montó en modo de solo lectura y se comprobaron firma ad hoc, versión, arquitectura, permisos, recursos y coincidencia con el ejecutable compilado. La prueba nativa cubrió PDF con texto y escaneados.

## Cómo interpretar las pruebas

La cobertura mide qué información se envía. La reproducción mide cómo se interpreta una respuesta fija. Ninguna mide por sí sola el acierto o la latencia de una generación nueva. La comprobación de expresiones se limita a operaciones compatibles y no ejecuta el código del repositorio.

La [comparación de las revisiones 57, 66 y 67](ingenieria-67-20261217.md) incluye los intentos sin respuesta. Gemini devolvió un 503 en los dos lados de la primera pareja de la 57 y la 67. No hay evidencia suficiente para comparar la precisión en línea de la 67 ni para acreditar el objetivo de dos series de 24/30 respuestas correctas, con citas y guardadas en menos de cinco segundos. [Comparaciones anteriores](ingenieria-57-64-20261217.md)

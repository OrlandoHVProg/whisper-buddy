# WhisperBuddy 0.1.51 · Validación local en Mac

[English](validacion-mac-0.1.51.en.md) · 2026-12-13 · Apple Silicon · Código `9fe0d60`

## Qué cambia en una entrevista

Puedes añadir los PDF también en el segundo paso de preparación. La lista muestra el último adjunto y distingue archivos con el mismo nombre por su posición, sin mostrar la ruta. El contador separa los documentos incluidos de los que pueden aportar extractos a Gemini. Si excluyes y vuelves a incluir un archivo, revisa su permiso.

**Si un escaneo antiguo solo mostraba la numeración, vuelve a adjuntar el original.** El detector anterior buscaba contenido en la parte central. Una página corta podía quedar totalmente fuera de esa zona. Ahora se ocultan únicamente las líneas digitales del margen antes de buscar indicios de una imagen en toda la página. Vision conserva el orden de lectura y el número físico de página. Las páginas vacías y los encabezados o pies sin cuerpo evitan el OCR.

En preguntas directas, el buscador distingue idioma desconocido de traducción. Para recuperar un pasaje traducido sin coincidencia léxica suficiente, compara la pregunta y su objeto con una misma frase. Comprueba unidades en singular y plural y evita atribuir al equipo una cifra que corresponde a sus integrantes. Las representaciones de la pregunta se reutilizan solo durante esa consulta.

## Recuperación con PDF sintéticos

Se usaron los mismos PDF en la 0.1.50 y la 0.1.51, con permisos por archivo y una base de reuniones temporal en memoria. Una comparación exige todas las frases de referencia en los extractos y páginas correctos. Una ausencia exige cero pasajes. Los controles directos se puntúan aparte. Puede haber pasajes adicionales en los aciertos. La [metodología histórica](pdf-retrieval.md) y los [casos reproducibles](../src-tauri/tests/fixtures/pdf-interview/regression51/README.md) explican cómo repetir la prueba.

| Preguntas y formato | Comparaciones | Ausencias correctas | Directas | Total |
| --- | ---: | ---: | ---: | ---: |
| 1.248 históricas en texto | 441 → 441 / 520 | 380 → 385 / 520 | 123 → 128 / 208 | 944 → 954 |
| Las mismas con pie digital | 388 → 418 / 520 | 392 → 385 / 520 | 111 → 124 / 208 | 891 → 927 |
| 180 nuevas en texto | 44 → 44 / 60 | 48 → 48 / 60 | 27 → 29 / 60 | 119 → 121 |
| Las mismas con pie digital | 19 → 42 / 60 | 54 → 49 / 60 | 11 → 28 / 60 | 84 → 119 |
| Primeras 96 en dos columnas | 19 → 19 / 30 | 24 → 24 / 30 | 11 → 14 / 36 | 54 → 57 |
| Primeras 96 escaneadas sin pie | 18 → 18 / 30 | 26 → 26 / 30 | 11 → 14 / 36 | 55 → 58 |

Se cuentan una sola vez las consultas escritas. El turno seleccionado, las maquetaciones y las repeticiones son controles. [Resultados por pregunta](../src-tauri/tests/fixtures/pdf-interview/regression51/results.csv) · [Resumen por categoría](../src-tauri/tests/fixtures/pdf-interview/regression51/summary.csv). Los dos grupos independientes de 96 y 84 preguntas se cerraron antes de evaluarlos. La primera pasada descubrió la pérdida de contenido en los márgenes. Se corrigió con una prueba nativa de nueve páginas y se repitió el primer grupo. El segundo se reservó hasta después de esa corrección.

### Qué queda por mejorar

- En texto, las seis tandas nuevas de comparaciones y ausencias obtuvieron 13, 15, 16, 14, 16 y 18 de 20. Son **92/120 (76,7 %)**. El objetivo del 80 % sostenido sigue abierto. De las preguntas directas, se recuperaron 12/30 en español y 17/30 en inglés, frente a 12 y 15.
- En las preguntas directas históricas de texto, nueve fallos se corrigieron y se perdieron cuatro aciertos. Faltan 17 para volver a la referencia de 145/208 anterior a la 0.1.50.
- Con pie digital, el extractor encontró 176/180 frases de referencia frente a 68/180. Al disponer de más contenido, la búsqueda devolvió también pasajes relacionados para cinco preguntas nuevas sin respuesta que antes quedaban vacías. Conviene comprobar el dato concreto en la página citada.
- Estas pruebas miden recuperación local. La precisión de las respuestas de Gemini con citas en menos de cinco segundos requiere una prueba independiente. No se hicieron llamadas a proveedores.

## Interfaz y aplicación

[Ajustes, permisos y flotante](interface.md) se revisaron en español e inglés. Se comprobaron 140 combinaciones de tamaño, pestaña, motor de navegador e idioma en Ajustes. En 760 × 580 se ven los controles y el pie con Actualizaciones y WhisperDev. Al volver desde Actualizaciones se conserva la sección y el foco. En el flotante a 510 × 330, cada pista tiene su propio reintento. Los avisos dejan 25 px más de altura para la transcripción y la respuesta, que siguen repartidas al 50 %. Se puede recorrer Vista con el teclado y salir con Escape.

Pasaron 189 pruebas de interfaz con Vitest y 419 de Rust. Quedaron una omitida en Vitest y 28 excluidas de la ejecución ordinaria de Rust. Se ejecutaron aparte seis pruebas con E5 y el banco de PDF. Las 96 comprobaciones de navegador con integración simulada cubrieron interfaz, ciclo de reunión, experiencia de uso y actualizaciones. Las pruebas nativas incluyeron PDFKit, Vision y calendario. Falta una revisión con VoiceOver durante una llamada real.

La instalación local usa firma local para este Mac. En el momento de la prueba, la versión pública era la [0.1.50 de WhisperDev](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.50).

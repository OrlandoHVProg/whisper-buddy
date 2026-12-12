# WhisperBuddy 0.1.49 · Validación local

[English](validacion-mac-0.1.49.en.md) · 2026-12-13 · Apple Silicon · Base pública [0.1.48](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.48)

La actualización mejora la recuperación de referencias y reduce la espera de Gemini Live. Las preguntas abiertas de comportamiento siguen siendo el punto débil. Para verificar una decisión, abre el fragmento citado y comprueba la cifra, la condición y el estado de aprobación.

## Notas y código

Se usaron índices locales temporales. Las preguntas no se enviaron a un modelo en estas mediciones. Una cita cuenta como acierto si contiene el pasaje esperado o, en las pruebas de código, la línea fijada. La posición se mide entre las cinco primeras citas.

| Prueba | 0.1.48 | 0.1.49 |
| --- | ---: | ---: |
| Markdown y Git ficticios, primera posición | 39/43 | 41/43 |
| Mismo conjunto, primeras cinco | 43/43 | 43/43 |
| Exclusiones correctas | 11/11 | 11/11 |
| Tres notas de proyecto y el repo, primeras cinco | 11/12 | 11/12 |
| Código, 18 preguntas conocidas | 8/18 | 17/18 |
| Comportamiento, 12 preguntas exploratorias | 0/12 | 2/12 |
| Otros ocho módulos, preguntas independientes | 2/8 | 4/8 |

Las 18 preguntas conocidas incluyen cinco con identificadores, cinco descripciones de implementación y ocho preguntas abiertas. La candidata recuperó 5, 5 y 7 líneas respectivamente. Para el permiso de PDF encontró la prueba por sesión en lugar de la línea fijada. Las 12 preguntas exploratorias sirvieron para ampliar el vocabulario. El archivo correcto apareció en 8 de 12, con evidencia suficiente en dos consultas y parcial en tres. Los ocho casos independientes se fijaron por separado. Se ganaron tres líneas y se perdió una sobre la validación de pendientes. La primera posición se mantuvo en 1/8. Con el grafo vigente y con FTS5 se obtuvieron los mismos aciertos. Estas muestras de un solo proyecto no permiten inferir la exactitud de las respuestas de un modelo.

La comparación con notas reales detectó una regresión al buscar una constante en mayúsculas. Tras corregir la prioridad de las declaraciones explícitas se recuperaron ocho citas en primera posición y pasaron los cuatro controles de exclusión. Las consultas de comportamiento pueden costar más. En el conjunto exploratorio, bajo carga compartida, la mediana de las medianas de FTS5 subió de 62 a 98 ms. El límite de búsqueda en la aplicación sigue siendo 400 ms.

Tras editar las notas se repitieron las 12 preguntas. Se encontraron 10 referencias en la versión anterior y 11 en la candidata, con siete en primera posición en ambas y las cuatro exclusiones respetadas. La referencia que faltaba era el atajo de **Responder** en el README en inglés. Al pedir una combinación de teclas, la búsqueda ahora da prioridad a las líneas donde aparecen juntas la acción y las teclas. La [guía de interfaz](interface.en.md) con **⌘↩** pasó a primera posición. Se conserva la puntuación de 11/12 porque el archivo esperado seguía siendo el README. Un control adicional con seis formulaciones en inglés y español pasó de cuatro a seis resultados con la combinación entre las cinco primeras citas. Se usaron esas preguntas durante el ajuste.

En dos pasadas de Ollama con Gemma 3 4B sobre la transcripción guardada del guion bilingüe de 50 minutos, las diez respuestas de cada pasada cumplieron los criterios de contenido y citas en cinco segundos. Las medianas de 678 y 657 ms se midieron desde la pregunta ya transcrita, antes del ajuste de atajos.

En el [piloto local](validation.md#recuperación-nativa-con-markdown-y-git), Ollama con Gemma 3 4B identificó los 37 días de una nota ficticia y los tres intentos configurados en Git, aunque el último commit indicaba dos. Se abrieron las dos citas y el acceso para la nube devolvió cero fragmentos. La consulta en frío tardó 6,76 s. En una pasada con 10.000 notas, el índice tardó 5,68 s y el percentil 95 de 100 búsquedas fue 5,24 ms. Bajo carga concurrente se midieron también 19,36 s y 30,77 ms.

## Gemini en la app instalada

Se reprodujeron dos pistas bilingües sintéticas a velocidad normal en una entrevista sin adjuntos, fuentes ni reunión anterior. Se preguntó por el acuerdo de 30 días y el cambio pendiente a 90. Se repitió la misma pregunta, con lo que aumentó el número de intervenciones. Las muestras miden la espera hasta la respuesta completa y no sustituyen diez preguntas distintas con habla espontánea.

| Proveedor y entrada | Tiempo total | Tramas de audio enviadas |
| --- | ---: | ---: |
| Flash | 0,756 s | 0 |
| Live con voz, tres intentos | 5,069 / 3,872 / 3,704 s | 23 cada uno |
| Live con silencio digital | 2,545 s | 0 |
| Live en pausa | 3,298 s | 0 |

En un control con 0.1.48 se midieron 15,49 s con voz y 10,76 s en pausa. Con la entrega al terminar la generación, antes de recortar el silencio, se midieron 5,63 y 3,41 s. El modelo Live predeterminado aprovecha el evento [generationComplete](https://aistudio.google.com/api-reference/live#BidiGenerateContentServerContent). Si los tokens del servicio llegan después, el registro puede carecer de ese dato. Los contadores locales son independientes. Cuando hay voz continua, recortar los extremos en silencio puede no ahorrar ningún byte.

Las tres respuestas con voz mantuvieron el acuerdo y la negativa. Dos mencionaron 90 días sin citar el turno que contenía esa cifra. La tercera omitió la cifra propuesta. Se añadió después el aviso de plazos sin respaldo literal, probado con texto, cifras y palabras en ambos idiomas. El aviso no modifica las citas. **Contrastar** señala también los grupos sin citar. Comprueba los textos antes de decidir. La presencia de dos citas no demuestra que la conclusión sea correcta.

## Alcance y distribución

Las mediciones de Gemini y el ensayo de Ollama corresponden a la instalación de validación `059de98`, anterior al aviso de plazos, al ajuste de los bytes de entrada y a los últimos cambios en el índice. La llamada de 50 minutos sigue documentada en [0.1.48](validacion-mac-0.1.48.md). El historial y los permisos se verificaron contra una copia con la app cerrada.

Pasaron 138 pruebas de frontend, con una omitida, y 268 de Rust en `e109390`, con 19 opcionales excluidas de la ejecución normal. Se ejecutaron aparte pruebas de recuperación, permisos, escala, historial, migración y Ollama. Pasaron 96 casos en Chrome con el puente Tauri simulado, las pruebas nativas de PDF, Vision y calendario y seis comprobaciones sin conexión del empaquetado. Clippy conserva las mismas 34 advertencias de la base. El análisis de npm no encontró vulnerabilidades conocidas en las dependencias instaladas.

La primera actualización de un índice antiguo puede ocupar CPU y retrasar otras escrituras del índice. Las migraciones grandes preparan los metadatos antes de escribir, verifican la identidad de cada referencia y reconstruyen FTS5 en una transacción por repositorio. Con 2.048 fragmentos sintéticos se midieron 533 ms al reemplazarlos uno a uno y 23 ms en lote. Actualizar una copia parcialmente migrada de cinco repositorios tardó 77,51 s y repetirla 239 ms, con comprobación de integridad después de cada pasada. Conserva una [copia antes de actualizar](whisperbuddy.md#datos-y-copia-del-mac).

El [procedimiento de distribución](DEVELOPMENT.md#ensayar-y-notarizar-la-distribución-pública) separa las imágenes ad hoc, local y de ensayo. Se comprobó la firma, el manifiesto de recursos, la integridad y la carga de ONNX. Falta una identidad Developer ID Application válida. No se envió nada a Apple ni se probó la aceptación de Gatekeeper en otro Mac. La descarga publicada sigue siendo la 0.1.48.

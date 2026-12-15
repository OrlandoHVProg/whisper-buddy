# Comparación de WhisperBuddy con Gemini 3.5 Flash-Lite

2026-12-15 · macOS Apple Silicon · [Resultados de cada intento](comparacion-gemini-0.1.50-0.1.52-0.1.67.csv)

**La 0.1.67 sigue en evaluación local.** Hubo 13 respuestas HTTP 503 en 15 intentos. Ninguna pregunta tuvo dos respuestas guardadas y ninguna versión logró un acierto dentro de plazo. Este ensayo no permite establecer una clasificación de calidad entre versiones. La corrección posterior de la búsqueda mejoró la cobertura en pruebas locales. Falta medir sus respuestas con Gemini cuando el servicio pueda completar suficientes solicitudes.

## Qué versiones se compararon

El [20/30 de Transfer](validacion-mac-0.1.50.md) corresponde a `c20952e`, una compilación de la rama 0.1.50. Incluía 10/18 aciertos en ingeniería. [Product](validacion-gemini-7e489c6.md) registró 7/18. La etiqueta final `v0.1.50` apunta a otro commit. Ni esos grupos mixtos ni las [dos series recientes de ingeniería](validacion-ingenieria-revision-48.md) permiten atribuir el cambio de rendimiento a una versión por sí solos.

La comparación en vivo incluyó Transfer, la publicación 0.1.52 y la revisión 49 de la rama local 0.1.67. Añadimos la etiqueta 0.1.50 al control sin red para comprobar qué enviaba la distribución definitiva. Cada compilación usó sus propios métodos de búsqueda, construcción de la petición, lectura de la respuesta y guardado. Las diferencias entre versiones miden el conjunto. No aíslan el efecto de una sola instrucción.

## Cinco preguntas idénticas para las tres versiones

| Compilación | Evidencia completa | Errores 503 | Guardadas | Correctas con citas | También en menos de 5 s |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0.1.50 Transfer | 4/5 | 5 | 0 | 0 | 0/5 |
| 0.1.52 publicada | 4/5 | 4 | 1 | 0 | 0/5 |
| 0.1.67 revisión 49 | 4/5 | 4 | 1 | 1 | 0/5 |

En J02 la publicada tardó 3.137 ms. Describió correctamente la mutación de la lista y citó la regla. Omitió cómo cambiar la selección y comprobar el nuevo resultado y el estado de las dos entradas. El esquema enviado solo contemplaba el comportamiento actual, la decisión y sus referencias. La respuesta original ya carecía de la solución antes de mostrarla.

En J05 la revisión 49 distinguió el recuento actual del número de valores positivos distintos. Propuso un conjunto sin modificar la entrada, conservó las dos citas y verificó los resultados 2 y 0. La búsqueda duró 18 ms, la solicitud comenzó a los 55 ms y tanto las cabeceras como el primer texto llegaron a los 12.029 ms. El guardado se confirmó a los 12.059 ms. El proveedor informó de 1.362 tokens de razonamiento. Estos datos no permiten separar el tiempo en cola del tiempo de cálculo.

En las 15 consultas la búsqueda local tardó entre 7 y 45 ms. El estado 503 figura en las cabeceras HTTP de los trece fallos. El ensayo no identifica la causa interna de esas respuestas del servicio.

El banco contenía tres preguntas en español y dos en inglés. Antes del ensayo se fijaron el orden, los textos, el repositorio sintético, las notas con distractores y la rúbrica. Se verificaron cuatro referencias ejecutables en Node. La tarea restante pedía una decisión de arquitectura, la operación atómica, un coste y una prueba de concurrencia sin exigir código. Ninguna solicitud incluyó la solución de referencia. Los bloques rotaron entre Transfer (T), publicada (P) y local (L) en orden TPL, PLT, LTP, LPT y PTL. No se repitió ningún intento de la misma versión. Tras dos errores 503 seguidos se esperó al menos 90 segundos. El intervalo mínimo entre inicios de petición fue de 14,221 segundos. No hubo errores 429.

Se usó el formulario React de cada versión con envío instrumentado, el comando nativo real, datos aislados y una única llamada por intento. Las tres usaron Gemini 3.5 Flash-Lite, nivel MEDIUM, longitud estándar y un máximo de 2.560 tokens de salida. El reloj comienza al activar el botón y termina al releer el texto guardado y comprobar su coincidencia y fuentes. Excluye la indexación inicial, el resto de la pantalla, la transcripción y la voz. Un primer fragmento no vale como respuesta. Las columnas de búsqueda, inicio, cabeceras y primer texto proceden del reloj de la consulta nativa. El tiempo final y el guardado se miden desde el clic.

Se revisaron las salidas en orden aleatorio con las referencias y la rúbrica, ocultando la identificación del binario y la latencia en la lista de textos. Quien calificó también preparó las tareas y conocía la disponibilidad por intento. Sin otra calificación independiente, hay riesgo de sesgo. Los errores 503, los rechazos, las respuestas parciales y los errores de contenido o citas se mantienen en el denominador. Se verificaron las rutas, las líneas y el contenido literal de los pasajes enviados y citados. En 13/15 los cuerpos enviados coincidieron con el ensayo local. En J01 tanto Transfer como la publicada sustituyeron el quinto pasaje por otro archivo ajeno a la pregunta. En ambos casos las dos fuentes requeridas se mantuvieron.

## Qué recibe el modelo

El ensayo sin red reconstruyó las peticiones de 60 preguntas anteriores y de las cinco nuevas. Para contar un archivo requerido se exigió la definición de la función o el texto de la regla. Una importación aislada no bastaba. Los archivos adicionales se suman por pregunta. El tamaño es la mediana de bytes de JSON compacto en UTF-8. Incluye la configuración de generación y excluye las cabeceras de red.

| Código | Commit | Preguntas completas | Archivos necesarios presentes | Archivos adicionales | Instrucción | Petición |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 0.1.50 Transfer | `c20952e` | 60/65 | 132/137 | 84 | 893 | 2.127 |
| 0.1.50 etiquetada | `c4059cc` | 60/65 | 132/137 | 84 | 401 | 2.523 |
| 0.1.52 publicada | `aef9a6e` | 60/65 | 132/137 | 84 | 401 | 2.523 |
| 0.1.67 revisión 49 | `d9811b4` | 64/65 | 136/137 | 4 | 1.380 | 2.360 |
| 0.1.67 con búsqueda corregida | `ee3e7af` | 65/65 | 137/137 | 4 | 1.381 | 2.374 |

- Transfer y la publicada dirigieron 53 de 65 preguntas a la lectura del comportamiento actual. En la publicada, el esquema de esas 53 carecía de campos para propuesta y verificación. Esto afectó incluso a peticiones que exigían una corrección o una decisión de arquitectura. Una petición breve de ese tipo puede omitir parte del trabajo solicitado.
- La etiqueta 0.1.50 y la 0.1.52 usaron instrucciones y configuración idénticas en 65/65. El cuerpo completo coincidió en 60/65. En las otras cinco varió el orden de las fuentes y en una también el conjunto de pasajes. Transfer y la revisión 49 compartían el nivel y la configuración de generación, pero las instrucciones diferían en los 65 casos.
- La revisión 49 recuperó A06, A15, B09 y B17. Las tres versiones omitieron la función auxiliar de J03. La búsqueda interpretaba parte de la palabra «llamador» como una petición de grafo y reducía de ocho a cinco el espacio disponible. Varias notas ocuparon los puestos que necesitaba la definición importada.
- La corrección distingue términos de estructura de coincidencias dentro de palabras e identificadores. Frente a la revisión 49 cambió dos peticiones de 65. En J03 recuperó la función y en A22 añadió la importación y renumeró correctamente la cita de la regla. Las otras 63 peticiones conservaron el mismo JSON.

Se probaron además diez casos nuevos de desarrollo centrados en funciones importadas y normas con distractores. La cobertura pasó de 7/10 a 10/10. Se recuperaron R04, R05 y R09, sin alterar los otros siete cuerpos. Este control dirigido comprueba la búsqueda y no estima la tasa de aciertos finales. El banco anterior de 810 preguntas mantuvo sus 2.466 pasajes. Pasaron 586 pruebas de biblioteca, dos auditorías activadas aparte, 199 pruebas de interfaz y 23 de evaluación en Python. Quedaron 34 pruebas de biblioteca omitidas por defecto y una de interfaz omitida.

## Experimento pendiente de validación en vivo

En una compilación experimental se acortaron las instrucciones de corrección, manteniendo el lector, las claves de respuesta y las reglas de citas. De 65 peticiones solo cambiaron las instrucciones de 59. Las seis restantes coincidieron por completo. Las fuentes, su orden, los cálculos locales, la pregunta y la configuración coincidieron en todas. Para esas 59, el tamaño total de las instrucciones bajó de 82.636 a 65.717 bytes (20,5 %) y el de las peticiones de 141.932 a 125.013 bytes (11,9 %). El prototipo se mantiene fuera de la aplicación. Reducir bytes no demuestra una mejora de latencia ni de calidad.

La [última validación de 60 preguntas](validacion-ingenieria-revision-48.md) encontró que 29 de los 31 aciertos tardíos ya superaban el límite antes del primer texto. El siguiente piloto debe comparar únicamente las instrucciones, alternar el orden de las variantes y revisar pérdidas por caso. Si la disponibilidad o el tiempo hasta el primer texto impiden alcanzar el objetivo, hay que reservar las series nuevas. Para publicar se siguen exigiendo dos series consecutivas de 30 preguntas inéditas de ingeniería, con al menos 24 respuestas completas, correctas, citadas y guardadas en menos de 5.000 ms en cada una con el mismo binario.

## Comprobación del recuento

```sh
python3 -B src-tauri/tests/fixtures/technical-qa/audit_engineering.py --compare-revisions docs/comparacion-gemini-0.1.50-0.1.52-0.1.67.csv
```

El control valida orden, emparejamiento, nivel, presencia de evidencia declarada, plazos y recuentos. No puede volver a calificar el contenido con el CSV anonimizado. El piloto no se puede usar como certificación de publicación. Prefijos SHA-256 del banco común `822ba0adb2b72e43` y de los ejecutables instrumentados de Transfer `1920fca4894b`, publicada `c09fd75e2924`, revisión 49 `28bbb74ecd5e`, etiqueta 0.1.50 `4371d6958792`, búsqueda corregida `3bc0926eb02d` y prototipo `3c769ad61eb4`.

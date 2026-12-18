# WhisperBuddy 0.1.50 · Validación de la versión pública

[English](validacion-mac-0.1.50.en.md) · 2026-12-13 · macOS Apple Silicon

La revisión `03e9566` pasó 415 pruebas de Rust. La ejecución general omitió 27. Entre ellas, las cinco comprobaciones multilingües y la de firma de actualizaciones pasaron por separado. La [evaluación de PDF en entrevistas](pdf-retrieval.md) incluye primeros intentos, repeticiones, regresiones y tiempos de respuesta de Gemini. Se puntúan por separado la recuperación local y la respuesta completa. La meta de cinco segundos con citas sigue sin acreditarse para el modelo recomendado.

## Evaluación anterior de respuestas sobre código

**La candidata `35482cf` no ha superado la validación.** Las pruebas con Gemini se interrumpieron por límites de uso. La meta exige 24/30 en total y 15/18 en ingeniería. Ninguna batería completa cumplió ambas condiciones.

En la última batería inédita completa, `74701b1` (product), hubo 16/30 aciertos con citas en menos de cinco segundos, con 7/18 en ingeniería. Estos resultados corresponden a una compilación anterior. Se midieron preguntas escritas con `gemini-3.5-flash-lite`. Quedan fuera el reconocimiento de voz, el tiempo desde el fin del habla y las comparaciones con otros productos.

## Cambios e instalación

Esta versión incorpora los cambios locales de la [0.1.49](validacion-mac-0.1.49.md). En JavaScript y TypeScript algunos fragmentos llevan indicaciones sobre mutación de arreglos, orden estable o redondeo. El asistente distingue el comportamiento del código de una propuesta y pide comprobar el cambio con los datos de la pregunta. La búsqueda local relaciona código y notas y comprueba el permiso de cada fragmento. Pulsa los números de las citas para comprobar si las líneas justifican la respuesta.

Haz una copia de los datos y cierra la aplicación antes de actualizar. Si vienes de la 0.1.48 o anterior, instala el DMG una vez y actualiza los repositorios antiguos. La edición comunitaria tiene firma ad hoc sin notarizar. Los siguientes paquetes de actualización se verifican antes de instalar. Las ediciones con firma propia mantienen su vía de actualización.

## Resultados

| Compilación y batería | Casos | Correctas con citas | <5 s | Ambas | Mediana ms | p95 ms |
|---|---:|---:|---:|---:|---:|---:|
| `b8e55ea` · blind | 30 | 19 | 27 | **18** | 3474.5 | 5505 |
| `1f487b9` · blind (repetida) | 30 | 20 | 26 | **17** | 3506.5 | 5693 |
| `20bbc2d` · reserve | 30 | 15 | 27 | **15** | 3359.5 | 5563 |
| `2fdbf1e` · reserve (repetida) | 30 | 17 | 29 | **16** | 3626 | 4959 |
| `4bf552a` · fresh | 30 | 22 | 24 | **19** | 3879.5 | 7314 |
| `c20952e` · transfer | 30 | 21 | 29 | **20** | 3276.5 | 4761 |
| `fc37627` · general | 30 | 24 | 21 | **16** | 3867 | 6160 |
| `74701b1` · general (repetida) | 30 | 11 | 30 | **11** | 785 | 1462 |
| `74701b1` · product | 30 | 16 | 29 | **16** | 866 | 1512 |
| `3422348` · independent | 26 | 14 | 13 | **8** | 4738 | 7821 |
| `35482cf` · field | 1 | 0 | 0 | **0** | — | — |

En `3422348` (independent) se enviaron 26 de 30 preguntas. Gemini devolvió HTTP 429 en 4. Hubo 14 aciertos con citas y 8 dentro del plazo. Quedaron 4 preguntas sin ejecutar.

En la candidata `35482cf` (`field`), el primer envío devolvió HTTP 429 después de una pausa de cinco minutos. La app recuperó seis fragmentos de Git y dos de notas en 15 ms. Gemini no generó respuesta. Las 29 preguntas restantes siguen sin ejecutar. Este intento cuenta como fallo y no permite estimar la precisión de esta compilación.

Cada batería usa proyectos distintos. La primera pasada de cada una era inédita cuando comenzó. Las repeticiones solo sirven para detectar regresiones. Con estas filas no se puede atribuir una diferencia a un cambio concreto de instrucciones. [Mediciones, líneas enlazadas y dictamen por pregunta](../src-tauri/tests/fixtures/technical-recorded/gemini-0.1.50.csv).

### Última batería inédita completa · `74701b1`

| Grupo | Casos | Correctas con citas | <5 s | Ambas | Mediana ms | p95 ms |
|---|---:|---:|---:|---:|---:|---:|
| Comportamiento | 6 | 4 | 5 | **4** | 723 | 1108 |
| Contraste | 6 | 5 | 6 | **5** | 822 | 1084 |
| Ingeniería | 18 | 7 | 18 | **7** | 931.5 | 2476 |
| Proyecto A | 10 | 5 | 10 | **5** | 704 | 1512 |
| Proyecto B | 10 | 5 | 10 | **5** | 924 | 2476 |
| Proyecto C | 10 | 6 | 9 | **6** | 903 | 1108 |
| Inglés | 15 | 8 | 15 | **8** | 968 | 2476 |
| Español | 15 | 8 | 14 | **8** | 865 | 1512 |

Los tres desgloses corresponden a las mismas 30 preguntas. Casos incorrectos o sin respaldo suficiente en `A01`, `A03`, `A05`, `A06`, `A07`, `B02`, `B03`, `B04`, `B05`, `B10`, `C02`, `C04`, `C06`, `C07`. Todos los aciertos llegaron completos y dentro del plazo. La mediana de la búsqueda local fue de 15 ms y la del primer texto de 449 ms. En esa batería hubo 1 reintentos del proveedor y 0 respuestas truncadas. La aplicación enlazó 56 fragmentos. Localizar la línea correcta no garantiza interpretarla bien.

## Cómo repetir la prueba

[Prepara los proyectos sintéticos](../src-tauri/tests/fixtures/technical-qa/README.es.md). El código, las notas, las preguntas y los criterios se fijaron antes de cada prueba. Abre una entrevista nueva por proyecto, vincula solo su repositorio Git y su carpeta Markdown, autoriza únicamente esas dos fuentes para la nube y envía cada pregunta en orden, manualmente y con longitud estándar. Sin micrófono, sesión anterior, contexto escrito ni PDF. Para esta prueba no se enviaron repositorios reales ni notas personales.

Un evaluador de IA independiente recibió las respuestas y sus citas sin latencias. Comprobó resultado, idioma, excepciones, implementación y acuerdos aplicables, aceptando soluciones equivalentes. Se contrastaron los rangos citados con los archivos congelados. Cada error, cita ausente o espera agotada cuenta como cero. El reloj interno va desde el inicio de la petición, incluida la búsqueda, hasta completar la respuesta. A partir de `2fdbf1e` medimos también desde pulsar Enviar hasta observar la respuesta en la base local, consultada aproximadamente cada 40 ms. Cuando hay dos relojes, ambos deben marcar menos de 5.000 ms. La tabla muestra el segundo cuando está disponible. En los errores de servicio la columna de modelo recoge el solicitado. La puntuación conjunta excluye las respuestas truncadas aunque el texto obtenido haya recibido un dictamen correcto. En respuestas estructuradas el primer token corresponde al proveedor. La respuesta se muestra al terminar la validación. Queda fuera el último repintado. Los errores de servicio, incluidos los HTTP 429, cuentan como fallos sin tiempo de respuesta completa. La latencia incluye los reintentos de red de un mismo envío. Para el p95 se usa el rango entero superior. La muestra es pequeña, las respuestas y la red varían y las repeticiones dejan de ser inéditas.

### Qué cambió al reducir el razonamiento

En `general` se compararon las mismas preguntas. El nivel bajo para todas las consultas de archivos redujo la mediana de 3.867 a 785 ms, pero la corrección con citas cayó de 24 a 11. Los aciertos conjuntos pasaron de 16 a 11. Se descartó esa opción para las propuestas de ingeniería. Antes de la prueba de la candidata actual, el mejor resultado conjunto en una batería inédita completa fue 20/30 (`transfer`). Su desglose de ingeniería fue 10/18.

De los 207 primeros envíos a lo largo de las distintas compilaciones, 131 obtuvieron un dictamen correcto con citas y 112 cumplieron también el plazo sin truncamiento. En ingeniería fueron 49 aciertos conjuntos en 127 envíos. Hay 90 repeticiones de control aparte. En 189 primeros envíos sin error de servicio ni reintentos, 110 superaron la prueba conjunta. La disponibilidad del proveedor explica una parte de los fallos. También fallaron los cálculos, las excepciones y la atribución de reglas de una nota a una línea de código. Estas cifras combinan versiones y sirven para analizar los fallos, sin estimar el rendimiento de la última.

## Control separado de búsqueda local

Con las mismas 170 consultas conocidas en cuatro repositorios, `4bf552a` recuperó la línea esperada entre los cinco primeros resultados 138 veces, frente a 134 con `50ac75c`. Los casos difíciles pasaron de 5/12 a 8/12. En la ruta de reunión con grafo vigente, la mediana fue de 13,02 ms y el p95 de 19,02 ms. La herramienta de consola devuelve cinco pasajes. Este control no mide la ampliación manual a ocho ni la calidad de las respuestas generadas. Las fuentes privadas quedan fuera del repositorio.

En los tres proyectos inéditos de `field`, el piloto local recuperó entre los cinco primeros resultados las 104 líneas de referencia de las 30 preguntas. Había 58 de Git y 46 de Markdown. En 27 preguntas bastaron los tres primeros fragmentos y en tres hizo falta el quinto. El piloto repite la búsqueda por cada referencia esperada y comprueba su posición. Es una medición local independiente del envío a Gemini y de la corrección de sus respuestas.

## Paquetes y límites

Pasaron 415 pruebas de Rust y se omitieron 27. Pasaron 189 pruebas de interfaz y se omitió una. También pasaron el ensayo separado de actualización firmada, las integraciones nativas, la integridad del DMG y la comparación de paquetes. Clippy sigue señalando 34 advertencias. Esta compilación no requiere suscripción de desarrollador de Apple. Comprueba los cálculos, las operaciones simultáneas y el alcance exacto de una regla antes de aplicar una solución.

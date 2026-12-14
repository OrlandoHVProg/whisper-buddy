# WhisperBuddy 0.1.67 y las respuestas de ingeniería con Gemini

2026-12-14 · Gemini 3.1 Flash-Lite · Respuesta estándar · macOS Apple Silicon

## Qué cambió respecto a la 0.1.66

Se conservan la selección local y los pasajes citables de la 0.1.66. La [instrucción de sistema](../src-tauri/src/whisperbuddy/providers/code_answer.rs) vuelve a pedir que se siga el código con sus fallos antes de aplicar normas o proponer arreglos. Una importación aislada no demuestra la implementación de una función. Los borradores no se presentan como acuerdos vigentes. Se piden las entradas en orden y se reduce la repetición de resultados.

En una consulta de ejecución que solo pide el comportamiento del programa, el esquema permite omitir las decisiones aunque el buscador haya recuperado notas. Cuando se compara con una regla, su aplicación y su cita siguen juntas. La app omite algunas expresiones completas como «No falta información» en el campo de carencias. Conserva los mensajes con limitaciones concretas.

## Comparación sobre las mismas 30 preguntas

[Resultados por pareja](gemini-piloto-pareado-0.1.66.csv) · [Análisis de las ocho versiones anteriores](regresiones-gemini-2026-12-14.md)

En tres proyectos ya utilizados, Atlas A, Faro B e Iris C, se enviaron las dos variantes de cada pregunta seguidas. Se alternó cuál iba primero dentro de cada proyecto. Se mezclaron las respuestas para revisar su contenido con la variante oculta. La revisión fue única. Se mantuvieron el modelo, el razonamiento `LOW`, la selección y el esquema. Las 30 parejas coincidieron en la ruta y los tamaños registrados de contexto, pregunta y esquema, así como en el número de fuentes y pasajes. Son controles de consistencia. No prueban por sí solos la igualdad textual de cada envío.

| Variante | Correctas con citas | A tiempo | Ambas | Ambas en ingeniería | Mediana al guardar |
|---|---:|---:|---:|---:|---:|
| Instrucción 0.1.66 | 7/30 | 26/30 | 6/30 | 4/18 | 2.815 ms |
| Instrucción piloto | 14/30 | 18/30 | 9/30 | 6/18 | 4.423,5 ms |

El piloto cambió conjuntamente varias frases del mensaje de sistema. Pidió seguir los errores, citar llamador y auxiliares, ignorar importaciones aisladas, respetar el alcance de las normas y conservar todos los ejemplos. No permite estimar el efecto individual de cada frase. Conservó los siete aciertos de contenido y ganó otros siete. Al aplicar los dos relojes ganó Atlas A06, Faro Q04 y Q08 e Iris A05 y A09. Perdió Atlas A01 e Iris A02 por tiempo. La mediana de recuperación fue 39 ms en ambas variantes. La del primer texto pasó de 2.059 a 3.423 ms entre las respuestas guardadas. Se observó un fallo terminal de servicio en la primera variante.

El verificador rechazó 13 respuestas de la primera variante y diez de la segunda. En 22 detectó grupos numéricos ambiguos. En la otra detectó una referencia en línea. El diagnóstico no demuestra que los 22 grupos fueran datos legítimos del programa. La app no guarda el borrador rechazado. Otra prueba de desarrollo con el esquema abreviado terminó al llegar al límite de intentos tras cinco preguntas repetidas. Dos fallaron por servicio, una fue correcta a tiempo y las restantes fallaron por el cálculo de un máximo y una nota ajena.

## Dos series inéditas con la candidata

[Jade](gemini-jade-0.1.67.csv) · [Lumen](gemini-lumen-0.1.67.csv) · [Rúbrica de Jade](../src-tauri/tests/fixtures/technical-qa/jade/rubrica.md) · [Rúbrica de Lumen](../src-tauri/tests/fixtures/technical-qa/lumen/rubrica.md)

Para estas series se acortó la instrucción y se modificaron las descripciones del esquema. La configuración quedó fija en `b2f2c3f` antes del primer envío. Cada serie contiene tres proyectos sintéticos de Git y Markdown y 30 preguntas en español e inglés. Cada una tiene 18 problemas de ingeniería, seis de ejecución y seis de contraste. Las mediciones sin registros son un subconjunto de las preguntas de ingeniería.

La prueba usó una compilación aislada que invoca `wb_ask` y lee `wb_answers` para comprobar el texto de la pregunta y la respuesta guardada. Solo se habilitaron las fuentes ficticias del proyecto correspondiente. Los datos esperados nunca se incorporaron a la solicitud. Hubo una revisión de contenido y comprobaciones automáticas de archivo, líneas y texto citado. La calidad exige resolver todas las partes, explicar las operaciones y respaldar las afirmaciones. Los cálculos acertados con una referencia irrelevante también pueden fallar.

Para contar un acierto conjunto se exigen calidad, citas, ausencia de truncamiento y menos de 5.000 ms en ambos relojes. Los fallos del servicio y los avisos se incluyen en el denominador. Un aviso rápido puede cumplir el tiempo y vale cero en calidad. La columna histórica `button_to_saved_ms` de estos CSV arranca al invocar la orden nativa, como indica `clock_source`. Excluye la interacción previa con la interfaz. Esta prueba es exploratoria. Para homologar el resultado hacen falta la medición desde el botón y la segunda revisión independiente.

| Serie | Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---|---:|---:|---:|---:|
| Jade | Total | 30 | 6 | 21 | 2 |
| Jade | Ingeniería | 18 | 4 | 10 | 1 |
| Jade | Ejecución | 6 | 0 | 6 | 0 |
| Jade | Contraste | 6 | 2 | 5 | 1 |
| Jade | Español | 15 | 2 | 12 | 1 |
| Jade | Inglés | 15 | 4 | 9 | 1 |
| Jade | Proyecto A | 10 | 2 | 6 | 0 |
| Jade | Proyecto B | 10 | 3 | 7 | 1 |
| Jade | Proyecto C | 10 | 1 | 8 | 1 |
| Jade | Mediciones sin registros | 3 | 1 | 3 | 1 |
| Lumen | Total | 30 | 9 | 16 | 7 |
| Lumen | Ingeniería | 18 | 6 | 9 | 4 |
| Lumen | Ejecución | 6 | 3 | 4 | 3 |
| Lumen | Contraste | 6 | 0 | 3 | 0 |
| Lumen | Español | 15 | 7 | 9 | 5 |
| Lumen | Inglés | 15 | 2 | 7 | 2 |
| Lumen | Proyecto A | 10 | 3 | 5 | 3 |
| Lumen | Proyecto B | 10 | 3 | 5 | 2 |
| Lumen | Proyecto C | 10 | 3 | 6 | 2 |
| Lumen | Mediciones sin registros | 3 | 0 | 1 | 0 |

## Dónde se pierden los aciertos

El objetivo exige **24/30 aciertos conjuntos y 15/18 de ingeniería en cada serie**. Jade consiguió 2 y 1. Lumen consiguió 7 y 4. La mejora del piloto no se sostuvo con proyectos nuevos. Como cambiaron los casos y el esquema, este ensayo tampoco permite atribuir la diferencia con el piloto a una sola causa.

| Resultado excluyente del envío | Jade | Lumen | Total |
|---|---:|---:|---:|
| Acierto conjunto | 2 | 7 | 9 |
| Correcta con citas, fuera de plazo | 4 | 2 | 6 |
| Respuesta citada con algún error de contenido, cobertura o atribución | 22 | 15 | 37 |
| Rechazo de referencias en línea | 1 | 2 | 3 |
| Búsqueda local agotada, sin fuentes | 1 | 0 | 1 |
| Servicio sin respuesta guardada | 0 | 4 | 4 |

1. **Recuperación.** En la reconstrucción local se localizaron 105/106 fragmentos mínimos en Jade y 128/132 en Lumen. Tras montar el esquema, 105 y 125 quedaron en pasajes seleccionables. Había cobertura completa en 57/60 preguntas. Faltó un fragmento en T10, en I08 no llegó la implementación y en U09 faltó la norma de reserva. En el envío real de H04, la búsqueda agotó su plazo y se midieron 1.655 ms de recuperación. En 58 casos se pudo contrastar el tamaño de la petición estructurada con la reconstrucción y coincidió. Reconstruir localmente permite analizar la entrada, sin demostrar qué usó el modelo.
2. **Tipo de respuesta.** Solo 28 de las 36 peticiones de ingeniería quedaron registradas como `engineering`. T02, T04, T09, J05, U07, U10 y N04 fueron a `code_trace`. I08 solo recibió una nota. Ninguna de esas ocho cumplió a la vez la calidad y el tiempo. En U06 faltan metadatos de la ruta por el tiempo de espera. `other` indica que no consta un esquema técnico en el registro.
3. **Contenido y citas.** Entre las 52 respuestas con citas, 15 superaron la revisión. Hubo fallos incluso con todos los fragmentos. En I02 se explicó correctamente cómo emparejar valores y después se confundió un cero con un nulo. En H07 se describió correctamente la mutación, pero se atribuyó el bucle a una guía de entrada ajena. En J06 se acertaron los valores sin explicar la operación exigida por la rúbrica. La columna `grading_es` deja constancia del motivo por caso, incluidos los aciertos parciales y los criterios interpretativos.
4. **Latencia.** La mediana de recuperación de las respuestas guardadas fue de 34,5 ms en cada serie. La mediana del primer texto fue de 2.670,5 y 3.561,5 ms. La mediana hasta confirmar el guardado fue de 3.916 y 4.526 ms. Incluso sin límite de tiempo solo habrían pasado 15/60. Un resultado temprano puede carecer de evidencia.
5. **Disponibilidad.** Se registraron ocho respuestas 503 en los 65 intentos de estas series. Cuatro preguntas se recuperaron con un reintento y ninguna de esas cuatro consiguió el acierto conjunto. Otras tres terminaron en 503 y una agotó el plazo de 45 segundos. Se mantuvo una pausa tras dos fallos seguidos. No hubo errores 429. El máximo observado fue de siete envíos por intervalo de 61 segundos. El piloto emparejado consumió 63 intentos y la comprobación corta otros seis.

## Corrección después de congelar el ensayo

La versión local `9851773` conserva el generador de peticiones evaluado y cambia la lectura de ciertas respuestas rechazadas. En I06, Gemini obtuvo `RIC` y `RIA`, pero escribió `letters[1]` en la explicación. El lector lo trató como una cita. Ahora solo vuelve a intentar ese análisis si un pasaje Git citado en la misma afirmación contiene el identificador con acceso por índice. Formatea el acceso como código y valida de nuevo el resto de la frase. Se mantienen los rechazos de listas ambiguas, identificadores ajenos al pasaje y etiquetas de cita no válidas.

Una reproducción local del JSON rechazado con los dos archivos sintéticos pasó la validación y conservó ambas citas. La reproducción no aporta otra medición de red ni modifica el cero de I06. Las 60 preguntas se calificaron sobre la primera ejecución de `b2f2c3f`. El instalador local incorpora la corrección posterior. La aplicación distribuible no incluye el banco de pruebas ni el registro de los borradores rechazados.

## Verificación local

La compilación de producción con firma local pasó las diez comprobaciones nativas, incluidas las de PDF, reconocimiento de texto, capturas y calendario. Se comprobó el arranque en la biblioteca y se verificó la integridad del historial. Pasaron 525 pruebas de Rust, 199 de interfaz y 14 del comparador. La ejecución general de Rust dejó 31 pruebas marcadas para ejecución explícita. Se ejecutaron aparte los controles de cobertura y regresión técnica. Una prueba de interfaz quedó omitida. Se validaron 570 preguntas congeladas en 57 proyectos. Las 210 preguntas del control de regresión mantuvieron sus 756 referencias mínimas y el tipo de solicitud esperado.

Desde la raíz del repositorio se pueden reproducir las comprobaciones sin llamar al proveedor. El último comando devuelve 1 al no acreditarse el objetivo.

```sh
bank=src-tauri/tests/fixtures/technical-qa
python3 -B "$bank/prepare.py" --check
python3 -B "$bank/paired_pilot.py" docs/gemini-piloto-pareado-0.1.66.csv
python3 -B "$bank/compare.py" --explain --require-sustained \
  docs/gemini-jade-0.1.67.csv docs/gemini-lumen-0.1.67.csv
```

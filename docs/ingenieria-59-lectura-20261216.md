# WhisperBuddy · Lectura de respuestas de ingeniería en la revisión 59

2026-12-16 · Revisión local sobre la 0.1.68 · Gemini 3.5 Flash Lite · Estándar y Breve

**La 59 recupera 41 respuestas que los lectores anteriores descartaban y conserva las 142 que ya se mostraban.** De los diez casos negativos señalados en las tres series, rechaza ocho, completa uno con un cálculo local y conserva otro cuya solución era válida. Las etiquetas originales y las puntuaciones de Gemini se mantienen intactas.

[Las 51 respuestas revisadas, fila a fila](ingenieria-59-lectura-20261216.csv) · [Comparación previa de las revisiones 44, 57 y 58](ingenieria-44-57-pares-20261216.md)

## Comparación con las mismas entradas

Se reprodujeron 358 intentos históricos de 316 preguntas, más cinco controles aparte. Cada lector recibió el mismo texto congelado, las mismas fuentes, la misma numeración y la misma pregunta. Las dos longitudes dieron el mismo resultado de lectura en las 363 entradas. Cada fila cuenta una sola vez. Las 90 preguntas de Uno, Ember y Polar están dentro de ese historial.

| Resultado de lectura | 58 | 59 |
| --- | ---: | ---: |
| Textos etiquetados como correctos que se muestran | 142/183 | 183/183 |
| Registros con etiqueta negativa que se muestran | 26/153 | 12/153 |
| Registros sin calificar que se muestran, excluidos de ambos totales | 11/22 | 12/22 |
| Solo Uno, Ember y Polar · correctos conservados | 57/57 | 57/57 |
| Solo esas tres series · negativos mostrados con texto disponible | 10/24 | 2/24 |

No se aceptó ningún negativo histórico que antes se rechazara. Entre los 142 aciertos previos, 141 conservaron el texto exacto. En el restante se eliminó un cálculo duplicado y se mostró la regla literal, con los mismos valores. De los doce registros negativos aún visibles, diez pertenecen a otras series y necesitan revisión semántica antes de poder reclasificarse. En las tres series principales hubo nueve intentos sin texto. Ningún cambio del lector puede recuperar una generación que no llegó.

Las peticiones se compararon antes de leer las respuestas. Se conservaron preguntas, fragmentos, orden, modelo y configuración de generación en cada modo. Las instrucciones cambiaron en 88 de las 90 preguntas principales. Se pide distinguir hechos de incógnitas, definir la población de un porcentaje, separar escala y redondeo e indicar cómo comprobar el resultado de una operación concurrente cuando corresponde. En los 358 intentos cambiaron doce conjuntos de cálculos auxiliares y una clasificación. Estos cambios de petición todavía requieren medición con el proveedor.

## Por qué se recuperan 41 textos

Son 40 preguntas distintas. Una tiene dos respuestas históricas. Había 39 rechazos de estructura y dos por la interpretación de corchetes o citas. El lector recupera 40 propuestas de cálculo y reconoce una pregunta de coordinación como diseño de arquitectura. En ese último caso se conserva la respuesta histórica y su etiqueta. El código ilustrativo de una respuesta de arquitectura no queda certificado.

- El [lector compacto](../src-tauri/src/whisperbuddy/providers/code_answer/compact.rs) solo intenta reconstruir la prosa al terminar una respuesta completa. Un cierre por límite de salida sigue siendo un fallo.
- El [evaluador](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic/verified.rs) identifica una función, su auxiliar si corresponde, una regla enlazada y una sustitución inequívoca. Recalcula los ejemplos anteriores y posteriores. Presenta la expresión, los resultados y el pasaje citado. No ejecuta código de las fuentes ni de la respuesta.
- La propuesta reconstruida pasa otra vez por los controles de referencias, alcance y cálculo. Una lista numérica, una cita dentro de código o una nota solo relacionada no sirven para justificar la reconstrucción. Si la expresión queda fuera de las operaciones admitidas, la recuperación se abstiene.
- El [control de campos](../src-tauri/src/whisperbuddy/providers/code_answer/fields.rs) separa el valor devuelto del estado de la entrada. Para una cantidad dictada con palabras también se pueden contrastar pares explícitos de entrada y salida de una propuesta con auxiliar. Esos pares nunca se agregan a los datos del usuario.

## Decisión sobre los diez casos

| Caso | Salida de la 59 y motivo |
| --- | --- |
| U14 | Rechazo. Se dividían totales sin explicar cómo contar una sola vez cada unidad elegible. |
| E03 | Rechazo. Se repetía la regla sin comprobar la fracción, el porcentaje y el caso vacío. |
| E06 y E23 | Rechazo. Se simulaba la carrera sin indicar qué resultado del cambio comprobar. |
| E30 | Rechazo. Se atribuía a una decisión pendiente una exigencia de aprobación sin respaldo. |
| F08 | Rechazo. Se citaba la duración sin decidir, sin documentar lo que sí significaba el indicador. |
| F13 | Rechazo. El resultado hipotético de la prueba se atribuía a una nota que solo establece la regla. |
| F19 | Rechazo. En aritmética de JavaScript, multiplicar 200 y 400 por 1,15 da valores ligeramente inferiores a 230 y 460. La salida afirmaba igualdad exacta. La variante que escala por 115 y divide entre 100 pasa. |
| E28 | Se completa la respuesta. Leer el último elemento devuelve 3 en ambas versiones. Al invertir la lista se altera su orden y al indexarla directamente queda intacta. La app muestra esa diferencia tras comprobarla. |
| U29 | Se conserva. El rechazo original era de formato. Para tres carretes y ninguno, el código anterior devuelve 22 y −2. Descontar dos por carrete en el llamador da 18 y 0. Se conservan las citas de la función, el auxiliar y la regla. Una variante con resultado falso se bloquea. |

En una prueba adicional se emparejó una versión válida y otra defectuosa de cada caso. Pasaron 10/10 válidas y se rechazaron 10/10 defectuosas. Las parejas son controles de regresión derivados de los fallos.

## Controles y alcance

- En desarrollo pasaron 24/24 soluciones y se rechazaron 384/384 alteraciones. Al retirar la relación de política y dejar una nota solo relacionada, ninguna de las 408 variantes habilitó la reconstrucción.
- Antes de probar la candidata se congelaron 30 ejercicios sintéticos de tres familias aritméticas en español e inglés. Pasaron 30/30 válidos y se rechazaron 210/210 variantes con entradas, resultados, citas o expresiones defectuosos. El mismo lote dio salidas idénticas tras el cambio posterior para llamadas auxiliares. Estas variantes comparten preguntas y no equivalen a 240 preguntas independientes.
- En otras 327 reproducciones se conservaron 326 salidas exactas. La diferencia es U14, ya contabilizada. Los controles sintéticos se ejecutan sin enviar datos al proveedor.
- Pasaron 619 pruebas de Rust, 199 de interfaz y 30 de Python. La ejecución general omitió 34 pruebas de Rust y una de interfaz. Las tres pruebas técnicas de intención, verificación y regresión se ejecutaron después de forma independiente y pasaron.
- La auditoría inicial detectó que el ejemplo genérico de medición del propio ensayo no definía la unidad de recuento. Se completó ese ejemplo sin cambiar las preguntas ni las etiquetas. En la ejecución final pasaron 810/810 casos. Las 2.466 referencias previstas llegaron intactas a la petición, sin errores de clasificación. La guía también señaló 17 referencias de política y cinco de propuesta fuera de las referencias esperadas. Una pista adicional no demuestra que la fuente respalde la respuesta.

El CSV usa huellas SHA-256 de cadenas serializadas como JSON UTF-8 sin escapar Unicode. Omite las preguntas, las respuestas, los pasajes y las rutas locales. La base es `0390905`. El parche local acumulado de Rust tiene huella `36ab500d446f405b14815d04fdfeb843bd56ef95271252579d47a2ac6a2419dd` y el lote reservado `a4cea54ef5c629942c0861752d1efd8b2496c4da4acc7620b0dc992365deab0d`.

La [revisión semántica de los diez negativos restantes](ingenieria-60-semantica-20261217.md) documenta las correcciones de la 60 y sustituye la candidata para el siguiente piloto.

## Qué queda por medir

Una coincidencia aritmética para ejemplos concretos no prueba una regla general. El lector comprueba expresiones admitidas y ciertos conflictos con las fuentes. No puede decidir por sí solo si cualquier propuesta de arquitectura es correcta. Una abstención evita mostrar un fallo y sigue valiendo cero aciertos.

No se llamó a Gemini ni se modificó la aplicación instalada. El siguiente piloto compara las mismas doce preguntas nuevas y los mismos pasajes en 44 Estándar, 57 Estándar, 57 Breve y 59 Breve con orden rotado. La candidata debe alcanzar al menos 10/12 y no quedar por debajo de las referencias. La confirmación requiere dos series nuevas con el mismo binario y al menos 24/30 correctas, con citas y guardadas en menos de cinco segundos en cada serie.

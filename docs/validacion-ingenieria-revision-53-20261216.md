# WhisperBuddy · Ingeniería con Gemini 3.5 Flash-Lite en la revisión 53

2026-12-16 · **La revisión 53 en Breve retrocedió en precisión y en aciertos en plazo.** En dos series inéditas consiguió 8/30 y 5/30 respuestas correctas, con citas pertinentes y guardadas en menos de cinco segundos. El objetivo exige al menos 24/30 en cada una. La velocidad de guardado mejoró. La 54 tiene controles locales, sin resultados en vivo.

## Dos series de confirmación

| Serie | Fuentes completas | Guardadas | Guardadas antes de 5 s | Correctas con citas | También antes de 5 s | Mediana de guardado |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Sable | 30/30 | 26 | 20 | 10 | 8 | 2.433 ms |
| Terra | 30/30 | 27 | 22 | 6 | 5 | 2.359 ms |
| Total | 60/60 | 53 | 42 | 16 | 13 | 2.408 ms |

[Registro y motivo por intento](validacion-ingenieria-revision-53-20261216-series.csv). Las dos series se hicieron con el mismo ejecutable y configuración. Cada una contenía quince preguntas en español y quince en inglés. En español hubo 4/30 válidas con citas y 3/30 en plazo. En inglés fueron 12/30 y 10/30. Seis de los siete errores del proveedor recayeron en preguntas en español. Los enunciados no eran traducciones emparejadas y no se puede atribuir la diferencia al idioma.

## Comparación con resultados anteriores

| Revisión y modo | Correctas con citas | También antes de 5 s |
| --- | ---: | ---: |
| [44 Estándar](validacion-ingenieria-revision-44.md) | 25/30 | 21/30 |
| [46](validacion-ingenieria-revision-44.md) | 41/60 | 26/60 |
| [49](validacion-ingenieria-revision-48.md) | 36/60 | 5/60 |
| [51 Estándar](validacion-ingenieria-revision-51-20261216.md) | 46/60 | 0/60 |
| [51 Breve](validacion-ingenieria-revision-51-20261216.md) | 12/60 | 5/60 |
| [52 Breve](validacion-ingenieria-revision-52-20261216.md) | 36/60 | 20/60 |
| 53 Breve | 16/60 | 13/60 |

Frente a la 52, el guardado pasó de 4.107 a 2.408 ms de mediana y de 31 a 42 respuestas en plazo. Hubo veinte respuestas correctas menos con citas y siete aciertos conjuntos menos. Los casos con funciones auxiliares bajaron de 6/12 válidos a 0/12. Cambiaron las preguntas y la disponibilidad del proveedor. El ensayo no aisló la aportación de los cálculos locales frente al resto de cambios.

La 44 conserva el mejor registro de una serie de ingeniería de esta tabla. El [20/30 de Transfer en una compilación de 0.1.50](comparacion-gemini-0.1.50-0.1.52-0.1.67.md) incluía 10/18 en ingeniería. Era una prueba mixta. Estas cifras y el [piloto con la versión pública 0.1.68](validacion-ingenieria-comparacion-44-68-20261216.md) no demuestran una ventaja general de la 53.

## Dónde se perdieron 47 intentos

**37 por contenido o citas.** Gemini recibió las 132 referencias requeridas. De las 53 respuestas guardadas, 48 tenían referencias activas a todos los archivos exigidos. Solo 16 resolvían el encargo y respaldaban las afirmaciones. En T07 se incluyeron identificadores dentro de un bloque de código. El exportador detectó los marcadores, pero la aplicación no los registró como citas activas. La columna `archivos_citados` usa las fuentes vinculadas al historial. Se corrigió el recuento sin cambiar la calificación.

**Tres correctas fuera de plazo.** Dos ya superaban los cinco segundos al primer texto y otra se retrasó durante la finalización. Hubo algún texto antes de cinco segundos en 51/60 intentos y una respuesta guardada a tiempo en 42/60. Incluso acertando todas esas respuestas, el máximo habría sido 20/30 y 22/30. La preparación tardó 50 ms de mediana. En las guardadas, las medianas de petición a cabeceras, cabeceras a primer texto, primer texto a fin y fin a guardado fueron respectivamente 1.814, 0, 337 y 3 ms. Son medianas independientes. La primera fase remota incluye red, cola y procesamiento. El percentil 80 de guardado fue de 5.267 ms.

**Siete errores del servicio.** Hubo tres HTTP 503 y cuatro errores 503 dentro del flujo tras recibir una respuesta HTTP. Las 53 guardadas terminaron con STOP. Sumando ambos pilotos hubo 18 errores 503 en 118 solicitudes, diez HTTP y ocho en el flujo. Todos indicaban alta demanda, sin espera sugerida. No hubo errores 429. Se contabilizó cada intento una vez.

| Tipo | Correctas con citas | También antes de 5 s |
| --- | ---: | ---: |
| Aritmética | 6/18 | 6/18 |
| Límites | 0/4 | 0/4 |
| Funciones auxiliares | 0/12 | 0/12 |
| Datos ausentes | 5/6 | 5/6 |
| Mutaciones | 2/6 | 2/6 |
| Concurrencia | 2/6 | 0/6 |
| Unidades | 1/8 | 0/8 |

### Qué recibió el modelo y qué devolvió

En las doce preguntas con auxiliares se guardaron las doce respuestas y nueve llegaron a tiempo. En diez el contexto incluía cálculos locales. S19 y T27 recibieron instrucciones de solo pruebas, pese a solicitar también un cambio. En T13 se seleccionó lectura y el modelo se limitó a describir la operación existente. En S07 presentó el total corregido como vigente. En S27 corrigió la posición del recargo pero omitió los dos importes originales. En T03 usó un suplemento incompatible con el código y con la nota. Recuperar la definición y la regla no bastó para conservar unidades, orden y ejemplos.

En las 35 preguntas con cálculos se obtuvieron 12 aciertos conjuntos. En las otras 25 hubo uno. Las operaciones que admiten el evaluador local son distintas de las demás. Dividir la muestra así no mide el efecto de añadir los cálculos. También fallaron los ejemplos que se limitaban a demostrar la carrera anterior o confundían la condición para entrar con el estado válido al llenar el cupo. En T28 una petición de evitar una mutación se interpretó como una lectura.

## Comparación directa con la 44

Garnet presentó los mismos doce problemas a las tres configuraciones. Cada una de las seis permutaciones de orden se usó dos veces. La 44 corresponde a `bc65954`. La 53 es una revisión interna de la rama 0.1.68 sobre `0390905`. Estándar usó la misma configuración de generación en ambas revisiones para cada pregunta, MEDIUM en once y LOW en una. Breve cambió también el formato de solicitud y de respuesta. Los identificadores de los binarios de prueba constan en el [registro de las 36 solicitudes](validacion-ingenieria-revision-53-20261216-versiones.csv).

| Configuración | Fuentes completas | Guardadas | Correctas con citas | También en plazo | Errores 503 | Mediana de guardado |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 44 Estándar | 11 | 9 | 3 | 3 | 3 | 6.071 ms |
| 53 Estándar | 11 | 7 | 6 | 1 | 5 | 8.783 ms |
| 53 Breve | 12 | 11 | 6 | 5 | 1 | 3.149 ms |

La 53 Estándar obtuvo más respuestas válidas y menos aciertos en plazo que la 44. En cinco preguntas ambas guardaron una respuesta. En esas cinco la 53 acertó las cinco con citas y la 44 una. En plazo acertaron una cada una, en preguntas distintas. En G08 y G09 la 44 acertó y la 53 Estándar recibió un 503. En G12 ambas acertaron pero la 53 Estándar llegó tarde. En G06 se omitió en ambos modos Estándar la nota sobre la capacidad de un vehículo porque el inicio de la pregunta parecía pedir solo un cálculo.

La 53 Breve conservó los tres aciertos en plazo de la 44 y añadió G05 y G06. En G06 la 44 tuvo un error del proveedor. Breve perdió G03, que Estándar sí resolvió a tiempo, al atribuir al código actual el comportamiento deseado de una lectura sin mutación. El piloto sirve para escoger configuración. La diferencia de disponibilidad y el tamaño de la muestra impiden atribuir toda la ventaja al cambio de código.

### Efecto del razonamiento en Breve

En [Helix](validacion-ingenieria-revision-53-20261216-razonamiento.csv) se intercalaron once parejas nuevas. El cuerpo JSON de cada par difería únicamente en `thinkingLevel`. LOW obtuvo 4/11 correctas con citas, 3/11 también en plazo y una mediana de 3.170 ms. MINIMAL obtuvo 4/11, 2/11 y 4.434 ms. Los dos errores 503 afectaron a LOW. La variante experimental necesitaba al menos ocho aciertos conjuntos, mejorar en plazo sin perder calidad y superar proporcionalmente al candidato de Garnet. Se mantuvo LOW.

La regla fijada antes de calificar elegía el modo de la 53 con más aciertos conjuntos en Garnet, con desempate por aciertos citados, guardados a tiempo y por último Breve. Se seleccionó **Breve con LOW y un límite de 640 tokens**. Los 58 intentos de desarrollo quedan fuera de las series de confirmación.

## Qué se comprobó

- Se ejecutó la app para Apple Silicon en almacenes aislados, con repositorios y notas sintéticos ya indexados. El reloj comienza con la acción de la interfaz y termina al releer la respuesta guardada. No mide audio, transcripción, indexación previa ni una reunión real.
- Se congelaron preguntas, archivos y criterios antes de enviar cada banco. Las 60 preguntas de confirmación quedaron fijadas antes de calificar los pilotos. Hay 83 preguntas distintas en el conjunto. Se repiten familias de problemas y tipos de funciones pequeñas. Este ensayo no representa todas las consultas de ingeniería.
- El mismo revisor preparó las preguntas y evaluó las respuestas barajadas con los pasajes originales, sin etiquetas de variante ni tiempos individuales al calificarlas. El estilo puede delatar el modo. No hubo un segundo juez independiente. Las dos revisiones adversariales previas con Claude CLI, Opus 5.5 en esfuerzo alto, revisaron el producto y el protocolo, sin puntuar respuestas.
- Se exigen las tareas solicitadas y referencias que respalden lo afirmado. Se admiten soluciones equivalentes en prosa. Una prueba de carrera debe demostrar el resultado de los participantes y el estado compartido final. Se distingue la cobertura de archivos citados por el modelo de la corrección de la respuesta visible. Un cálculo local identificado puede explicar el comportamiento actual. No prueba que la propuesta funcione.
- Se comparó cada cuerpo real con el del ensayo sin red y se comprobó el binario. Un fallo, un rechazo, una contradicción o un guardado desde los 5.000 ms cuentan como fallo. Se limitó el ritmo a seis solicitudes por minuto, sin repeticiones ni sustituciones, con pausa tras dos fallos seguidos. Las medianas de guardado consideran solo las respuestas guardadas.

## Cambios locales y límites

Antes de la prueba real se corrigió la lectura de órdenes que pedían evitar una pérdida, impedir una mutación o incorporar un componente y además verificar el resultado. En 120 solicitudes sin red de Jade y Onyx, la revisión 53 que se midió cambió de solo pruebas a cambio y comprobación en J01, J15 y O20, tanto en Estándar como en Breve. Las otras 114 solicitudes quedaron idénticas a las de la candidata 53 anterior. Esta comparación de cuerpos no demuestra que se conserven los aciertos del modelo.

La revisión 54 se trabajó por separado, sin usarla para los resultados anteriores. Se validó **solo en local**.

- Las preguntas sobre datos ausentes conservan las notas vinculadas en más formulaciones. Se distinguen mejor las peticiones indirectas de un resultado, las órdenes de incluir componentes al conservar una función y las que piden exclusivamente pruebas. Las solicitudes de diseño concurrente distinguen la condición para aceptar una operación del estado válido después de realizarla.
- El evaluador admite secuencias de llamadas literales a una misma función y más expresiones de índices o tiempos. Descarta listas con cantidades mezcladas. Las instrucciones separan los cargos por elemento de los importes únicos. En Breve se pide distinguir los valores actuales de los previstos y citar las funciones utilizadas.
- En la respuesta compacta, una salida rotulada tras un cambio explícito se compara con su expresión cuando la llamada citada y la sustitución son verificables. Una declaración del resultado actual se sigue comparando con la implementación vigente.
- Se descartó añadir al final de Breve una traza local cuando no se encontraran algunas cifras en la respuesta. Al reproducir 77 respuestas de desarrollo e históricas, se añadían seis bloques. En cuatro, el texto del modelo y el cálculo quedaban en contradicción. La revisión local conserva el texto libre sin esa adición.
- Pasaron 598 pruebas activas de Rust, tres controles adicionales sin red y la comprobación de 810 preguntas con las 2.466 referencias requeridas. Frente a la salida del lector de la 52, en 321 reproducciones se conservaron 320 resultados y se recuperó una respuesta antes rechazada. Pasaron además dos controles positivos y cuatro negativos. Estos resultados no predicen el tiempo ni la calidad del siguiente ensayo en vivo.

### Control adicional sobre preguntas anteriores

En 143 preguntas de los seis bancos más recientes se volvió a ejecutar el cálculo local de Breve con los pasajes ya seleccionados y el modo de diseño fijado para aislar el clasificador y el evaluador. Se conservaron los cálculos de las 85 preguntas que ya los tenían. Se añadieron trece valores en cuatro preguntas, incluidos los resultados intermedios de dos funciones auxiliares. La comprobación de intención reconoce S19, T13, T27 y T28 como cambios. Esta reproducción no vuelve a medir la selección de fuentes, el modo final de la app ni la respuesta del modelo.

Pasaron las 27 pruebas de Python del evaluador. La ejecución ordinaria de Rust excluyó 34 pruebas marcadas para ejecución explícita. Los tres controles adicionales cubrieron intención, comprobación y recuperación histórica. Los 118 archivos Rust de la aplicación coincidieron con la copia probada.

## Cómo reproducir el recuento

La columna `revision` identifica el binario de ensayo por el prefijo de su hash. La columna `codigo` identifica la revisión interna. Los tres CSV contienen los resultados y motivos, sin credenciales, peticiones completas ni historiales. Los comandos comprueban agrupación, plazos y denominadores. El criterio semántico requiere revisar el texto y sus fuentes.

```sh
audit=src-tauri/tests/fixtures/technical-qa/audit_engineering.py
base=docs/validacion-ingenieria-revision-53-20261216
python3 "$audit" "$base-versiones.csv" --compare-configurations
python3 "$audit" "$base-razonamiento.csv" --compare-levels
python3 "$audit" "$base-series.csv"
```

El siguiente contraste debe medir por separado el cambio de instrucciones y la presencia de cálculos, manteniendo fijos modelo, nivel, evidencia, entorno y criterios. Cada comparación debe informar de los aciertos exclusivos de cada variante. Calificar las dos series nuevas con el mismo binario y conservar todos los errores evita seleccionar solo la mejor tanda.

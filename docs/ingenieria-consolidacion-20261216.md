# WhisperBuddy · Respuestas de ingeniería con Gemini, revisión interna 55

2026-12-16 · Candidata local sobre `0390905`. La versión publicada sigue siendo la 0.1.68. La 55 no tiene mediciones nuevas con Gemini. El objetivo sigue siendo obtener al menos 24/30 soluciones correctas, con citas pertinentes y guardadas en menos de 5.000 ms, en dos series consecutivas e inéditas con el mismo binario y configuración.

## Qué empeoró

De la 52 a la 53 en Breve, las respuestas guardadas a tiempo subieron de 31 a 42 sobre 60. Las correctas con citas bajaron de 36 a 16. **El resultado conjunto cayó de 20 a 13.** En problemas que encadenaban funciones, la calidad cayó de 6/12 a 0/12. Se cambiaron tanto las preguntas como las instrucciones y los cálculos enviados. Esos datos no aíslan la causa.

| Revisión y modo | Correctas con citas | También en plazo | Lectura |
| --- | ---: | ---: | --- |
| [44 Estándar](validacion-ingenieria-revision-44.md) | 25/30 | 21/30 | Mejor serie individual de ingeniería. No hubo segunda confirmación de ese nivel. |
| [46](validacion-ingenieria-revision-44.md) | 41/60 | 26/60 | Mejor total de las tandas dobles de esta tabla. |
| [49](validacion-ingenieria-revision-48.md) | 36/60 | 5/60 | Una respuesta correcta tardía cuenta como fallo conjunto. |
| [51 Estándar](validacion-ingenieria-revision-51-20261216.md) | 46/60 | 0/60 | Los 52 guardados esperaron al menos 5.320 ms solo hasta las cabeceras. |
| [51 Breve](validacion-ingenieria-revision-51-20261216.md) | 12/60 | 5/60 | Reducir la espera dejó sin resolver partes del encargo. |
| [52 Breve](validacion-ingenieria-revision-52-20261216.md) | 36/60 | 20/60 | Referencia para la comparación de Breve. |
| [53 Breve](validacion-ingenieria-revision-53-20261216.md) | 16/60 | 13/60 | 8/30 y 5/30, incluidos siete errores de servicio. |

La [comparación de la rama 0.1.50](comparacion-gemini-0.1.50-0.1.52-0.1.67.md) distingue `c20952e` de la etiqueta `v0.1.50`. El 20/30 de Transfer correspondía a la primera compilación y mezclaba tareas. En ingeniería acertó 10/18. La etiqueta ya cambiaba instrucciones y referencias. Se mantiene la respuesta directa para preguntas abiertas y el presupuesto bajo para lecturas sencillas.

En [Garnet](validacion-ingenieria-revision-53-20261216-versiones.csv) sí se usaron las mismas doce preguntas. Hubo 3, 1 y 5 aciertos conjuntos en 44 Estándar, 53 Estándar y 53 Breve, respectivamente. En las cinco que ambas variantes Estándar guardaron, la 53 acertó cinco y la 44 una. Cada una logró solo un acierto dentro del plazo en ese subconjunto. Excluir las demás escondería los fallos de disponibilidad. Una prueba pequeña tampoco determina qué versión gana en condiciones normales.

## Qué cambia en la 55

El error de evaluación fue usar reproducciones del lector compacto de Estándar como respaldo de Breve. La condición de entrada solo admitía Estándar. Breve pedía prosa y quedaba fuera de esas comprobaciones y de la revalidación adicional de las fuentes. El cambio entre la 52 y la 53 no se explica solo por ese desvío, que ya existía en ambas.

- [Selección de formato](../src-tauri/src/whisperbuddy/providers/code_answer.rs) y [envío, lectura y guardado](../src-tauri/src/whisperbuddy/providers.rs). Una decisión común usa el modelo autorizado y los pasajes reales. Breve y Estándar comparten el formato compacto para fragmentos cortos y el esquema con referencias a pasajes para los largos. Se conserva el tratamiento de preguntas automáticas, turnos seleccionados, seguimientos, contexto mixto y respuestas detalladas.
- [Objetivos](../src-tauri/src/whisperbuddy/providers/flash_code.rs). Se conserva la separación entre explicar, cambiar, probar, medir y debatir una decisión. Una solicitud de pruebas no exige un cambio. Una decisión de arquitectura puede responderse en prosa. Una lectura de código no pide buscar decisiones pendientes sin motivo. Breve conserva LOW y 640 tokens en las peticiones compactas medidas. Estándar conserva MEDIUM para diseño. Los pasajes largos tienen margen adicional para serializar el esquema.
- [Presentación y comprobaciones](../src-tauri/src/whisperbuddy/providers/code_answer/fields.rs). Se conservan las fuentes separadas, el orden por claves y los ejemplos distintos. Si se piden cambio y medición, el formato incluye las dos tareas y exige comprobar el cambio y explicar qué datos faltan. Se distingue una excepción dentro del cálculo de la métrica de una petición de editar el programa.
- [Cálculo restringido](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic.rs). La cita acompaña al valor actual. Si se reconoce una sustitución inequívoca en la función que llama a otra, se recalcula la propuesta con las mismas entradas y se rechazan resultados explícitos incompatibles. Se conservan las comprobaciones de las revisiones 53 y 54. El evaluador admite un conjunto limitado de operaciones. Nunca ejecuta código de las fuentes ni del modelo. No se añade una traza a prosa ambigua para completar un resultado por conjetura.

Se hicieron tres pasadas de Claude CLI con Opus 5.5 en esfuerzo alto, sin herramientas de edición. La revisión inicial señaló la diferencia de rutas. La lectura ciega contrastó las calificaciones. La revisión de los cambios encontró el conflicto entre corregir y medir, y las órdenes sobrantes en las preguntas de lectura. Se añadieron controles de regresión para esos casos, para el salto de línea tras una lista inicial y para los pasajes largos.

## Qué demuestra la reproducción

[Datos de las peticiones](ingenieria-consolidacion-20261216-peticiones.csv) · [Segunda lectura por caso](ingenieria-consolidacion-20261216-revision-ciega.csv)

Se reconstruyeron 268 entradas de nueve bancos sintéticos con sus pasajes originales. Son 233 preguntas distintas porque hay comparaciones por parejas y ternas. Para cada revisión de la 52 a la 55 se generaron las dos longitudes sobre los mismos datos, sin contactar con el proveedor. Los fragmentos de esta muestra son cortos. La prueba de fragmentos largos es independiente.

- La 55 coincide entre longitudes en evidencia, modo, claves pedidas y resultado del lector sobre las 268 entradas. En 158 hay cálculos. Se conservaron todos los cálculos anteriores para esas entradas. La mediana de instrucciones de Breve bajó de 1.535 a 1.311 bytes respecto de la 54. Una reducción de bytes no mide latencia.
- Al retirar por separado seis comportamientos en una copia de prueba, se perdían 18 aceptaciones al quitar la agrupación de ejemplos, siete al quitar la ordenación, dos al quitar la recuperación de una propuesta comprobable y una al quitar una prueba concreta en prosa. Los grupos se solapan. Separar una regla mezclada con un cambio y reconocer una lista inicial no alteró esas 327 reproducciones, pero ambas operaciones tienen pruebas positivas y negativas específicas. Se limitó la segunda a listas iniciales sin etiqueta y comprobadas. Las claves duplicadas y los resultados contradictorios siguen siendo errores.
- En 321 salidas de control y seis variaciones de citas la 55 conservó las 268 aceptaciones y los 59 rechazos de la 54. Cambió la posición de la cita en 86 resultados y el motivo de un rechazo. Respecto de la 52 hay tres aceptaciones más, de las que dos son variantes positivas del mismo control. No equivalen a tres nuevas soluciones.
- En las series compactas de 44 y 51 se admitieron los 71 aciertos históricos revisados. **También pasaron nueve respuestas que la evaluación original marcó como incorrectas.** Las comprobaciones de formato, fuentes y expresiones no demuestran, por ejemplo, que la unidad o el tipo de retorno satisfagan el requisito. El segundo revisor discrepó en cuatro de las nueve (U14, A06, A29 y B28). Ambos consideraron fallidas las otras cinco (U27, U29, A10, A30 y B12). Esas nueve no se convierten en aciertos. La [revisión posterior de la vista actual](ingenieria-verificacion-20261216.md) distingue cuatro errores reproducibles de U29, cuyo aviso de respuesta incompleta ya se había recuperado al procesar la respuesta original.
- Aplicar directamente el formato nuevo a la prosa antigua de Breve rechazaría 33 de sus 52 aciertos en la 52 y la 53. Esa prueba explica por qué se cambian a la vez la petición y la lectura. No se reprocesa el historial. Queda por medir cuántas respuestas nuevas de Gemini cumplirán el formato.

## Segunda calificación

Se mezclaron las respuestas visibles sin versión, tiempos ni calificación previa. El revisor recibió la pregunta, la referencia esperada, las fuentes sintéticas necesarias, las citas enlazadas y el texto visible. De los 210 intentos se pudieron leer 191, incluidos los diagnósticos visibles de la 44. Las otras 19 filas se conservan como fallos, con las columnas de segunda lectura vacías. La coincidencia fue de 181/191. La segunda opinión de un modelo tampoco es una referencia infalible.

| Serie | Original con citas | Segunda lectura con citas | Original conjunto | Segundo conjunto |
| --- | ---: | ---: | ---: | ---: |
| 44 Estándar | 25/30 | 26/30 | 21/30 | 22/30 |
| 51 Estándar | 46/60 | 49/60 | 0/60 | 0/60 |
| 52 Breve | 36/60 | 34/60 | 20/60 | 19/60 |
| 53 Breve | 16/60 | 16/60 | 13/60 | 14/60 |

La segunda lectura mantiene la caída de Breve entre la 52 y la 53. Se conservan las calificaciones originales y los desacuerdos. El CSV omite conversaciones, preguntas, rutas de usuario, referencias privadas, credenciales y cuerpos de petición.

## Comprobaciones y criterio para el piloto

En macOS Apple Silicon se ejecutaron 601 pruebas activas de Rust y 27 del evaluador Python. Rust omitió por defecto 34 pruebas marcadas para ejecución explícita. Se ejecutaron aparte los controles de intención, verificación y regresión técnica, además de la auditoría de peticiones. Las 810 preguntas del banco congelado recibieron las 2.466 referencias exigidas, sin alterar sus fragmentos y sin desvíos de ruta registrados. La auditoría también señaló 17 indicaciones de política y cinco de propuesta que apuntaban fuera de las referencias esperadas. Son pistas adicionales que conviene vigilar, no pérdidas de las referencias obligatorias. No mide la respuesta de Gemini.

Para repetir los controles públicos desde la raíz del proyecto con las dependencias instaladas, véase [Desarrollo](DEVELOPMENT.md).

```sh
source scripts/macos-env.sh
(cd src-tauri && cargo test --locked --offline --tests)
for check in offline_technical_intent offline_technical_verification offline_technical_regressions
do
  (cd src-tauri && WB_TECHNICAL_MODEL=gemini-3.5-flash-lite cargo test --locked --offline --lib "$check" -- --ignored --nocapture) || exit 1
done
python3 -B src-tauri/tests/fixtures/technical-qa/audit_requests.py --check-coverage --require-complete
(cd src-tauri/tests/fixtures/technical-qa && python3 -B -m unittest discover)
```

El [piloto posterior](ingenieria-verificacion-20261216.md) aplicó a la 56 el plan previsto para la 55. El diseño compara 52 Breve, 56 Breve y 56 Estándar en doce preguntas nuevas idénticas por configuración. Dos repeticiones de cada uno de los seis órdenes equilibran la posición. Se anotan diferencias de evidencia, aciertos exclusivos, rechazos, tokens, espera al primer texto y guardado real. Se incluyen errores de servicio y se califican las respuestas sin ver sus tiempos. La comparación de modos cambia también la longitud y el tope de salida, por lo que no identifica el efecto causal del nivel de razonamiento.

El piloto exige al menos 10/12 aciertos conjuntos y alcanzar o superar la referencia antes de abrir una serie de confirmación. Solo una primera serie con 24/30 o más justifica la segunda sobre el mismo binario. El reloj corre desde el clic hasta releer la respuesta guardada. No cuentan el primer texto ni el cálculo preliminar. El piloto no se suma a la confirmación.

La [guía del modelo de Google](https://docs.cloud.google.com/gemini/platform/models/guides/gemini-3-5-flash-lite?hl=en) recomienda más razonamiento para tareas de código de varios pasos. Conviene contrastar esa recomendación con la espera observada. La [documentación de salidas estructuradas](https://ai.google.dev/gemini-api/docs/structured-output) distingue la forma de los datos de su validez semántica. [PAL](https://arxiv.org/abs/2211.10435) aporta un antecedente sobre separar razonamiento y cálculo, con un mecanismo de ejecución distinto del evaluador limitado de esta aplicación.

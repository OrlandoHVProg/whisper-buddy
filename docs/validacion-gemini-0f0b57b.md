# Qué recibe Gemini al consultar código

2026-12-14 · macOS Apple Silicon · Pruebas locales sobre la base 0.1.67

## Resultado por configuración

Todas las filas usan preguntas distintas. Las dos primeras proceden de la [evaluación anterior](validacion-gemini-aef1af5.md). Los pilotos repetidos se analizan aparte. La columna de ingeniería aplica a la vez el criterio de corrección, las citas y los dos relojes.

| Serie | Correctas con citas | A tiempo | Ambas | Ingeniería | Fallos de servicio | Mediana de guardado |
|---|---:|---:|---:|---:|---:|---:|
| [Marea](gemini-marea-aef1af5.csv) | 16/30 | 8/30 | 7/30 | 2/18 | 8 | 5.532 ms |
| [Norte](gemini-norte-aef1af5.csv) | 18/30 | 15/30 | 10/30 | 3/18 | 6 | 4.387,5 ms |
| [Olmo](gemini-olmo-9253e25.csv) | 15/30 | 15/30 | 11/30 | 8/18 | 3 | 3.765 ms |
| [Prisma](gemini-prisma-5e96fe7.csv) | 13/30 | 27/30 | 12/30 | 7/18 | 0 | 1.936 ms |
| [Pino](gemini-pino-0f0b57b.csv) | 17/30 | 23/30 | 14/30 | 9/18 | 1 | 3.033 ms |

La [0.1.50 en Transfer](validacion-mac-0.1.50.md) conserva el mejor resultado histórico citado en esta comparación, 20/30 y 10/18 en ingeniería. También queda por debajo de ambos umbrales. Comparar porcentajes de preguntas distintas no demuestra que se conservara ningún acierto individual. No se repitieron los 46 aciertos históricos con estos tres binarios.

## Criterio y procedimiento

Una respuesta puntúa si es correcta en todos los puntos pedidos, sus citas respaldan cada hecho relevante y la respuesta completa se guarda en menos de 5.000 ms. Se comprueban tanto el reloj interno como la lectura del resultado guardado en la biblioteca de prueba. El segundo reloj empieza al invocar la orden nativa. Excluye la interacción anterior en la interfaz.

Las preguntas de [Olmo](../src-tauri/tests/fixtures/technical-qa/olmo/rubrica.md) y [Prisma](../src-tauri/tests/fixtures/technical-qa/prisma/rubrica.md) quedaron fijadas en `dff6796` antes de los envíos. Cada serie tiene 18 problemas de ingeniería, seis lecturas de código y seis contrastes. Cada repositorio y su carpeta de notas se autorizaron en una sesión aislada. Solo se enviaron la pregunta y las fuentes sintéticas seleccionadas por la aplicación. La plantilla, el programa de prueba y los resultados esperados quedaron fuera de los índices.

Se usó Gemini 3.5 Flash-Lite, longitud estándar y un envío por pregunta, con los reintentos internos de la aplicación. Se cotejaron las respuestas con las preguntas y los resultados esperados antes de sumar los relojes. Se comprobaron las rutas, líneas, pasajes citados y el guardado. Un fallo de servicio, un aviso sin contenido o una cita sin fundamento cuentan como cero. Esta revisión exploratoria tiene un único evaluador. La validación para publicación exige además revisión independiente, medición desde la interfaz, 24/30 en total y 15/18 en ingeniería en **cada una** de las dos series.

## Cómo cambió la petición

Reconstrucción sin red a partir de las 60 preguntas de Marea y Norte. Se examinó el JSON que genera el adaptador de Gemini, incluidas las partes de usuario y la instrucción del sistema. La diferencia de tamaño se refiere a bytes UTF-8 de la petición serializada. No se almacenan peticiones de conversaciones reales.

| Medida | [Candidata anterior](validacion-gemini-aef1af5.md) | `9253e25` |
|---|---:|---:|
| Pasajes requeridos presentes | 120/120 | 120/120 |
| Preguntas transmitidas íntegras | 60/60 | 60/60 |
| Mediana de la instrucción del sistema | 1.267 | 797 |
| Mediana de la parte con fuentes | 613 | 608 |
| Mediana de la petición completa | 2.348,5 | 1.795,5 |
| Instrucciones que exigían una corrección precisa incluso al medir | 6/6 | 0/6 |
| Consultas con ejemplos calculados en el Mac | 0 | 8 |
| Razonamiento bajo | 8 | 60 |

La recuperación indica que el modelo recibió el pasaje. Sigue siendo necesario evaluar la expresión original, conservar los límites del acuerdo y aplicar de nuevo el cambio a cada entrada. En la versión anterior coincidían una instrucción general para escribir una corrección en tres frases y otra específica que prohibía proponer un parche para mediciones. La candidata separa trazas directas, comparaciones, mediciones, planes de prueba y cambios. Mantiene citas explícitas junto al resultado, como en la [0.1.50](validacion-mac-0.1.50.md).

La aplicación calcula ejemplos para expresiones numéricas simples y listas inequívocas. Marca por separado las entradas inferidas. Cuando hay una única definición citada y una sustitución explícita compatible, se puede mostrar un cálculo local con los dos resultados. El evaluador admite un conjunto acotado de operaciones. No ejecuta archivos del repositorio ni texto generado. Una comprobación aritmética tampoco certifica que el cambio cumpla la regla de negocio.

## Dos pilotos sobre las mismas 18 preguntas de ingeniería

| Marea | Correctas con citas | A tiempo | Ambas | Mediana de guardado |
|---|---:|---:|---:|---:|
| [Anterior](gemini-marea-aef1af5.csv) | 7 | 3 | 2 | 5.633 ms |
| [Tres pasos numerados](gemini-marea-piloto-1-low.csv) | 11 | 13 | 7 | 2.805,5 ms |
| [Ejemplo de formato](gemini-marea-piloto-2-low.csv) | 9 | 16 | 8 | 2.263,5 ms |

En la ejecución anterior hubo cinco fallos de servicio en este grupo. En los pilotos no hubo ninguno. También cambió el nivel de razonamiento. Estos ensayos detectan regresiones concretas pero no aíslan el efecto de cada cambio.

- Los dos pilotos perdieron los dos aciertos conjuntos anteriores, R02 y R06. En R02 el primer piloto cambió mal un extremo y el segundo calculó mal la versión original. En R06 el segundo omitió la cita al auxiliar.
- El segundo piloto retuvo solo dos de los siete aciertos conjuntos del primero. Copió una tarifa ficticia del ejemplo a dos respuestas de temas distintos, P06 y R10. Se retiró ese ejemplo. La candidata conserva los tres pasos sin numeración ni valores de muestra.
- En S10 se enviaron cinco pasajes, tres de funciones ajenas a la consulta. La candidata elimina las pistas de ejecución ajenas a las funciones nombradas y sus dependencias. Conserva los pasajes y sus números de cita para no perder posibles referencias.


## Primera serie inédita

[Olmo, revisión 9253e25](gemini-olmo-9253e25.csv) obtuvo **11/30** en conjunto, con 15 respuestas correctas y 15 a tiempo. En ingeniería alcanzó **8/18** conjuntas, 10 correctas y 10 a tiempo. Hubo cuatro aciertos tardíos. En nueve preguntas el primer texto llegó después de los cinco segundos. Tres fallos 503 interrumpieron la generación. Un flujo HTTP 200 puede contener un error de proveedor, así que también se comprobó el estado del evento dentro del flujo.

Las 59 referencias mínimas estaban presentes en la reconstrucción. La telemetría de las 30 peticiones confirmó el tamaño de las instrucciones, la ausencia de recortes y la ausencia de respuestas previas en la petición. Entre los fallos hubo prioridades mal interpretadas, límites inclusivos, confusión entre una fracción y un porcentaje, y un ternario incompleto. En cuatro de los seis contrastes no llegó una respuesta a tiempo. Solo un contraste era correcto y llegó tarde.

La serie agotó sus 30 preguntas. El plan inicial se detuvo antes de enviar la primera pregunta de Prisma. Esas dos series **usan configuraciones distintas**, por lo que su suma no demuestra estabilidad.

## Segunda revisión

En `5e96fe7` se retiraron los títulos que el modelo repetía como consignas. Se pide calcular primero cada condición y citar la operación del auxiliar cuando interviene. El cálculo local admite también etiquetas literales en condicionales simples. El clasificador distingue entre localizar pruebas y pedir escribir una prueba. El límite de salida sigue en 2.560 tokens. El nivel `MINIMAL` para la ruta corta de Gemini 3.5 Flash-Lite está entre los [niveles de razonamiento documentados por Google](https://ai.google.dev/gemini-api/docs/thinking). La velocidad se evalúa con los dos relojes y se mide la pérdida de contenido por separado.

La recreación de Marea y Norte conservó 120/120 referencias, con 720 bytes de mediana para la instrucción y 1.766,5 bytes de mediana para la petición. En Prisma aparecieron 58/60 pasajes frente a los 57/60 de la comprobación previa. Se recuperó el auxiliar en L02. En K10 faltó la calibración y en M01 faltó la norma de descuento. Los tres se cuentan en la evaluación sin elegir fuentes manualmente. El resultado previo de 101/105 en Transfer se mantuvo.


[Prisma, revisión 5e96fe7](gemini-prisma-5e96fe7.csv) consiguió **12/30** en conjunto. Fueron 13 correctas con citas y 27 a tiempo. En ingeniería siete de 18 fueron correctas y las siete llegaron a tiempo. En lecturas directas hubo dos de seis conjuntas y en contrastes tres de seis. En las tres mediciones con datos ausentes se perdió precisión. Las 30 respuestas quedaron guardadas, con un reintento interno tras un 503.

En ambas tandas las instrucciones de cada consulta coincidieron en tamaño con la reconstrucción y los pasajes citados coincidieron en número y ruta. No se envió ninguna respuesta previa ni se recortaron fuentes. Los controles de citas aceptaron respuestas que contenían errores semánticos. Por ejemplo, en L02 se citaron tanto la resta de tiempos como la regla, pero la propuesta invirtió los extremos abierto y cerrado. En M01, sin la regla comercial a la vista, el modelo trató una pista sobre el redondeo como si fuera el acuerdo.

## Tercera revisión

La candidata `0f0b57b` vuelve a `LOW`. La caída en calidad de ingeniería en Prisma desaconseja elegir el mínimo solo por su velocidad. Como los enunciados y las instrucciones cambiaron a la vez, la comparación no mide el efecto causal del nivel de razonamiento.

- Las llamadas entre archivos sin conexión con la función nombrada dejan de recomendarse como pasos necesarios. En K04 el aviso de seguir una cadena de llamadas ajena desapareció del mensaje. Se conservan los extractos y los números de referencia.
- El selector reconoce más formas verbales de corrección en español. Al repetir la construcción local de M01 se incluyó la norma del descuento. Prisma pasó a 59/60 pasajes. Persiste la omisión de un auxiliar en K10.
- Los pedidos de un cálculo reproducible después de preguntar por una medición observada se separan de los cambios en el código. En el ensayo local, L08 recibió instrucciones de medición. Los resultados originales de Prisma se conservan sin corregir su puntuación.
- [Pino](../src-tauri/tests/fixtures/technical-qa/pino/rubrica.md) se fijó en `2d38b67` antes de probar la revisión. El ensayo local recuperó 59 de los 60 pasajes. Faltó la nota de J08 y D05 se clasificó como lectura en vez de solución. Se mantuvieron ambos en la tanda.


[Pino, revisión 0f0b57b](gemini-pino-0f0b57b.csv) obtuvo **14/30** en conjunto, con 17 correctas con citas y 23 guardadas dentro del límite. De los 16 fallos conjuntos, diez fueron errores de contenido en respuestas admitidas, tres fueron respuestas correctas tardías, dos fueron rechazos de verificación y uno fue un error 503. La ingeniería llegó a **9/18**, con 10 correctas y 13 a tiempo. En dos mediciones de tres se reconoció la ausencia de datos y se dio el procedimiento completo. Solo una llegó a tiempo.

El contraste entre D10 y E09 muestra el límite del cálculo local. En ambos, la app calculó los resultados del código original y de la corrección sugerida. En D10 la propuesta sí respetaba la regla. En E09 la expresión propuesta calculó dos cajas para nueve tomos y dejó fuera la caja adicional exigida. Se puntuó como error. En D07 se recibió una explicación correcta con una afirmación extra sobre una regla ajena al problema. También se puntuó como error.

## Correcciones posteriores y comprobación local

La revisión `e41efd9` se probó **sin volver a consultar a Gemini**. No tiene una nota de generación ni de latencia propia. Un diagnóstico para las pruebas sintéticas registra por separado la evidencia recuperada, la seleccionada y la incluida en el JSON final. En el uso normal no se activa ese diagnóstico.

- Una petición de trazar una función con argumentos concretos podía interpretarse como una consulta al grafo del proyecto. En K10 faltaba la propia definición de la calibración en la búsqueda inicial. La nueva clasificación recupera los tres pasajes sin alterar las peticiones explícitas de dependencias.
- Una petición de medición podía tratarse como una lectura directa. J08 vuelve a incluir su regla. En sentido inverso, D07 dejó de incluir una nota de otra función en una pregunta de ejecución. La petición de formular una propuesta en español de D05 ya llega como ingeniería.
- El control de regresiones añade las 90 consultas a las anteriores. Las tres series nuevas conservan 179/179 referencias mínimas en el mensaje final. Marea y Norte conservan 120/120. Las 150 consultas siguen la ruta prevista y la pregunta llega íntegra. Transfer sigue en 101/105. En Marea y Norte la mediana de la petición completa pasa de 2.348,5 a 1.816 bytes. Estas preguntas se usaron después en desarrollo. No se pueden volver a presentar como inéditos.

## Cuota y límites

Se hicieron 129 intentos de red para 90 preguntas inéditas y 36 repeticiones de desarrollo. Se observaron siete errores 503, tres recuperados por el reintento interno, y ningún 429. El máximo fue ocho intentos en una ventana de 61 segundos. La reserva estimada al final fue de 109 de las 500 solicitudes diarias de este modelo, calculado a partir del último contador y del consumo conocido. Es una estimación que puede variar si otras aplicaciones usan el mismo proyecto.

Las mediciones no superan el control de publicación. La mejora temporal frente a Marea y Norte coincide con una reducción de las incidencias del proveedor. El contenido siguió fallando incluso en respuestas rápidas. No se puede atribuir toda la diferencia al mensaje ni al razonamiento.

## Verificación de la revisión local

La compilación normal de macOS terminó correctamente. Se comprobó que su ejecutable no contiene la entrada de la prueba aislada. Pasaron 543 pruebas de Rust, 199 de interfaz, 16 del evaluador y los cuatro controles adicionales de recuperación técnica. La ejecución general de Rust dejó 32 pruebas marcadas para ejecución explícita, entre ellas los cuatro controles que se ejecutaron después. La de interfaz omitió una prueba.

La aplicación instalada sigue siendo la 0.1.67. Esta evaluación no dio lugar a una publicación.

## Cómo comprobar los resultados

Desde la raíz del proyecto, la comparación debe terminar con código 1 mientras estas series no acrediten estabilidad.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/compare.py" --require-sustained \
  docs/gemini-olmo-9253e25.csv docs/gemini-prisma-5e96fe7.csv docs/gemini-pino-0f0b57b.csv
```

En el entorno de compilación de macOS se puede inspeccionar una petición sintética sin utilizar la cuota. El registro contiene el enunciado y los archivos ficticios de esa serie.

```sh
source scripts/macos-env.sh
cd src-tauri
WB_AUDIT_SYNTHETIC=1 WB_TECHNICAL_SUITE=pino WB_TECHNICAL_MODEL=gemini-3.5-flash-lite \
  cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
```


## Desglose de las nuevas series

| Serie y grupo | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|
| Olmo · Ingeniería | 10/18 | 10/18 | 8/18 |
| Olmo · Ejecución | 4/6 | 3/6 | 3/6 |
| Olmo · Contraste | 1/6 | 2/6 | 0/6 |
| Olmo · Español | 8/15 | 8/15 | 6/15 |
| Olmo · Inglés | 7/15 | 7/15 | 5/15 |
| Olmo · Proyecto A | 4/10 | 5/10 | 3/10 |
| Olmo · Proyecto B | 6/10 | 6/10 | 4/10 |
| Olmo · Proyecto C | 5/10 | 4/10 | 4/10 |
| Olmo · Medición sin datos | 0/3 | 0/3 | 0/3 |
| Prisma · Ingeniería | 7/18 | 17/18 | 7/18 |
| Prisma · Ejecución | 3/6 | 4/6 | 2/6 |
| Prisma · Contraste | 3/6 | 6/6 | 3/6 |
| Prisma · Español | 7/15 | 12/15 | 6/15 |
| Prisma · Inglés | 6/15 | 15/15 | 6/15 |
| Prisma · Proyecto A | 3/10 | 10/10 | 3/10 |
| Prisma · Proyecto B | 5/10 | 8/10 | 4/10 |
| Prisma · Proyecto C | 5/10 | 9/10 | 5/10 |
| Prisma · Medición sin datos | 0/3 | 3/3 | 0/3 |
| Pino · Ingeniería | 10/18 | 13/18 | 9/18 |
| Pino · Ejecución | 3/6 | 6/6 | 3/6 |
| Pino · Contraste | 4/6 | 4/6 | 2/6 |
| Pino · Español | 8/15 | 10/15 | 6/15 |
| Pino · Inglés | 9/15 | 13/15 | 8/15 |
| Pino · Proyecto A | 4/10 | 6/10 | 3/10 |
| Pino · Proyecto B | 6/10 | 8/10 | 5/10 |
| Pino · Proyecto C | 7/10 | 9/10 | 6/10 |
| Pino · Medición sin datos | 2/3 | 2/3 | 1/3 |

Los grupos por idioma, proyecto y tipo se solapan. Una mediana incluye solo las respuestas guardadas. Se cuentan todas las preguntas al calcular los porcentajes. El tiempo de un aviso de rechazo puede cumplir el reloj, pero el aviso recibe cero en calidad.

# WhisperBuddy · Evaluación de ingeniería de la revisión 51

El 2026-12-16 se probaron las dos longitudes de respuesta con Gemini 3.5 Flash-Lite. **Ninguna alcanzó 24/30 correctas, con citas y guardadas en menos de cinco segundos, en dos series seguidas.** En Estándar hubo 46/60 correctas con citas y ninguna a tiempo. En Breve hubo 12/60 correctas con citas y cinco a tiempo. La [evaluación posterior de la revisión 52](validacion-ingenieria-revision-52-20261216.md) registró 20/60 aciertos en plazo en Breve.

## Cómo se hizo la prueba

Después del [piloto y la comparación con la 44](validacion-ingenieria-comparacion-44-68-20261216.md), se hicieron 150 envíos con material sintético. Se usaron 120 preguntas distintas, repartidas en dos series por modo con quince en español y quince en inglés en cada serie. Otras quince preguntas distintas se usaron una vez en cada modo para comparar los efectos de la preferencia de longitud. Esa comparación no cuenta para el objetivo.

Se fijaron los enunciados, casos, fuentes y resultados esperados antes de enviar cada banco. Se verificaron los cuerpos de las peticiones contra el ensayo sin red. Las fuentes consisten en repositorios y notas Markdown con requisitos. Se incluyó la consulta que no recuperó todas las fuentes. Los intentos fueron secuenciales, como máximo seis por minuto, sin repeticiones ni cambio de modelo.

Se usó el código de la revisión interna 51 sobre `0390905`. El lanzador privado de Estándar fue `548af42e80` y el de Breve `552fef6582`. Se cambió la preferencia de longitud del formulario. La instrumentación de prueba clasifica los errores sin guardar los mensajes ni las cabeceras originales. En los registros la columna `revision` identifica el ejecutable de prueba mediante el prefijo de su SHA-256. No corresponde al número de versión comercial.

El reloj empieza con el clic en el formulario y termina tras releer la respuesta guardada. Un cálculo local, el primer texto y una vista parcial no cuentan como respuesta completa. Una cita debe respaldar el hecho con el pasaje pertinente. Se revisó tanto el texto de Gemini como las referencias que el cliente asocia a la respuesta guardada. La evaluación incluye los fallos del servicio, las respuestas truncadas y los rechazos del lector. El mismo agente que preparó la prueba calificó el contenido con el orden barajado, antes de revelar los tiempos individuales. Es una evaluación interna con ejercicios cortos. No mide la tasa en repositorios de producción ni en conversaciones reales.

## Dos series de 30 en Estándar

| Serie | Fuentes completas | Guardadas | Correctas con citas | También en menos de 5 s | Mediana de guardado |
| --- | ---: | ---: | ---: | ---: | ---: |
| Alder | 29/30 | 25/30 | 21/30 | 0/30 | 9.284 ms |
| Birch | 30/30 | 27/30 | 25/30 | 0/30 | 9.161 ms |
| Total | 59/60 | 52/60 | 46/60 | 0/60 | 9.193,5 ms |

[Registro de Estándar](validacion-ingenieria-revision-51-20261216-estandar.csv). La segunda serie alcanzó el umbral de contenido y citas. Las dos quedaron por debajo del umbral de tiempo. El 46/52 entre las respuestas guardadas sirve para diagnosticar el contenido, pero excluye ocho fallos y no es la tasa de éxito del producto.

| Tipo de pregunta | Correctas con citas | Fallos 503 |
| --- | ---: | ---: |
| Aritmética | 14/18 | 0 |
| Límites | 3/3 | 0 |
| Funciones auxiliares | 9/12 | 1 |
| Datos ausentes | 5/7 | 2 |
| Mutaciones | 3/6 | 0 |
| Concurrencia | 5/6 | 0 |
| Unidades | 7/8 | 0 |

En español hubo 22/30 aciertos con citas y en inglés 24/30. Los tres 503 coincidieron con preguntas en español. Esta muestra no separa el idioma de la variabilidad del servicio.

### Qué consumió el tiempo

La mediana desde el clic hasta iniciar la petición fue de 58 ms en las 60 consultas. En las 52 respuestas guardadas se esperaron entre 5.320 y 16.253 ms desde el envío hasta recibir cabeceras, con una mediana de 8.517 ms. El primer texto llegó entre 0 y 1 ms después de las cabeceras. Completar la respuesta desde el primer texto llevó 275,5 ms de mediana. Confirmar el guardado añadió 3,5 ms. Cada mediana se calculó por separado.

La espera anterior a las cabeceras incluye red, cola y procesamiento remoto. El cliente no permite repartir ese tiempo entre los tres componentes. La correlación entre tokens de entrada y tiempo al primer texto fue de −0,045 en las 52 respuestas guardadas. Con tokens de razonamiento fue de 0,357 en las 51 que informaron ese dato. Las correlaciones no identifican una causa. En 16 preguntas el cliente pudo adelantar un cálculo local en 57,5 ms de mediana. Ninguna de las 55 vistas previas con citas llegó en menos de cinco segundos.

### Revisión de los catorce fallos de contenido y entrega

- En A15, B13 y B30 Google indicó alta demanda con HTTP 503 y estado UNAVAILABLE. Las tres respuestas de error llegaron sin una espera sugerida. Solo la más rápida, de 1.440 ms hasta el cierre, podía dejar margen para el reintento normal. Aun recuperando los tres fallos de inmediato, 57 intentos ya habían recibido el primer texto después de cinco segundos.
- En A13 y B17 la generación terminó por límite de tokens. A13 fue además la única consulta a la que no llegó la función auxiliar requerida. No se puede atribuir a esa ausencia la causa del corte.
- A19 y A27 incluían resultados y pruebas aprovechables. El lector trató una etiqueta de prueba en castellano como otra lista de resultados. La prueba local con A19 aisló la causa. Quitar el formato de la referencia no cambió el rechazo. Cambiar solo el separador del subtítulo sí lo evitó. En A18 se rechazó una referencia al auxiliar dentro del campo de comprobación.
- Los otros seis fallos sí llegaron al usuario. Incluyen una unidad mal descrita, la pérdida de espacios en el resultado previo, los extremos de un intervalo declarados fuera del rango, una afirmación sin respaldo sobre pruebas adicionales, una prueba de concurrencia que describe la carrera sin comprobar la solución y una afirmación de que el tipo se conserva cuando el retorno cambia de número a lista. Los motivos por caso figuran en el registro.

Un prototipo aislado del lector distinguió una descripción de prueba de un segundo par de valores. Recuperó A19 y A27, mantuvo el rechazo de A18 y no alteró las 275 reproducciones anteriores. Pasó 30 variaciones de formato, incluidas las mismas quince con el encabezado en otra línea. Se preparó después de observar los fallos. La revisión 51 medida y sus puntuaciones permanecen intactas.

## Dos series de 30 en Breve

| Serie | Fuentes completas | Guardadas | Correctas con citas | También en menos de 5 s | Mediana de guardado |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fir | 30/30 | 30/30 | 8/30 | 3/30 | 5.668 ms |
| Larch | 30/30 | 28/30 | 4/30 | 2/30 | 5.144,5 ms |
| Total | 60/60 | 58/60 | 12/60 | 5/60 | 5.434,5 ms |

[Registro de Breve](validacion-ingenieria-revision-51-20261216-breve.csv). Llegaron las 132 fuentes exigidas. Hubo primer texto antes de cinco segundos en 30 consultas y guardado antes de cinco segundos en 23. En 28 respuestas se citaron todos los archivos necesarios, pero 16 de ellas seguían incompletas, incorrectas o sin apoyo para alguna afirmación. Hubo siete aciertos de ocho ante datos ausentes y ninguno de doce en cálculos con función auxiliar.

### La instrucción que contradecía la pregunta

En 44 de las 46 preguntas de Breve sobre cálculos, conversiones, límites, funciones auxiliares y mutaciones, la app eligió la ruta de describir el código. En 41 de esas 44, el sistema ordenó explícitamente omitir las propuestas aunque se solicitaban cambios. En ese subconjunto solo acertó dos con citas. La detección de varias tareas en una misma pregunta dependía de que estuviera seleccionada la longitud Estándar.

Por ejemplo, al pedir calcular una factura, mantener la función auxiliar y corregir un cargo fijo, Gemini recibía la implementación, la auxiliar y la regla de cobro. También recibía esta orden del sistema.

> Trace the implementation only. Skip policy, approvals and proposals.

Una respuesta podía acertar las dos cifras actuales y seguir sin dar una solución. Separar las fuentes recuperadas, las instrucciones enviadas y el contenido guardado permite detectar esta pérdida.

## Comparación con las mismas preguntas

[Registro de las quince parejas](validacion-ingenieria-revision-51-20261216-pares.csv). El ejecutable `c7c3cbc24a` probó cada pregunta una vez por modo. Se alternó qué modo iba primero. Se ocultaron los nombres de las variantes y sus tiempos al calificar. El formato de la respuesta podía dar pistas sobre el modo.

| Modo | Guardadas | Correctas con citas | También en menos de 5 s | Mediana de guardado |
| --- | ---: | ---: | ---: | ---: |
| Estándar | 12/15 | 10/15 | 2/15 | 9.104,5 ms |
| Breve | 14/15 | 4/15 | 1/15 | 4.719,5 ms |

En once parejas se guardaron ambas respuestas. En el conjunto de las quince, ocho preguntas tuvieron un acierto con citas solo en Estándar, dos solo en Breve, dos en ambos y tres en ninguno. Los dos aciertos en plazo de Estándar correspondieron a reconocer decisiones pendientes. El de Breve corrigió la mutación de una lista. Aunque Breve guardó nueve respuestas antes de cinco segundos, ocho de ellas fallaron en contenido o citas.

La longitud cambió la instrucción enviada, el uso de cálculos locales, el nivel de razonamiento y el máximo de salida. Estándar usó MEDIUM y 2.560 tokens. Breve usó LOW y 640. Los archivos disponibles y los pasajes necesarios eran iguales en cada pareja. En seis se enviaron los mismos fragmentos en el mismo orden, en tres se reordenaron y en seis hubo diferencias de fragmentos adicionales. La columna `contexto` distingue estos casos con `same`, `order` y `extra`. La comparación no permite atribuir la diferencia a un solo parámetro.

En P01, Estándar aplicó el coste fijo después de la función auxiliar y verificó los dos importes. Breve reprodujo el cálculo anterior. En P11, Breve corrigió la mutación y Estándar recibió una respuesta que el lector rechazó. En P08 solo Breve pudo responder tras un 503 en Estándar. En P14 se interrumpió el flujo de Estándar. Se mantuvieron todas las pérdidas en el recuento.

## Cómo interpretar un 503

[Google distingue la sobrecarga del servicio de los límites de uso](https://discuss.ai.google.dev/t/handling-429-503-errors-from-the-gemini-api/124640). Su [guía de diagnóstico](https://ai.google.dev/gemini-api/docs/troubleshooting) recomienda una espera progresiva ante fallos transitorios. La [documentación de límites](https://ai.google.dev/gemini-api/docs/rate-limits) advierte de que la capacidad efectiva varía.

En el ensayo anterior hubo 17 errores 503 en 54 envíos. Doce terminaron después del límite de cinco segundos. Uno llegó como evento dentro de un flujo con HTTP 200. No se conservó el mensaje que detallaba el motivo, así que no se puede atribuir retrospectivamente cada error a la misma causa.

Para preguntas técnicas rápidas el cliente normal admite un reintento de un 503 si quedan más de 2.850 ms después de esperar al menos 500 ms, con una variación aleatoria de hasta 125 ms y respetando Retry-After. Por tanto, ni siquiera en el caso más favorable puede reintentar un 503 que se conoce a partir de 1.650 ms desde el inicio. En las 17 ocasiones anteriores ya era tarde para ese reintento. Los ensayos desactivan la repetición automática para medir cada envío una sola vez. No se usó otro modelo como sustituto.

En los 150 envíos nuevos hubo siete 503 (4,7 %) y ningún 429. Los siete indicaron alta demanda y estado UNAVAILABLE. Cuatro llegaron por HTTP y otros tres dentro de una transmisión iniciada con HTTP 200. No hubo un tiempo de reintento sugerido. Cinco de los siete terminaron después de cinco segundos y solo uno dejaba margen teórico para un reintento normal. El descenso desde 17/54 coincide con otra franja de servicio. No demuestra una mejora causada por la app.

## Qué cambia en la revisión 52 local

- La detección de los objetivos de una consulta escrita independiente con Git y notas autorizadas dejó de depender de la longitud. Una explicación inicial puede ir acompañada de una corrección, una medición o una solicitud de pruebas. Se mantienen los controles para turnos seleccionados, consultas automáticas, material mixto y réplicas.
- Las instrucciones de formato libre piden una corrección y sus resultados cuando el usuario pide cambiar el comportamiento. Si solo pide una prueba, la respuesta debe dar condiciones, entradas y resultados esperados. Se evita que una clasificación incompleta silencie la segunda parte de la pregunta. En Breve se trata la extensión de una solución como una orientación para conservar pruebas y citas.
- Un subtítulo descriptivo en español tras un resultado concreto conserva las validaciones de ese campo. Se siguen rechazando ejemplos duplicados, referencias inválidas y campos repetidos sin estructura.

### Qué está comprobado sin red

Se reconstruyeron 150 instrucciones del sistema y configuraciones de generación a partir de las preguntas y los pasajes del ensayo. Las 75 de Estándar permanecieron iguales y se mantuvo la configuración de generación en las 150. En Breve cambiaron 60 instrucciones de 75. Ninguna conservó la prohibición general de formular propuestas. En dos ejercicios de la serie de Breve que pedían cambios el clasificador aún eligió describir el código. En seis eligió pruebas. En esos casos el texto deja explícitamente abierta la corrección solicitada. Esto no demuestra que el modelo vaya a resolverlos.

El lector reprodujo las 275 salidas de control sin cambios y superó 30 variantes de formato. Al reproducir tres rechazos de Estándar recuperó A19 y A27 y siguió rechazando A18. Se reprodujeron después las trece salidas completas de Estándar de la comparación emparejada. El nuevo lector pudo mostrar las doce anteriores y P11, que también contenía un subtítulo de prueba. Aceptar el formato no certifica el contenido ni el plazo. El recuento en vivo de la 51 se mantiene.

Pasaron 592 pruebas activas de Rust y 26 de Python. La ejecución ordinaria de Rust omitió 34 marcadas para ejecución explícita. Se corrieron por separado los diagnósticos de intención y verificación y el control de recuperación y ruta con 210 preguntas congeladas. Los tres pasaron. En la auditoría adicional de 810 casos históricos llegaron a la petición las 2.466 referencias necesarias, sin pérdidas de ruta según ese control. Este resultado mide la construcción de peticiones con fuentes conocidas, no la calidad de las respuestas.

La siguiente medición necesita preguntas nuevas. El primer paso es verificar si llega texto a tiempo. Si la espera previa al primer texto supera cinco segundos, el formato y el guardado por sí solos no pueden recuperar ese caso. Para comparar la calidad de las revisiones conviene conservar la longitud y el nivel de razonamiento y alternar el orden de envío. La app instalada sigue en la versión pública 0.1.68.

## Reproducir el recuento

Desde la raíz del repositorio se pueden comprobar el orden de las parejas, los tiempos, los denominadores y la puntuación conjunta. El indicador de calidad procede de la revisión de contenido y citas. Los CSV no contienen las peticiones, las respuestas completas ni datos de cuentas.

```sh
qa=src-tauri/tests/fixtures/technical-qa
base=docs/validacion-ingenieria-revision-51-20261216
python3 -B "$qa/audit_engineering.py" "$base-estandar.csv"
python3 -B "$qa/audit_engineering.py" "$base-breve.csv"
python3 -B "$qa/audit_engineering.py" "$base-pares.csv" --compare-levels
```

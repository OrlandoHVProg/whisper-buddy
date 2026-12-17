# WhisperBuddy · Prueba de ingeniería de la revisión 52

**La revisión 52 acertó 9/30 y 11/30 con citas en menos de cinco segundos.** Para cumplir el objetivo se exigen 24/30 en cada serie. Si se elimina el límite de tiempo, los resultados son 19/30 y 17/30. La [medición posterior de la 53](validacion-ingenieria-revision-53-20261216.md) obtuvo 8/30 y 5/30 en plazo.

## Dos series inéditas con el modo Breve

Cada serie incluye 15 preguntas en español y 15 en inglés. Se mantuvieron el mismo ejecutable, nivel LOW y límite de 640 tokens. El piloto de desarrollo se cuenta aparte.

| Serie | Fuentes completas | Guardadas | Guardadas antes de 5 s | Correctas con citas | También antes de 5 s | Mediana de guardado |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Jade | 30/30 | 29 | 14 | 19 | 9 | 5.234 ms |
| Onyx | 30/30 | 28 | 17 | 17 | 11 | 3.586 ms |
| Total | 60/60 | 57 | 31 | 36 | 20 | 4.107 ms |

[Registro con el motivo de cada calificación](validacion-ingenieria-revision-52-20261216-breve.csv). El acierto conjunto fue del 33,3 %. En Breve la 51 había obtenido 5/60 con 12/60 correctas con citas. Frente a esa medición hay 15 aciertos más en plazo y 24 más sin condicionar el tiempo. En Estándar la 51 obtuvo 46/60 correctas con citas y ninguna en plazo. Cambiaron los enunciados y las condiciones del servicio. Esta comparación no permite atribuir la diferencia a una modificación concreta ni afirmar que se conservaron todos los aciertos anteriores.

## Dónde se perdieron las otras 40

- **21 fallos de contenido o citas.** Gemini recibió las 132 referencias necesarias en las dos series y mencionó todos los archivos exigidos en 56 respuestas. En 20 de esas 56 la solución seguía siendo incorrecta, incompleta o mal sustentada. En J09 solo se citó la nota y se perdió la ejecución actual. En ninguna de las 60 peticiones apareció la orden anterior de omitir propuestas. Las 57 respuestas guardadas terminaron con STOP.
- **16 respuestas válidas tardías.** En 12 el primer texto ya llegó tarde y en otras cuatro se cruzó el umbral al completar la respuesta. Hubo primer texto antes de cinco segundos en 40 intentos. El guardado a tiempo de 31 respuestas ya limita el resultado posible incluso si todas ellas fueran correctas.
- **3 errores de alta demanda.** O05 falló con HTTP 503. J26 y O10 recibieron HTTP 200 y después un error 503 en el flujo. No se recibió una espera sugerida. El piloto tuvo dos HTTP 503 más. Los cinco errores indicaron UNAVAILABLE. No hubo ningún 429 ni se duplicaron solicitudes. Incluso contando los tres errores de las series como aciertos en plazo se obtendría 23/60. La [guía de errores de Gemini](https://ai.google.dev/gemini-api/docs/troubleshooting) recomienda espaciar los reintentos ante errores transitorios. En esta medición se mantuvo un solo intento para controlar el consumo y poder atribuir los tiempos.

En las 60 consultas la preparación local tardó 52 ms de mediana. En las 57 guardadas, la mediana desde el inicio de la petición hasta las cabeceras fue 2.891 ms, desde las cabeceras al primer texto 0 ms, desde ahí hasta el fin 380 ms y del fin al guardado 4 ms. El percentil 80 hasta el primer texto desde el clic fue 6.978 ms entre las guardadas. Se calcularon los percentiles de cada fase por separado. El tiempo anterior a las cabeceras incluye red, cola y procesamiento remoto.

| Tipo | Correctas con citas | También antes de 5 s |
| --- | ---: | ---: |
| Aritmética | 12/19 | 6/19 |
| Límites | 1/4 | 0/4 |
| Funciones auxiliares | 6/12 | 5/12 |
| Datos ausentes | 5/6 | 3/6 |
| Mutaciones | 3/6 | 1/6 |
| Concurrencia | 5/6 | 3/6 |
| Unidades | 4/7 | 2/7 |

En español hubo 15/30 correctas con citas y en inglés 21/30. En plazo fueron 10/30 en cada idioma. Los grupos pequeños sirven para identificar fallos concretos. Los temas y el idioma no se asignaron al azar.

### Errores que orientaron las correcciones

En J05 y O18 el modelo explicó el comportamiento deseado como si ya existiera. En J22 y O29 quitó espacios que el código conservaba. En O15 los totales eran correctos, aunque las llamadas al auxiliar que decía haber seguido daban otros valores. J13 citó la versión anterior como prueba de los nuevos resultados. J14 y O23 añadieron al final un ejemplo de fallo falso. En J07 la prueba solo reprodujo el defecto previo. J01 y O20 repitieron valores anteriores al pedir una corrección. La indicación de no prescribir cambios cuando se piden solo pruebas sigue siendo necesaria, pero resulta perjudicial cuando se pide también modificar el comportamiento.

## Qué se ha medido

El 2026-12-16 se usó Gemini 3.5 Flash-Lite con el código de la revisión interna 52 sobre `0390905`. El ejecutable de prueba, identificado por `2df66662f8` en la columna `revision`, fue el mismo en ambos modos. La aplicación pública instalada siguió siendo la 0.1.68. [La evaluación anterior de la 51](validacion-ingenieria-revision-51-20261216.md) usó otros enunciados y otra franja horaria.

Se fijaron los enunciados, las fuentes y los resultados esperados antes de enviar el piloto. Las preguntas son nuevas dentro de los bancos registrados, aunque se repiten familias de problemas para poder comparar. Cada pregunta usa código TypeScript y requisitos en notas Markdown sintéticas. Se ejecutaron comprobaciones con Node en los casos de cálculo. Las propuestas de diseño admiten soluciones equivalentes en prosa. En cada solicitud se cotejaron los pasajes enviados con los originales y el cuerpo de la petición con su preparación sin red. No se incluyeron las respuestas de referencia.

La sesión de prueba usa un formulario de React en una ventana oculta, una reunión aislada sin turnos, la orden de consulta de la aplicación y la relectura de la respuesta en el historial. No simula la captura de audio, el dictado, el envío automático ni preguntas de seguimiento. Se hizo un intento por pregunta y modo. El reloj comienza al pulsar el botón del formulario. Cuenta como acierto una respuesta completa, correcta, con citas que respaldan los hechos y guardada antes de 5.000 ms. Los fallos del servicio y las respuestas sin guardar cuentan en el denominador.

Antes del piloto se completaron dos revisiones adversariales con Claude Opus 5.5 en esfuerzo alto, sin herramientas ni edición. La revisión general señaló la diferencia entre este ensayo y una llamada. La específica motivó registrar el cierre de la generación, verificar el comportamiento de las propuestas y comprobar por separado el lector de citas. La calificación la hizo el agente que preparó las preguntas, con las respuestas desordenadas y sin ver el tiempo individual ni el nombre de la variante. El formato puede revelar el modo. Es una evaluación interna, sin un segundo calificador independiente.

## Piloto con las mismas preguntas

[Doce intentos en orden de envío](validacion-ingenieria-revision-52-20261216-piloto.csv). Se alternó qué modo respondía primero. Los dos recibieron los trece pasajes necesarios para las seis preguntas. Estándar usó razonamiento MEDIUM y 2.560 tokens de límite de salida. Breve usó LOW y 640. La preferencia cambia también las instrucciones, el contexto adicional y cómo se muestra la respuesta. Esta prueba no aísla el efecto del nivel de razonamiento.

| Modo | Guardadas | Guardadas a tiempo | Correctas con citas | También en menos de 5 s | Mediana de guardado |
| --- | ---: | ---: | ---: | ---: | ---: |
| Estándar | 4/6 | 3/6 | 3/6 | 3/6 | 4.386,5 ms |
| Breve | 6/6 | 4/6 | 3/6 | 3/6 | 3.697,5 ms |

Los dos modos acertaron los mismos tres casos. En Estándar hubo dos HTTP 503 de alta demanda. En Breve se confundió el primer elemento de una lista invertida y se recomendó modificar una función auxiliar que el código propuesto sí preservaba. Ambos explicaron la carrera entre dos reservas, pero su prueba solo reprodujo el defecto. Faltó comprobar la garantía tras el cambio. Según el desempate previsto, se eligió Breve por el mayor número de respuestas guardadas a tiempo. El piloto queda fuera del resultado principal.

## Cambios locales posteriores a la evaluación

La 53 es interna. No recibió las preguntas en vivo y no se recalculó la puntuación de la 52 con sus cambios.

- En las solicitudes de cambio de formato libre se separan el comportamiento actual, la regla y el resultado previsto. Se pide conservar espacios y efectos secundarios, y evitar que el código antiguo sirva de cita para el resultado nuevo. Si hace falta un caso de regresión se prefiere un ejemplo del usuario donde el resultado cambie. La app ya no exige inventar un fallo adicional.
- En diseño concurrente se pide probar la propuesta con operaciones solapadas, comprobar qué ocurrió en cada solicitud y observar el estado compartido final. Se sigue admitiendo una solución en prosa.
- La selección de fuentes y la redacción de la consulta reconocen referencias a decisiones previas en español e inglés. En dos controles independientes, Estándar perdía la nota y pedía omitir la política. La nueva preparación incluye la nota en ambos. Se añadieron controles para distinguir un nombre de función y una decisión que se pide ignorar.
- El lector de respuestas estructuradas tolera una cita repetida dentro de un inciso si el campo ya la respalda. De 321 reproducciones, 320 mantuvieron el resultado y una recuperó la respuesta que antes rechazaba. De seis variaciones dirigidas, aceptó las dos válidas y bloqueó las otras cuatro, incluidas referencias ajenas o inexistentes.

### Cálculos locales que faltaban en Breve

En la 52, Estándar adjuntó valores escalares calculados por el cliente en 31 de las 60 consultas del ensayo sin red. Breve no lo hizo en ninguna. En la 53 las dos rutas comparten el mismo evaluador restringido, que interpreta expresiones compatibles sin ejecutar el repositorio del usuario. En Breve se limita a preguntas manuales independientes con pasajes breves de código y notas. Quedan fuera las conversaciones mixtas, los turnos enfocados, el diseño sin código, los encargos clasificados como solo pruebas y las mediciones. Cuando hay cálculos se explica que describen la versión actual. La propuesta y su comprobación siguen correspondiendo al modelo.

Se compararon sin red 132 cuerpos de petición con la 52, 66 por modo. Se conservaron los números de cita, el texto de los pasajes, los archivos y los parámetros de generación en ambas series. En Breve se adjuntaron 82 cálculos en 33 de las 60 preguntas, incluidas las llamadas auxiliares y las transformaciones de listas. Al ejecutar por separado las funciones sintéticas en Node, los resultados y efectos sobre las entradas coincidieron. Las pistas ampliaron el contexto en 103 bytes de mediana y 200 como máximo en esas 33 preguntas.

De esas 33, la 52 ya había acertado 13 a tiempo y otras nueve tarde. Hubo nueve fallos de contenido y dos de servicio. No se sabe cuántas ganará o perderá la 53. Las pistas solo describen el cálculo actual y no resuelven por sí mismas la corrección ni el tiempo de respuesta. Un nuevo ensayo debe vigilar regresiones en las respuestas válidas, además de contar mejoras.

### Controles y límites

Pasaron 594 pruebas activas de Rust y 26 de Python. La ejecución ordinaria de Rust omitió 34 marcadas para ejecución explícita. Se corrieron por separado los diagnósticos de intención y verificación y los 210 controles de recuperación y ruta. En la auditoría histórica de 810 casos se enviaron al constructor local las 2.466 referencias requeridas y se comprobaron en los cuerpos de petición. Estas pruebas no consumen cuota de generación.

En la primera candidata local de la 53, Estándar perdía una nota en J09 y podía tratar peticiones mixtas como lecturas directas. En J01, J15 y O20 los dos modos priorizaban una petición de pruebas cuando también se pedía un cambio. Esos tres casos se corrigieron antes de la [evaluación en vivo](validacion-ingenieria-revision-53-20261216.md). La 53 no corrige todas las ambigüedades de clasificación. Los ejemplos usados para localizar errores pasan a ser controles de desarrollo y quedan fuera de futuras pruebas de preguntas nuevas.

Para contrastar el efecto de los cálculos conviene alternar el orden de las variantes con ejemplos nuevos y mantener fijos el modelo, la longitud y el razonamiento en ese piloto. Google [documenta los niveles de razonamiento disponibles](https://ai.google.dev/gemini-api/docs/thinking). Una prueba de otro nivel requiere una comparación separada. Una mejora de tiempo no basta para adoptarlo si pierde correcciones válidas. Las dos series definitivas deben usar casos distintos a los del piloto.

## Reproducir el recuento

Los registros incluyen tiempos, estado de servicio y motivos de evaluación, sin cuerpos de petición, respuestas completas ni identificadores de cuentas. La columna de revisión es el prefijo del hash del ejecutable. El recuento comprueba pares, orden, tiempos y denominadores. La valoración del contenido y sus citas procede de la revisión descrita arriba.

```sh
qa=src-tauri/tests/fixtures/technical-qa
base=docs/validacion-ingenieria-revision-52-20261216
python3 -B "$qa/audit_engineering.py" "$base-piloto.csv" --compare-levels
python3 -B "$qa/audit_engineering.py" "$base-breve.csv"
```

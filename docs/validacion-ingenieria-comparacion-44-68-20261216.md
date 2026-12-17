# WhisperBuddy · Las mismas preguntas para la revisión 44 y la 0.1.68

Evaluación del 2026-12-16 con Gemini 3.5 Flash-Lite. La revisión 44 corresponde a `bc65954`. La aplicación pública 0.1.68 se probó desde `0390905`, con código de `c776693` y revisión interna 50. La revisión local 51 sigue en evaluación.

La [evaluación posterior de la revisión 51](validacion-ingenieria-revision-51-20261216.md) recoge las cuatro series completadas ese mismo día, la comparación de longitudes y el diagnóstico de los 503.

## Comparación de versiones

| Compilación | Guardadas | Correctas con citas | También en menos de 5 s | Mediana de guardado |
| --- | ---: | ---: | ---: | ---: |
| 44 | 5/12 | 4/12 | 1/12 | 6.621 ms |
| 0.1.68 | 6/12 | 6/12 | 2/12 | 5.546 ms |

[Los 24 intentos por orden de envío](validacion-ingenieria-comparacion-44-68-20261216-versiones.csv) conservan los errores del proveedor. Hubo siete 503 en la 44. En la 0.1.68 hubo cuatro 503 HTTP, un evento 503 dentro de HTTP 200 y un flujo interrumpido. Las medianas de guardado usan solo respuestas persistidas. El objetivo completo incluye todos los intentos.

Solo hubo cuatro preguntas con dos respuestas. Cada una aporta información distinta.

| Pregunta | 44 | 0.1.68 | Diferencia observada |
| --- | ---: | ---: | --- |
| M01 | 6.621 ms | 18.707 ms | Las dos acertaron fuera de plazo. La 44 expresó el cálculo equivalente. La publicada reutilizó la función auxiliar. |
| M02 | 4.785 ms | 5.285 ms | Las dos acertaron. El primer texto llegó a los 4.733 y 4.830 ms. Solo la 44 terminó a tiempo. |
| M08 | 6.950 ms | 4.590 ms | Ambas resolvieron la carrera entre dos trabajadores. La publicada terminó en plazo. |
| M11 | 4.083 ms | 2.970 ms | La 44 reprodujo la mutación sin corregirla. La publicada propuso una lectura sin mutación. Ambas habían recibido una instrucción que prohibía proponer un cambio, pese a que se pedía evitar el efecto secundario. |

M05 solo tuvo respuesta en la 44. M07 y M09 solo en la publicada. En M03, M04, M06, M10 y M12 fallaron las dos. Con cuatro pares completos y una victoria de tiempo por lado en las tres respuestas correctas de ambos, no se puede atribuir a las instrucciones la velocidad del [21/30 histórico de la 44](validacion-ingenieria-revision-44.md).

Se comparó cada cuerpo enviado con su reconstrucción previa. En las doce parejas solo cambió la instrucción del sistema. En otras 90 preguntas históricas reconstruidas sin red, 88 cambiaron solo esa instrucción. Dos cambiaron también los datos entregados, al recuperar una importación y al incluir cálculos locales. La configuración de generación se mantuvo en las 90.

## Comparación del nivel de razonamiento

En [otras doce parejas de desarrollo](validacion-ingenieria-comparacion-44-68-20261216-razonamiento.csv) se usó el mismo ejecutable con las primeras correcciones. El único cambio del JSON fue `thinkingLevel`. Se mantuvo el límite de salida de 2.560 tokens.

| Nivel | Guardadas | Correctas con citas | También en menos de 5 s | Mediana al primer texto |
| --- | ---: | ---: | ---: | ---: |
| MEDIUM | 10/12 | 10/12 | 2/12 | 6.007 ms |
| LOW | 12/12 | 4/12 | 3/12 | 2.176 ms |

Con MEDIUM, siete aciertos ya llegaban tarde al primer texto y otro se perdió al completar la respuesta. Hubo un 503 y un flujo interrumpido. Con LOW, cuatro respuestas copiaron instrucciones o nombres internos en lugar de explicar la regla. También fallaron el resultado de una mutación, la conversión de unidades antes de llamar a un auxiliar, la conclusión sobre un límite desconocido y la comprobación del estado tras una carrera. El fichero citado por sí solo no demuestra el requisito.

MEDIUM acertó en exclusiva B01, B02, B04, B06, B09, B10 y B11. LOW acertó en exclusiva B07, que falló por disponibilidad con MEDIUM. En plazo, B01 fue exclusiva de MEDIUM, B05 y B07 de LOW y B12 de ambos. Se conservó MEDIUM para estas preguntas. La comparación de tiempo por sí sola habría favorecido la variante que perdió siete aciertos de contenido.

## Método

Se congelaron primero preguntas, fuentes sintéticas, resultados esperados y orden. Se alternó qué variante respondía primero. Se instrumentó el formulario React y el comando real de la app en copias aisladas, con un único intento por envío. Las compilaciones de ensayo suprimen los reintentos automáticos para impedir que se confundan con una segunda oportunidad. El cronómetro empieza al pulsar y termina al releer la respuesta guardada. Un avance parcial o un cálculo local nunca detiene el reloj.

Se revisaron las respuestas mezcladas y ocultando variante y tiempos individuales, con acceso a la pregunta, la rúbrica y las fuentes. La revisión la hizo el mismo agente que preparó la prueba. Se contrastaron las rutas citadas por el modelo antes de añadir la traza local y las citas de la respuesta final. Las trazas pueden completar el resultado actual cuando el código está citado. Una solución equivalente es válida. Una omisión importante, una contradicción o una atribución falsa impiden el acierto. Los registros públicos solo incluyen identificadores sintéticos, medidas y motivos resumidos.

## Cambios de la revisión interna 51

- Recupera de la 44 la separación entre explicar la expresión actual con su cita y citar el requisito aparte. Si hay una traza escalar verificada de la función solicitada, la app enseña los valores actuales y pide a Gemini que compruebe el cambio. Conserva los controles posteriores de unidades, límites y efectos secundarios.
- Trata una petición de corregir y probar como una tarea mixta. En diseño concurrente pide identificar el recurso compartido, la condición que debe mantenerse, la operación atómica y el resultado observable de dos solicitudes solapadas. La conversación de arquitectura puede resolverse sin código.
- Conserva las notas relevantes cuando una pregunta empieza pidiendo el resultado de una función y acaba preguntando qué falta para tomar una decisión. Distingue cálculo, aprobación y dato pendiente.
- Comprueba ejemplos intercalados, entradas omitidas o repetidas y contradicciones entre la expresión propuesta y el resultado declarado. Distingue un ejemplo erróneo citado para explicar un problema. Acepta una prueba en prosa sin campos completos cuando aporta hechos con citas separadas y una comprobación concreta de la colección, sin saltarse las trazas verificables.
- El auditor comprueba el orden alterno, detecta errores en el flujo incluso tras HTTP 200 y permite comparar dos niveles en el mismo binario.

Se realizaron dos revisiones adversariales con Claude CLI, Opus 5.5 en esfuerzo alto, con material público y sintético sin acceso a herramientas. Se revisó primero el proceso y después el problema de ingeniería. Entre las correcciones posteriores se incluyeron las carreras falsas por intervalos solapados, la comprobación del JSON real y la separación de resultados de desarrollo y validación.

## Comprobaciones sin red

Pasaron 591 pruebas de biblioteca, 2 auditorías técnicas ejecutadas por separado y 26 pruebas de Python. La ejecución ordinaria de Rust omitió 34 pruebas marcadas para ejecución explícita. El banco de recuperación de 810 preguntas reunió los 2.466 fragmentos requeridos en la petición, sin cambios de ruta incorrectos. En las 90 reconstrucciones históricas de la revisión 51 frente a la publicada se mantuvieron los datos y la generación. Cambió la instrucción en 87, con una mediana de 1.289 bytes frente a 1.382,5.

En la reproducción de 198 salidas anteriores se mantuvieron las respuestas y los rechazos. De las 33 respuestas recuperadas en las dos comparaciones de hoy, el lector cambió una. En M11 rechazó la versión sin solución de la 44 y mantuvo la solución válida de la publicada. Este control reutiliza texto ya generado y no predice cómo responderá el modelo a las instrucciones nuevas.

| Controles del lector | 0.1.68 | Revisión 51 |
| --- | ---: | ---: |
| Variaciones de campos, cálculos y referencias | 18/24 | 23/24 |
| Segundo grupo de controles | 10/20 | 18/20 |

Un control superado puede ser un rechazo correcto. Los tres desacuerdos restantes corresponden al auxiliar citado por la traza local y omitido por el modelo, una segunda nota ajena junto a la correcta y una regla omitida. Una pista de búsqueda puede señalar una nota incidental. Obligar a citarla sin comprobar su pertinencia también atribuiría requisitos falsos. Por eso se mantiene la revisión de cada hecho y de las citas del modelo antes del cálculo local.

En la preparación de las dos series reservadas, la cobertura de fuentes pasó de 29/30 y 27/30 a 29/30 y 30/30. Se enviaría el contenido de 131 de los 132 archivos requeridos. Se recuperaron tres notas. A13 sigue sin una función auxiliar y se mantiene en el denominador. La comprobación de las series se hizo después de fijar la compilación. Sus resultados no se usaron para cambiarla.

## Piloto con la revisión 51

El [piloto de seis preguntas inéditas](validacion-ingenieria-comparacion-44-68-20261216-piloto.csv) usó la compilación instrumentada `af253c7fd4`. Las seis peticiones llevaban las fuentes requeridas. Los cuerpos coincidieron con los verificados antes del envío.

| Pregunta | Resultado | Primer texto | Guardado |
| --- | --- | ---: | ---: |
| P02 | 503 al pedir un diseño para dos reservas concurrentes | — | — |
| P03 | 503 al convertir unidades | — | — |
| P01 | Corrigió el recargo después del auxiliar y verificó los dos casos | 7.919 ms | 8.205 ms |
| P04 | 503 al preguntar por un límite pendiente | — | — |
| P05 | Sustituyó la lectura destructiva y verificó que la entrada no cambiase | 3.865 ms | 4.027 ms |
| P06 | 503 al comprobar una condición de frontera | — | — |

**La revisión 51 obtuvo 2/6 correctas con citas, 1/6 también en plazo.** Ambas respuestas guardadas citaron las fuentes requeridas antes de que el cliente añadiera sus cálculos. Las dos eran en inglés. No hubo respuesta en las tres preguntas en español. Los errores fueron HTTP 503. Se hizo una pausa tras los dos primeros y se continuó solo con preguntas pendientes.

El protocolo fijó antes del piloto que se reservarían las dos series inéditas si al menos dos peticiones del piloto fallaban con 503 o si al menos la mitad de los primeros textos medidos tardaba cinco segundos o más. Se dieron ambas condiciones. El piloto no acredita una mejora sostenida en línea. El objetivo sigue siendo 24/30 correctas con citas y en plazo en cada serie, en la misma compilación.

El día empezó con [seis intentos anteriores](validacion-ingenieria-0.1.68-20261216.md). Se añadieron 54, sin 429 ni repeticiones de una misma pregunta y variante. En estos 54 se registraron 17 errores 503, dos flujos interrumpidos y 35 respuestas guardadas. Se respetaron el máximo local de 120 por día y seis por minuto. Más tarde se amplió el presupuesto de ese día y se completó la evaluación enlazada al inicio.

## Cómo verificar los registros

El auditor comprueba el orden, la igualdad de las preguntas, el nivel o compilación de control, el estado del flujo, los tiempos y el recuento. La corrección semántica y la relación de cada cita con la afirmación se revisaron por separado.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/audit_engineering.py" docs/validacion-ingenieria-comparacion-44-68-20261216-versiones.csv --compare-revisions
python3 -B "$QA/audit_engineering.py" docs/validacion-ingenieria-comparacion-44-68-20261216-razonamiento.csv --compare-levels
python3 -B -m unittest discover -s "$QA"
python3 -B "$QA/audit_requests.py" --require-complete
```

# Gemini y las respuestas de ingeniería en WhisperBuddy

2026-12-14 · macOS Apple Silicon · Gemini 3.5 Flash-Lite · Longitud estándar

## Qué cambió respecto a la 0.1.50

El [mejor ensayo de la rama 0.1.50](validacion-mac-0.1.50.md), `c20952e` sobre Transfer, logró 21/30 respuestas correctas con citas, 29/30 dentro del plazo y 20/30 en ambas condiciones, incluidas 10/18 de ingeniería. En otra serie inédita de esa rama, Product, fueron 16/30 y 7/18. El resultado depende de las preguntas y del estado del servicio.

En la rama 0.1.67 la primera etapa ya incorporaba las instrucciones de ingeniería anteriores. Al preparar los extractos cortos para el envío, una segunda etapa reemplazaba el mensaje del sistema. Esto descartaba parte del análisis de la operación y la verificación. También se había reducido a bajo el razonamiento en esa ruta. Las [tres evaluaciones anteriores](validacion-gemini-0f0b57b.md) terminaron en 11, 12 y 14 aciertos conjuntos de 30.

La revisión `69062b6` devuelve a `flash_code::prompt` la responsabilidad de distinguir una corrección, una prueba y una medición. La preparación de la respuesta breve conserva ese mensaje y añade el formato y los cálculos locales compatibles. Se retiraron las indicaciones genéricas asociadas a cada fragmento de esa ruta. El modelo recibe la pregunta original, el código numerado y las notas autorizadas como datos. Una prueba examina la instrucción del sistema del JSON final y comprueba que las notas no se conviertan en órdenes.

Para preguntas independientes con fragmentos cortos, la política recuperada reserva el nivel bajo para lecturas directas breves de Git. Las comparaciones y el diseño reciben nivel medio. Las respuestas con esquema de pasajes largos mantienen su presupuesto propio.

## Control sobre diez aciertos históricos

Se eligieron previamente todos los aciertos conjuntos de ingeniería de Transfer en `c20952e`. Las diez preguntas se repitieron con el mismo modelo, orden, entradas y límite de salida. Primero se probó el nivel medio y después el bajo. Son dos bloques consecutivos. La carga del servicio puede cambiar entre ellos. La prueba favorece de partida a la referencia histórica y solo mide retención en ese subconjunto.

| Configuración | Correctas con citas | A tiempo | Ambas | Mediana al primer texto | Mediana al guardado |
|---|---:|---:|---:|---:|---:|
| [Transfer histórico](gemini-0.1.50.csv) | 10 | 10 | 10 | 2.969 ms | 3.332 ms |
| [Control medio](gemini-transfer-medio-69062b6.csv) | 9 | 2 | 2 | 7.411 ms | 7.816 ms |
| [Control bajo](gemini-transfer-bajo-69062b6.csv) | 0 | 6 | 0 | 3.897,5 ms | 4.524 ms |

El nivel medio retuvo B06 y C02 a tiempo. En A05 dos intentos terminaron en HTTP 503. Los otros siete aciertos de contenido llegaron tarde. En bajo, A02 se rechazó por una referencia inválida. Entre los errores de contenido están aplicar el resultado corregido al programa actual, invertir las filas en una prueba que exigía conservar el orden y evaluar mal una unión de bits. Las medianas de latencia solo incluyen las respuestas disponibles. Los fallos permanecen en el denominador.

Los pilotos se construyeron antes de fijar la candidata. Después se aclaró la distinción entre lo observado y lo exigido en consultas de prueba y se unificó la condición del esquema. La comparación de pilotos no es una repetición del binario definitivo.

## Serie inédita Nexo

Las [30 preguntas](../src-tauri/tests/fixtures/technical-qa/nexo/) y sus respuestas esperadas se fijaron en `837ee11` antes de la ejecución. Los tres repositorios y las notas son ficticios. El cliente firmado de pruebas usó la orden real `wb_ask` con una biblioteca aislada. El reloj exterior va desde la invocación nativa hasta la lectura del resultado guardado. Excluye la interacción anterior en la interfaz, el reconocimiento de voz y el tiempo de indexación inicial.

La [tabla de resultados](gemini-nexo-69062b6.csv) permite revisar pregunta, referencias, evaluación y tiempos por identificador. Se comprueban identidad de la pregunta, números de cita, pasaje, intervalo de líneas, persistencia y ambos relojes. Un revisor evaluó cada respuesta contra los hechos y ejemplos exigidos. Un fallo del servicio, una afirmación sin respaldo o una respuesta incompleta cuentan como fallo. Una respuesta correcta se acepta en plazo únicamente si los dos relojes quedan por debajo de 5.000 ms.

| Grupo | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|
| Total | 24/30 | 10/30 | 8/30 |
| Soluciones de ingeniería | 13/18 | 3/18 | 2/18 |
| Ejecución de código | 5/6 | 4/6 | 3/6 |
| Comparaciones con notas | 6/6 | 3/6 | 3/6 |
| Español | 12/15 | 5/15 | 5/15 |
| Inglés | 12/15 | 5/15 | 3/15 |

**El 80 % solo se alcanzó en exactitud con citas para el conjunto de esta serie.** No se alcanzó en ingeniería ni al exigir el plazo. La diferencia frente a otras series es descriptiva porque cambian los problemas y la carga del servicio. El control de publicación sigue cerrado.

### Dónde se perdió el tiempo

Entre los 28 resultados guardados, la preparación completa tardó una mediana de 25 ms, incluida la recuperación local de 20,5 ms. Desde el envío hasta las primeras cabeceras pasaron 6.298 ms de mediana, incluida la red. El primer texto llegó a los 6.315 ms desde el inicio. La mediana del tiempo restante hasta comprobar el guardado fue de 514 ms. El guardado y su lectura tras finalizar la respuesta ocuparon 7 ms de mediana. Se trata de medianas independientes.

En 16 respuestas el primer texto ya llegó tarde. Al descontar de cada caso la preparación y el guardado completos, solo ocho respuestas correctas seguirían pasando el plazo. Aun dando por acabada la respuesta en el primer texto, pasarían nueve correctas. El tiempo hasta el primer texto incluye red, espera y trabajo del proveedor. La medición no permite atribuirlo todo al razonamiento.

### Seis fallos de contenido o disponibilidad

- T03 y V07 terminaron con HTTP 503. Se contabilizan incluso sin respuesta.
- U04 dio cuatro al sumar uno, uno, cero y uno.
- U06 describió la métrica correctamente pero afirmó que no se habían ingerido datos. Los fragmentos solo indican que faltan observaciones para calcularla.
- V09 explicó el porcentaje sin aclarar que el código devuelve un recuento. Tampoco precisó qué instante se compara con las fechas.
- V10 devolvió cero donde la regla pedía un valor nulo. La recuperación inicial encontró la nota y la selección posterior la descartó.

## Cambios posteriores a Nexo

Se dio prioridad a las declaraciones de funciones que el usuario nombra sin comillas frente a las coincidencias de vocabulario. Se mantienen por delante las rutas explícitas. El clasificador distingue una petición de mostrar una solución nueva de una consulta sobre una implementación existente. Las mediciones piden describir la salida exacta de la función, distinguir observaciones ausentes de registros inexistentes y especificar qué fecha se filtra. Los resultados de Nexo se conservan sin modificación.

Antes de comprobar los cambios se fijó un [control complementario de seis problemas de ingeniería](gemini-control-ingenieria-2026-12-14.json) en `7725200`. La [ejecución de `c1d89ee`](gemini-control-c1d89ee.csv) dio 5/6 correctas con citas, 2/6 en plazo y 2/6 conjuntas. La mediana de guardado fue de 7.511 ms. Es una muestra de diagnóstico separada.

Y01 se trató como una corrección de código. La persona preguntaba cómo medir horas de trabajo, y el modelo propuso devolver cero cuando no hubiera registros. En el generador del mensaje, reconocer que se pedía medir a partir de registros dependía de que se hubiera recuperado también una nota. En `7e489c6` los indicadores o las fuentes de observaciones mencionadas en la pregunta permiten solicitar una medición aunque falte la nota. Un cálculo a partir de valores dados sigue sin exigir un intervalo de observación. En local, el clasificador final distinguió tres mediciones, dos cambios y una prueba en los seis casos. No se repitieron con el proveedor.

## Verificación local y límites

| Comprobación del mensaje final | `69062b6` | `7e489c6` |
|---|---:|---:|
| Preguntas con todas las referencias mínimas | 727/750 | 728/750 |
| Pasajes mínimos presentes | 2.310/2.346 | 2.311/2.346 |
| Tipo de respuesta esperado | 749/750 | 750/750 |
| Pasajes mínimos de Nexo | 59/60 | 60/60 |

Comparados los identificadores y cada pasaje requerido, la nueva clasificación recuperó T06 y la nueva selección recuperó la nota de V10. No se perdió ningún pasaje requerido ni clasificación acertada en esas 25 series. Sigue faltando al menos un pasaje en 22 preguntas. La comparación local no acredita que el modelo conserve sus respuestas anteriores.

Las pruebas generales pasaron con 546 casos de Rust y 199 de interfaz. Se omitieron 32 y uno respectivamente. Cuatro comprobaciones técnicas omitidas por defecto se ejecutaron después y pasaron. También se verificó la compilación de la aplicación sin el ejecutable de prueba.

### Cómo comprobar los resultados

Desde la raíz del proyecto, el primer comando valida los datos sintéticos. El segundo comprueba los resultados y devuelve código 1 porque no se cumple la condición de publicación. Para repetir sin red la inspección de las fuentes de cada serie, sigue la [guía de medición](validacion-gemini-0f0b57b.md).

```sh
fixtures=src-tauri/tests/fixtures/technical-qa
python3 -B "$fixtures/prepare.py" --check
python3 -B "$fixtures/compare.py" --require-sustained docs/gemini-nexo-69062b6.csv
```

El conjunto de esta evaluación consumió 57 intentos de red para 56 preguntas, incluidas las repeticiones. Hubo cuatro HTTP 503 y ningún 429. El máximo observado fue de siete intentos en 61 segundos. Partiendo de la [estimación anterior](validacion-gemini-0f0b57b.md), quedarían aproximadamente 52 de 500 solicitudes diarias si no hubo otro consumo. Se preservó esa reserva. Se necesitan al menos 60 solicitudes para dos series inéditas de 30, además de margen para reintentos. La publicación exige 24/30 aciertos conjuntos y 15/18 de ingeniería en cada serie, misma configuración, medición desde la interfaz y revisión independiente.

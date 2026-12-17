# WhisperBuddy · Las mismas preguntas en las revisiones 44, 57 y 58

2026-12-16 · Comparación local de Gemini 3.5 Flash Lite. La 58 es una revisión interna sobre la 0.1.68. No hubo solicitudes al proveedor ni cambios en la aplicación instalada.

**La 44 conserva el mejor resultado de una serie histórica.** Su 21/30 y el 16/30 de la última 57 proceden de preguntas y configuraciones diferentes. Esa diferencia de cinco puntos no mide el efecto de cambiar de revisión.

[Petición y lectura por pregunta](ingenieria-44-57-pares-20261216.csv) · [Mediciones de la 44](validacion-ingenieria-revision-44.md) · [Mediciones de la 57](ingenieria-57-20261216.md)

## Qué recibió Gemini

| Serie original | Revisión y modo | Razonamiento | Límite de salida | Correctas con citas | También guardadas en menos de 5 s |
| --- | --- | --- | ---: | ---: | ---: |
| Uno | 44 Estándar | MEDIUM | 2.560 | 25/30 | 21/30 |
| Ember | 57 Breve, primera compilación general | LOW | 640 | 15/30 | 9/30 |
| Polar | 57 Breve, segunda compilación general | LOW | 640 | 17/30 | 16/30 |

Se reconstruyeron los 90 cuerpos originales con las respectivas compilaciones. **90/90 coincidieron íntegramente** al comparar los objetos JSON, incluidos los ajustes de generación, los textos de las partes y las instrucciones. Después, cada revisión procesó las mismas 90 preguntas en ambos modos. Usamos el código del proveedor, la pregunta exacta y los pasajes que llegaron al modelo. Esto aísla la construcción de la petición de la recuperación inicial.

La 44 corresponde a `bc65954`. La referencia 57 es la de Polar, sobre `0390905`. El ajuste de lectura posterior a Polar produce los mismos 180 cuerpos en ambos modos. Se mantuvo la compilación original de Ember para contrastar sus capturas. De haber utilizado la de Polar para todo, se habrían confundido dos estados de código con la misma etiqueta.

| Diferencia en las mismas 90 preguntas | 44 Estándar y 57 Estándar | 44 Estándar y 57 Breve | 57 Breve y 58 Breve |
| --- | ---: | ---: | ---: |
| Pregunta, modelo, pasajes, archivos, líneas, numeración u orden | 0 | 0 | 0 |
| Configuración de generación | 0 | 90 | 0 |
| Instrucción del sistema | 90 | 90 | 87 |
| Clasificación de la tarea | 7 | 7 | 1 |
| Guía de selección de referencias | 6 | 6 | 1 |
| Cálculos locales adjuntos | 7 | 7 | 1 |
| Algún cambio en el contenido de usuario | 13 | 13 | 2 |

En Estándar, 77/90 peticiones de la 44 y la 57 solo difieren en las instrucciones. La mediana del cuerpo JSON compacto en UTF-8 fue de 2.312 y 2.313 bytes. La comparación histórica cambia además a un modo con un cuarto del límite de salida. El límite no equivale a los tokens que usó el modelo. Estas cifras no demuestran una causa de latencia. En Breve la 44 no activaba el lector compacto en estas preguntas. La 57 y la 58 sí lo activan en las 90.

## Qué se recuperó y qué se mantuvo

- **Citas y propósito.** La 44 vinculaba explícitamente Git con el comportamiento observado y las notas con el requisito. La 58 vuelve a separarlos desde la instrucción inicial. Distingue las unidades del dato, los recuentos y los totales con signo. La propuesta y su verificación quedan separadas de lo documentado.
- **Funciones auxiliares.** La 44 dejaba explicar la expresión actual cuando ya se conocían los valores. La 58 delega en el cliente los cálculos completos y comprobados de la función y su auxiliar. Se pide al modelo que explique los argumentos transformados y derive la corrección. La indicación de que el cliente muestra los resultados pasa de 27 a 34 preguntas. Se sigue pidiendo el cálculo cuando la cadena está incompleta.
- **Qué entregar.** Mantuvimos el enrutamiento de la 57 que permite discutir arquitectura en prosa. La 58 reconoce el diseño de una solución concurrente y pide la condición y la actualización atómicas, el resultado de cada competidor y el estado compartido final. Una prueba que excluye implementar un cambio ya no requiere un parche. Se conservan las peticiones explícitas de código.
- **Lectura.** Se recupera una forma de prosa que la 44 admitía y la 57 rechazaba. Solo se convierte a campos si las llamadas, la expresión propuesta, los resultados y las referencias se pueden validar. También se comprueban resultados de texto con espacios, el estado de la lista al leer un índice tras invertirla y las supuestas reparaciones que solo repiten una expresión verificada. No se ejecuta código de las respuestas.

## Reproducción de respuestas guardadas

Las 90 entradas contienen 81 textos y 9 intentos sin texto. Cada lector recibió exactamente el mismo texto original por pregunta. Se respetaron las etiquetas históricas incluso cuando un lector posterior pudo mostrar información adicional.

| Lector en Estándar | Textos históricamente correctos que acepta | Otros textos que deja pasar | Sin texto |
| --- | ---: | ---: | ---: |
| 44 | 55/57 | 13/24 | 9 |
| 57 | 57/57 | 15/24 | 9 |
| 58 | 57/57 | 10/24 | 9 |

La 58 bloquea tres supuestas correcciones sin cambio de operación, una implementación entregada donde solo se pedían pruebas y una transformación de texto que perdía espacios. **Ningún rechazo suma un acierto.** Los diez textos restantes incluyen una respuesta que la 44 no llegó a guardar por el orden de sus campos y otra cuya mutación ahora se muestra localmente. Otros aún requieren revisar contenido, precisión decimal, atribución de afirmaciones y pruebas de concurrencia. No se recalificaron como éxitos.

La segunda comprobación usa un histórico mayor que incluye los tres bancos anteriores. Contiene 363 registros de 316 preguntas distintas, con variantes y controles. Entre las 183 respuestas originales etiquetadas como correctas, excluidos cinco controles añadidos, ambos lectores aceptaban 126, solo la 44 aceptaba una y solo la 57 aceptaba quince. **La 58 acepta las 142 de la unión** en Estándar y en Breve. Las 141 que aceptaba la 57 conservan exactamente el mismo texto de salida. De las 41 restantes, 39 no cumplen la estructura requerida y dos tienen citas ambiguas o incrustadas. Ninguna pasaba en los dos lectores de referencia en Estándar. Se mantuvieron los controles de integridad de las citas. Otras 327 reproducciones sintéticas conservaron su salida exacta.

## Cómo comprobar los pares

El CSV incluye huellas SHA-256 de los cuerpos, las preguntas y los pasajes. Los sufijos `s` y `b` denotan Estándar y Breve. `Bb` identifica solo la captura de Ember. `accepted` significa que el lector compacto mostró el texto, `plain` que esa ruta no usó dicho lector y `no_text` que no hubo salida que reproducir. Las únicas notas de calidad y plazo pertenecen a la captura original. No se incluyen pasajes ni respuestas en el CSV.

El [comparador](../src-tauri/tests/fixtures/technical-qa/paired_requests.py) recibe dos archivos JSONL privados de pruebas sintéticas con un objeto por petición, con campos `model` y `body`. Empareja por el texto final, rechaza duplicados, diferencias de modelo, entradas ausentes y cambios en las fuentes. Solo separa cálculos derivados y guía. Para comparar modos con distinta configuración exige la opción explícita.

```sh
python3 src-tauri/tests/fixtures/technical-qa/paired_requests.py 44s.jsonl 57s.jsonl
python3 src-tauri/tests/fixtures/technical-qa/paired_requests.py 57s.jsonl 57b.jsonl --configurations
python3 src-tauri/tests/fixtures/technical-qa/paired_requests.py 57b.jsonl 58b.jsonl
```

Pasaron 611 pruebas de Rust, las tres pruebas técnicas adicionales de intención, verificación y regresión y 30 pruebas de Python. La auditoría de 810 casos conservó las 2.466 referencias hasta la petición final y no detectó errores de clasificación. La suite general marcó 34 pruebas como omitidas, incluidas las tres que se ejecutaron después de forma independiente. El control de recuperación y el del lector cubren etapas diferentes.

## Siguiente medición

La [revisión 59](ingenieria-59-lectura-20261216.md) sustituye a la 58 como candidata del piloto tras la segunda validación local. Se conserva debajo el diseño previsto para la 58.

Una vez renovada y verificada la cuota, el piloto usará las mismas doce preguntas nuevas y fuentes en 44 Estándar, 57 Estándar, 57 Breve y 58 Breve. El orden de las cuatro configuraciones rota por pregunta. Se registran todos los fallos, incluidos errores de servicio. Se califica la respuesta guardada y sus citas sin ver la latencia. La comparación entre modos incluye sus diferencias de instrucciones además del presupuesto de generación.

La candidata debe alcanzar al menos 10/12 aciertos conjuntos y no quedar por debajo de las referencias. La confirmación requiere dos series independientes de preguntas inéditas con el mismo binario y configuración, cada una con al menos 24/30 correctas, citadas y guardadas en menos de 5.000 ms desde el clic. El piloto no forma parte de esas series.

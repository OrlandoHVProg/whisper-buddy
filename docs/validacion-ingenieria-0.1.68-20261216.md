# WhisperBuddy 0.1.68 · Piloto de ingeniería del 2026-12-16

**El piloto obtuvo 0/6 con la rúbrica original y 1/6 al revisar qué pedía la pregunta.** Las seis peticiones recibieron HTTP 200 y se guardaron. En cinco, el primer texto ya tardó más de cinco segundos. Por este motivo se aplazaron las dos series de 30. El objetivo sigue siendo 24/30 en cada una con el mismo ejecutable.

Se probó el código de [0.1.68](validacion-mac-0.1.68.md) en una compilación instrumentada de `0390905`, con perfil de entrevista, Gemini 3.5 Flash-Lite, respuesta estándar e instrucción base. Se conservó `MEDIUM`. Dos revisiones adversariales previas con Claude Opus 5.5 en esfuerzo alto examinaron primero el producto y después el proceso de evaluación. Solo se usaron materiales públicos y sintéticos.

En la [prueba posterior frente a la revisión 44](validacion-ingenieria-comparacion-44-68-20261216.md) se compararon las mismas preguntas en dos versiones, se aisló el efecto del nivel de razonamiento y se probó la revisión local 51.

## Qué ocurrió en cada intento

[Registro de tiempos, citas y tokens en orden de envío](validacion-ingenieria-0.1.68-20261216.csv)

| Caso | Primer texto | Guardado | Revisión de la respuesta visible |
| --- | ---: | ---: | --- |
| P02 | 8.748 ms | 9.108 ms | Conversión correcta a horas. El cálculo local completó los dos valores actuales. |
| P03 | 6.273 ms | 6.940 ms | Identificó la mutación, invirtió una copia y comprobó el original. |
| P01 | 5.341 ms | 5.379 ms | Siguió el argumento transformado y aplicó el recargo después del auxiliar. |
| P04 | 8.233 ms | 9.243 ms | Propuso una inserción en memoria que deja la carrera entre terminales. Faltó probar dos solicitudes simultáneas. |
| P05 | 2.433 ms | 2.467 ms | Calculó 32 e identificó el máximo pendiente. La rúbrica pedía también aclarar qué hacer si se supera. |
| P06 | 8.673 ms | 10.347 ms | Calculó los tres límites y corrigió la igualdad. Se revisó con el tiempo ya conocido. |

Gemini citó en bruto las 13 fuentes requeridas. Se comprobaron los fragmentos y el sentido de las afirmaciones por separado. La respuesta de P02 necesitó resultados de la app. La traza de P01 confirmó datos que ya estaban en la salida. El resultado describe lo que vio la persona en la app.

En la primera hoja aleatoria se revisaron sin tiempos cinco respuestas completas, de las que tres superaron la rúbrica. La hoja se creó tres segundos antes del último guardado. Se conservaron los dos registros y se examinó P06 por separado. **4/6 correctas con citas es un recuento descriptivo con una revisión posterior**. El resultado conjunto es 0/6 en ambos recuentos. La única respuesta rápida, P05, identifica el dato que la pregunta pide de forma explícita. Se conserva la puntuación original junto con el análisis posterior.

Se comprobó que el evaluador actualizado bloquea la lectura durante la ejecución, ante un envío pendiente y con un registro incompleto. Tras cerrar el ensayo reprodujo las seis respuestas guardadas y sus citas.

## Dónde transcurrió el tiempo

La recuperación local tardó entre 9 y 18 ms. El envío HTTP empezó entre los 24 y los 96 ms del reloj nativo. Las cabeceras y el primer texto coincidieron con la resolución registrada. La mediana hasta el primer texto fue 7,253 s. La del guardado confirmado desde el clic fue 8,024 s. Los relojes tienen orígenes distintos. El tiempo de guardado incluye releer el historial y comprobar el texto. Se utilizó el formulario React instrumentado, sin voz ni transcripción.

Los cinco casos tardíos registraron entre 1.418 y 1.936 tokens de razonamiento y entre 90 y 132 de salida. El caso rápido registró 702 y 72. Estos seis datos no separan el tiempo de cálculo, la red y la espera en el servicio. En [el ensayo emparejado anterior](validacion-ingenieria-revision-48.md), bajar el razonamiento dejó el mismo 3/12 conjunto y perdió precisión. Se descartó cambiarlo globalmente.

Se hicieron seis llamadas sin reintentos, espaciadas al menos 11 s entre inicios. El criterio previo suspende las series con dos errores 503 o si al menos la mitad de los primeros textos medidos llega a los cinco segundos o después. Se cumplió el segundo supuesto.

## Auditoría de la puntuación y los tiempos

Volví a calcular la condición conjunta de los 96 intentos a partir de las respuestas y las marcas de tiempo originales. Los 96 coinciden con sus registros. La evaluación de contenido se revisó en el piloto, sin recalificar todos los enunciados históricos. El CSV conserva el criterio fijado antes del ensayo.

**P05 tenía una exigencia de más.** La pregunta pedía el valor de la función, el máximo aprobado y qué requisito faltaba aclarar. La respuesta dio 32, citó el intervalo y dejó el máximo pendiente. La conducta al rebasarlo era información adicional. Con el alcance literal de las preguntas, 5/6 respuestas fueron correctas con citas y una se guardó a tiempo, en 2.467 ms. Es una revisión posterior con los tiempos conocidos.

**P04 reveló un problema en la petición.** Se solicitaba un diseño de concurrencia y una prueba de carrera sin entradas concretas. Se envió el formato de transformación de ejemplos, con pares de entrada y resultado en los campos de comportamiento actual y verificación. Gemini inventó dos ejemplos secuenciales. No acreditó que dos terminales pudieran compartir una reserva atómica. La respuesta falla por contenido incluso si se elimina el plazo. No se ha aislado cuánto influyó la instrucción.

Para comparar los tiempos de respuesta útil apliqué el mismo filtro a los tres registros. Las medianas de esta tabla usan solo textos guardados que pasaron el lector. Los totales de aciertos cuentan todos los intentos, incluidos los errores. En la 44 quedaron fuera de las medianas un error HTTP y dos mensajes de diagnóstico que la interfaz antigua sí guardó.

| Ensayo | Textos aceptados | Primer texto | Guardado desde el clic | Correctas con citas en plazo según el criterio original |
| --- | ---: | ---: | ---: | ---: |
| Revisión 44 | 27/30 | 3,360 s | 3,784 s | 21/30 |
| Revisión 49 | 42/60 | 7,661 s | 7,879 s | 5/60 |
| 0.1.68, piloto | 6/6 | 7,253 s | 8,024 s | 0/6 |

Las tres usaron el mismo modelo, razonamiento medio y un máximo de 2.560 tokens. Las medianas de búsqueda fueron 13, 12 y 15 ms. Releer el historial añadió 4 ms de mediana en los tres grupos. Retirar esa comprobación no cambia ningún acierto. La revisión 44 fue más rápida en su ensayo. Las series se ejecutaron con preguntas y horarios distintos. La comparación emparejada de instrucciones de la 44 frente a la 48 se hizo solo sin red. No se ha medido una ventaja causal de volver a la 44.

## Revisiones anteriores y peticiones reales

[La revisión 44](validacion-ingenieria-revision-44.md) obtuvo 21/30 en plazo con citas. [La 49](validacion-ingenieria-revision-48.md) obtuvo 5/60 y en 29 de los 31 aciertos tardíos el primer texto ya llegó fuera de plazo. Eran preguntas y condiciones de servicio diferentes. El [20/30 de Transfer](comparacion-gemini-0.1.50-0.1.52-0.1.67.md) incluía tareas de otro tipo y corresponde a otra compilación.

Al comparar las mismas 177 salidas con la revisión 44, 166 quedaron idénticas. El lector admitió diez antes rechazadas (uno-U29, tres-D27, tres-D06, c1-C04, b3-C07, c3-C07, c3-C10, alpha48-A20, beta48-B13 y beta48-B06). Cambió la traza de beta48-B17. Frente a la 49 solo cambió esa traza. Se mantuvieron las 169 aceptaciones, sin pérdidas. La traza permite distinguir los 16 que devuelve la función de los 24 requeridos.

En las 15 salidas del [piloto del 15 de diciembre](comparacion-instrucciones-gemini-0.1.67.md) se reprodujeron ocho sin cambios, dos recuperaciones, cuatro trazas y un rechazo por contradicción matemática (21 frente a 18). Al reconstruir las 15 peticiones base, 13 coincidieron. K11 y K14 incorporaron resultados calculados del llamador y el auxiliar. K11 también activó instrucciones de formato por campos. La configuración de generación no cambió. Leer una respuesta anterior no mide cómo habría contestado Gemini a estas peticiones.

## Pruebas independientes del lector

Se ensayaron cinco cambios por separado con los mismos datos, sin llamar al modelo. El prototipo conservado en el laboratorio ordena de forma estable los campos antes de agrupar ejemplos, comprueba la cobertura de listas numéricas explícitas y contrasta la nota citada con la política seleccionada cuando es única.

| Prueba del lector | 0.1.68 | Cinco cambios | Prototipo conservado |
| --- | ---: | ---: | ---: |
| Decisiones correctas en desarrollo | 18/24 | 24/24 | 22/24 |
| Decisiones correctas en un segundo grupo | 10/20 | 16/20 | 17/20 |
| Respuestas válidas rechazadas en el segundo grupo | 3 | 2 | 0 |
| Respuestas inválidas aceptadas en el segundo grupo | 7 | 2 | 3 |

Se retiró la comprobación general de cifras dentro de la propuesta porque rechazaba dos explicaciones válidas del resultado anterior o de un contraejemplo. Exigir siempre que Gemini cite el auxiliar rompía una prueba donde la app demuestra y cita esa operación por su cuenta. Las referencias generadas y las locales deben contabilizarse por separado.

En el segundo grupo todavía pasaron una regla acompañada de una cita ajena, una cifra contradictoria dentro del cambio y una omisión de la regla. Los veinte casos son variaciones de lectura sintéticas, no veinte problemas independientes enviados a Gemini. El prototipo reprodujo sin cambios las 192 salidas anteriores y los seis textos guardados del piloto. Pasaron 589 pruebas de biblioteca, 34 estaban marcadas para omitir y la reproducción se ejecutó por separado. El prototipo permanece fuera de la aplicación instalada y de la distribución.

## Series reservadas

Se sellaron dos grupos independientes con 15 preguntas en cada idioma por grupo, fuentes, rúbricas y orden fijos. Sin red, el primero reunió toda la evidencia en 29/30 preguntas y el segundo en 27/30. Faltó una función auxiliar en A13 y una nota en B03, B08 y B15. En total llegaron 128 de las 132 fuentes exigidas. Las cuatro preguntas se conservan. No se usaron para ajustar el lector.

Antes de iniciar estas series se requiere otro piloto independiente que supere el control de servicio, volver a verificar los cuerpos y fijar una sola compilación. Ninguna de las 60 preguntas se ha enviado a Gemini.

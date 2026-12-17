# WhisperBuddy · Verificación y comparación de respuestas de ingeniería

2026-12-16 · Base `0390905`. Sigue publicada la 0.1.68. La revisión interna 56 se probó con Gemini 3.5 Flash Lite. La 57 incorporó una corrección que después se [probó con Gemini](ingenieria-57-20261216.md). El resto de este informe describe la verificación anterior a esa prueba.

**Resultado**. Se corrigieron cuatro aceptaciones erróneas reproducibles sin perder los 71 aciertos revisados. La quinta respuesta era correcta al volver a procesarla. En las tres preguntas comparables en vivo, la 56 Breve ganó un acierto con citas frente a la 52 Breve. Empataron a uno en menos de cinco segundos. Tres errores HTTP 503 en ocho intentos impidieron completar la comparación. No se demostró superioridad ni se alcanzó el objetivo sostenido.

## Qué ocurrió con los cinco casos

El [informe de la 55](ingenieria-consolidacion-20261216.md) cruzaba la calificación de la vista antigua con la aceptación de una nueva lectura. Se separaron el texto original del modelo, lo que vio el primer evaluador y lo que produce el lector actual. Opus 5.5 revisó el diagnóstico y después el cambio, con esfuerzo alto. Se conservan las calificaciones históricas, incluidos los desacuerdos.

| Caso | Qué se pudo comprobar | Resultado al repetir |
| --- | --- | --- |
| U27 | La regla pide un recuento y el cálculo original es escalar. La propuesta devuelve un par. | Se rechaza el cambio de tipo. Se admite el resto numérico. |
| A30 | Cambiar mayúsculas por minúsculas conserva los espacios de los extremos. | Se rechaza la salida que los pierde. Se preserva el cambio de regla posterior. |
| A10 | La expresión original usa 1.000 dividido por sucesos por minuto. Afirmar que eso da segundos es falso, aunque el cambio propuesto a 60.000 sea correcto. | Se rechaza la explicación falsa. Se admite la conversión correcta sin atribuir otra unidad a la expresión original. |
| B12 | La prueba del diseño propuesto termina por encima del límite que la propia respuesta declara. | Se rechaza la contradicción explícita. Se admite la descripción del fallo original y un control final coherente. |
| U29 | La evaluación antigua vio un aviso de respuesta incompleta. La solución original conserva el auxiliar y descuenta dos por unidad en el llamador. El lector actual muestra 22 y −2 antes, 18 y 0 después. | Se conserva el acierto recuperado. Sin crédito retroactivo. |

## Alcance y controles

- La [evaluación de expresiones](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic.rs) añade a la petición resultados comprobables de operaciones simples sobre cadenas ASCII. Conserva espacios y capitalización. Omite operaciones y escapes desconocidos. No ejecuta código de las fuentes ni de las respuestas.
- Los [contratos](../src-tauri/src/whisperbuddy/providers/code_answer/contracts.rs) requieren una regla vinculada para las unidades y el tipo de retorno. La [comprobación de concurrencia](../src-tauri/src/whisperbuddy/providers/flash_code/discussion.rs) compara variables y relaciones explícitas. Ninguno de estos controles acredita una solución arbitraria.
- La revisión adversarial motivó controles para pasos intermedios, unidades condicionadas a otros supuestos, cantidades de entrada que admiten varias salidas y estados anteriores al arreglo. Se recuperaron los recordatorios sobre límites y efectos secundarios. Las [pruebas públicas](../src-tauri/src/whisperbuddy/providers/tests.rs) usan otras funciones. El código de producto no consulta el banco ni la solución de referencia.
- Se reconstruyeron 268 entradas de 233 preguntas en las dos longitudes. Frente a la 55 solo cambiaron las cuatro decisiones señaladas. Los 71 aciertos históricos siguen pasando en cada modo. Las cinco variantes válidas también pasaron en ambos. En otros 327 controles cambió una decisión, el rechazo de U27. Los cuatro desacuerdos históricos adicionales siguen separados. Rechazar una respuesta falsa evita mostrarla, pero no genera una solución correcta.
- Se mantuvieron la selección común de formato, la autorización de fuentes, el cálculo de auxiliares, la separación de resultados actuales y propuestos y la distinción entre cambios, pruebas, medición y diseño. Las comprobaciones locales se repiten con los [comandos del informe anterior](ingenieria-consolidacion-20261216.md).

## Prueba de producto

[Registro de los ocho intentos](ingenieria-verificacion-20261216.csv). Cada pregunta tenía fuentes sintéticas de repositorio y notas, con referencias obligatorias. Se fijaron doce preguntas nuevas, seis por idioma. Se rotaron los seis órdenes de las tres configuraciones dos veces. Las 36 peticiones en seco incluyeron los archivos exigidos. Cada petición enviada coincidió con su ensayo en seco. Se desactivaron los reintentos para igualar el coste. La medición empezó en el clic y terminó al releer la respuesta guardada, con el texto, la pregunta y la vigencia de las fuentes comprobados. El límite es estrictamente inferior a 5.000 ms.

Se evaluaron las respuestas visibles sin tiempos ni identificadores de variante. Dos revisores coincidieron en los ocho veredictos de contenido. En dos fallos hubo diferencia al valorar si las referencias, aunque presentes, apoyaban la conclusión. Se aplicó la lectura estricta en ambos. Se excluyeron los marcadores dentro de código y se contrastaron los enlaces con los pasajes originales. No hubo rechazos del verificador en los cinco textos recibidos.

| Configuración | Enviadas de 12 | Sin enviar | HTTP 503 | Correctas con citas | También en plazo |
| --- | ---: | ---: | ---: | ---: | ---: |
| 52 Breve | 3 | 9 | 1 | 1 | 1 |
| 56 Breve | 3 | 9 | 0 | 2 | 1 |
| 56 Estándar | 2 | 10 | 2 | 0 | 0 |

El piloto de tres configuraciones se cerró en el cuarto intento. Ambas peticiones de Estándar recibieron HTTP 503. Tras detener el consumo y analizar el historial, se hizo una comprobación adicional de servicio con dos parejas pendientes de Breve, conservando el orden, la configuración, los primeros resultados y los fallos. El tercer 503 cerró esa comprobación. El CSV distingue las dos fases. **No se extrapolan las tres parejas ni se consideran aprobadas las preguntas sin enviar.** No se abrieron las series de confirmación.

| Caso | Diferencia observada |
| --- | --- |
| L04 · llamador y auxiliar | La 52 conservó la fórmula equivocada en 1.182 ms. La 56 Breve corrigió la entrada del auxiliar para obtener 21 y 56. El primer texto llegó en 7.312 ms y el guardado en 8.435 ms. |
| L07 · límite inclusivo | Ambas Breve acertaron los tres ejemplos. Se guardaron en 2.461 y 3.004 ms, respectivamente. |
| L12 · plan de pruebas | La 52 recibió un 503. La 56 Breve validó una proporción como si satisficiera la regla de porcentaje. Primer texto en 866 ms, 474 tokens de respuesta y guardado en 8.156 ms. |

Los tres 503 llegaron por HTTP antes de recibir texto. Los mensajes de Google indicaron alta demanda, sin espera sugerida. No hubo 429. El inicio de las peticiones tardó entre 47 y 55 ms. Los fallos del servicio, la espera inicial y la extensión de una respuesta requieren análisis separados. La [guía de Google sobre errores del servicio](https://ai.google.dev/gemini-api/docs/troubleshooting) recomienda espaciar los intentos ante indisponibilidad. No se volvió a enviar ninguna solicitud.

En las 400 peticiones del día anteriores al piloto, MEDIUM con tope de 2.560 registró 30 errores 503 y 18 guardados en plazo sobre 151. LOW con 640 registró 16 errores 503 y 124 guardados en plazo sobre 224. Las otras 25 emplearon otras combinaciones. Cambiaron la hora, las preguntas y la versión. Estas cifras miden disponibilidad y tiempo, no precisión ni causalidad.

## Corrección posterior y límites

La petición L12 pedía pruebas sin cambiar código. El generador omitía las comprobaciones de unidades de la política cuando se pedían solo pruebas. La [revisión 57](../src-tauri/src/whisperbuddy/providers/flash_code.rs) comparte esas comprobaciones y pide un caso por línea, separando la salida actual de la aserción exigida. Se admite código de prueba cuando se solicita. Una prueba de caracterización puede registrar el valor defectuoso para reproducirlo. Un filtro que rechace la cifra sin considerar la intención descartaría también ese uso válido. Volver a pasar el texto erróneo de L12 por el lector todavía lo admite. La mejora de la generación queda por medir.

La 57 conserva el resultado del lector de la 56 en las 268 entradas por modo, las cinco variantes válidas y los 327 controles. Se verificaron 603 pruebas activas de Rust, tres pruebas técnicas adicionales y 27 pruebas de Python. La auditoría de 810 peticiones recuperó, seleccionó y envió las 2.466 referencias requeridas. Quedan 17 pistas de política y cinco de propuesta fuera de la referencia esperada. No se consideran evidencia de acierto.

La mejor serie individual anterior sigue siendo [21/30 de la revisión 44](validacion-ingenieria-revision-44.md). La meta exige dos series consecutivas de 24/30 o más con el mismo binario y configuración. Antes de abrirlas se exige un piloto inédito de 10/12 o más, igualar o superar la referencia y comprobar disponibilidad. No se reutiliza el banco interrumpido.

Identificadores SHA-256 abreviados del ensayo aislado. Ejecutable 52 `d26996707777b901`, ejecutable 56 `f20ea576765b70c0`, banco `344299a49535b524`. Los ejecutables de prueba incluyen instrumentación y no se distribuyen.

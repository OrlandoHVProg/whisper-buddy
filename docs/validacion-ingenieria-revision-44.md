# WhisperBuddy · Ingeniería con Gemini 3.5 Flash-Lite a partir de la revisión 44

## Evaluación del 2026-12-15

La meta se fijó antes de abrir las series. La misma compilación tiene que obtener **24 de 30** en cada una de dos series inéditas consecutivas. Cada acierto requiere simultáneamente una respuesta correcta, citas que respalden cada hecho relevante y guardado confirmado en **menos de 5.000 ms**. Un error de red, un rechazo, una respuesta tardía o una solución parcial cuentan como fallo. No hay reintentos ni sustitución de casos.

[Resultados por pregunta](validacion-ingenieria-revision-44.csv) · [Evaluación anterior, con series mixtas](validacion-ingenieria-revision-43.md)

## Resultados

| Serie | Revisión | Evidencia completa enviada | Correctas con citas | También en plazo | Mediana | P90 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| uno | 44 | 30/30 | 25/30 | 21/30 | 3.946 ms | 5.413 ms |
| tres | 45 | 30/30 | 19/30 | 18/30 | 3.670 ms | 4.458 ms |
| cinco | 46 | 30/30 | 19/30 | 14/30 | 4.156 ms | 7.400 ms |
| seis | 46 | 30/30 | 22/30 | 12/30 | 4.708 ms | 7.905 ms |

**No se alcanzó el 80 % sostenido.** La revisión 44 consiguió el mejor resultado conjunto de estas cuatro series, 21/30. La 46 terminó con 26/60 (43,3 %). Ambas series de la 46 quedaron por debajo del objetivo solo por disponibilidad y plazo, antes de calificar su contenido. No hay base para anunciar una mejora sostenida ni para promocionar una candidata.

Los nombres de las series conservan los identificadores del ensayo. Los huecos en la numeración corresponden a bancos reservados cuyo nombre cambió antes de su primer uso. Se evaluaron 120 preguntas inéditas en las cuatro series y otras 12 de desarrollo con ambas versiones. Fueron 144 intentos, todos con el mismo modelo. El registro no contiene preguntas personales ni transcripciones reales.

## Qué mide la prueba

- Rama local de 0.1.67 en macOS, con `gemini-3.5-flash-lite` y respuesta estándar. Una interfaz de ensayo usa el formulario de la app, la búsqueda local, el proveedor y el guardado reales en almacenes aislados. El reloj comienza al pulsar el botón y termina al leer la respuesta guardada. Se verifica que coincida con la devuelta. Los tiempos incluyen búsqueda, red, generación, validación y persistencia. Para los fallos sin respuesta, el tiempo es el transcurrido hasta comprobar la ausencia. Se excluyen el audio y la indexación inicial. El percentil 90 se calcula por rango superior.
- Cada serie contiene 30 problemas de ingeniería en español e inglés. Incluyen fórmulas, límites, transformaciones de texto y colecciones, auxiliares, medición con observaciones ausentes, arquitectura y criterios de aceptación. Las fuentes son pequeños proyectos sintéticos de TypeScript y notas Markdown con requisitos. Se usaron controles de duplicados por texto y se congelaron casos y rúbricas antes de medir. Los ejemplos de referencia se verificaron con Node cuando eran ejecutables. El proveedor recibió la pregunta y la evidencia autorizada, sin rúbricas ni soluciones esperadas. Ninguna respuesta generada se ejecutó.
- Para calificar, se barajaron las respuestas y se revisaron sin mostrar el tiempo individual, junto con la pregunta, el resultado esperado y los fragmentos. Se aceptaron soluciones equivalentes. El mismo evaluador preparó los casos y calificó las respuestas, y conocía la revisión de cada serie. Es una evaluación interna. Se comprobaron los identificadores citados, las rutas y el texto literal de las líneas. Una importación aislada no demuestra cómo funciona el auxiliar. En arquitectura y requisitos se evaluó el razonamiento, sin exigir código.
- Las series usan problemas distintos. Comparten tipos de operación y predominan funciones pequeñas. Los resultados no permiten estimar el rendimiento sobre repositorios grandes, consultas habladas o entrevistas reales. Las series anteriores combinaban ingeniería con lectura y contraste. El porcentaje de entonces no se puede atribuir a una revisión distinta sin controlar el conjunto de preguntas.

## Qué ocurrió en la 44

Las 30 solicitudes llevaron todas las fuentes previstas. Cuatro respuestas correctas llegaron tarde. En tres de ellas el primer texto tardó al menos 4.994 ms. En la otra apareció a los 2.371 ms, pero el guardado no terminó hasta los 10.380 ms. La búsqueda local tuvo una mediana de 13 ms. Hubo un HTTP 503. Dos respuestas fallaron por contenido, una al definir un denominador y otra al cambiar el contrato de retorno. Otras dos no pasaron el lector de campos.

## Cambios y diagnóstico de desarrollo

La revisión 44 se ejecutó en `bc65954`, con código de `6637a29`. La revisión 45 (`1aab4e9`) admite los campos completos en otro orden. Conserva cada afirmación junto a sus citas, comprueba los tipos de fuente y rechaza duplicados, campos sin contenido y esquemas incompatibles. Mantiene el orden estricto mientras se recibe una respuesta parcial. La petición describe el formato línea a línea, pide preservar el contrato de retorno salvo indicación contraria y evita enumerar magnitudes ajenas. Las órdenes de completar una implementación conservan la nota de requisitos.

Al pasar 37 salidas originales de ingeniería de la 44 por el lector de la 45 sin conexión, se conservaron los textos de las 34 aceptadas. U29 recuperó su solución y sus referencias pese al orden distinto de los campos. U24, con una cita vacía, y P12, con una fuente del tipo equivocado, siguieron rechazadas. La recuperación de U29 no se sumó retroactivamente al resultado de la 44.

| Mismas 12 preguntas de desarrollo | Evidencia | Correctas con citas | También en plazo | Mediana | P90 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pilot · 44 | 11/12 | 8/12 | 7/12 | 4.245 ms | 4.926 ms |
| pilotb · 45 | 12/12 | 10/12 | 8/12 | 3.342 ms | 5.259 ms |

Las 12 preguntas se usaron para diagnosticar y se repitieron una vez para comparar. Quedaron fuera de las series inéditas. La 44 se ejecutó primero. Cambiaron la hora y la separación entre solicitudes, sin contar esa espera en la latencia. El resultado emparejado orienta la investigación pero no aísla la variación del servicio. La mediana mejoró, mientras que el P90 empeoró. La 45 recuperó una condición incompleta y distinguió mejor una fracción de un total. En un ejercicio siguió aplicando un ajuste antes y después de la llamada al auxiliar. En arquitectura explicó la propuesta pero omitió el comportamiento actual.

## De la revisión 45 a la 46

En la serie inédita de la 45 llegaron 28 de 30 respuestas antes de cinco segundos, pero solo 18 cumplieron todas las condiciones. La app rechazó tres por formato y dos por referencias mezcladas. Hubo seis errores de contenido o atribución y un acierto fuera de plazo. Una propuesta válida, por ejemplo, aceptaba la suma igual al límite mientras su propio ejemplo predecía un rechazo. Otra devolvía una fracción en lugar del porcentaje pedido.

La revisión 46 (`d475ac6`) pide una sola etiqueta por campo y conserva separadas las fuentes de la implementación y las reglas. Si recibe varias filas contiguas de ejemplos con entradas enteras, comprueba que las entradas sean distintas y que cada resultado actual tenga su referencia de implementación. Mantiene el rechazo de secciones duplicadas ambiguas. Pide verificar la escala, los tipos solicitados y el estado de las colecciones. Para concurrencia pide identificar qué operación protege la garantía propuesta. Se conserva el modelo y la configuración de razonamiento.

En una reproducción sin red de 65 salidas originales de la ruta de ingeniería de las revisiones 44 y 45 se conservaron los textos de las 57 aceptadas por sus respectivas versiones. El lector de la 46 recuperó U29, D06 y D27. Siguió rechazando las otras cinco. Se comprobaron además 584 pruebas de biblioteca, dos auditorías explícitas y 810 casos locales con 2.466 referencias completas. La reproducción mide el lector. La auditoría comprueba la evidencia. Ninguna de las dos mide la corrección de nuevas respuestas de Gemini.

## Dos series inéditas con la revisión 46

Ambas usaron el mismo ejecutable firmado. En cada interrupción se cotejaron las solicitudes transmitidas con los registros de la aplicación y se reanudó desde la primera pregunta pendiente, conservando el orden, la versión y los fallos. El tiempo entre preguntas no entra en el tiempo de respuesta. En ambas series los intentos sexto y séptimo devolvieron HTTP 503. No se observó ningún 429. No se puede atribuir causalidad a la versión a partir de estos errores.

| Resultado excluyente | cinco | seis | Total |
| --- | ---: | ---: | ---: |
| Correcta, citada y en plazo | 14 | 12 | 26 |
| Correcta y citada, fuera de plazo | 5 | 10 | 15 |
| Error de contenido o atribución con respuesta | 5 | 1 | 6 |
| HTTP 503 | 6 | 7 | 13 |

De las 47 respuestas recibidas, 41 cumplieron los criterios de contenido y citas. Esa proporción condicionada (87,2 %) excluye los 13 errores y el tiempo. En el conjunto completo hubo **41/60 correctas con citas** y **26/60** que además entraron en el plazo.

En 17 de las 18 respuestas tardías el primer texto ya llegó fuera de plazo. En 14 de esas 17 la respuesta final era correcta. En la restante que sí empezó a tiempo, el texto apareció a los 4.781 ms y el guardado terminó a los 5.009 ms. La búsqueda local tuvo una mediana de 14 ms entre las respuestas recibidas de cada serie. La lectura de confirmación tras la respuesta tardó unos 3 ms de mediana. Con estos mismos tiempos, aun corrigiendo todas las respuestas erróneas, solo 17/30 y 12/30 habrían entrado en plazo. La instrumentación no separa el tránsito de red, la cola de servicio y el cálculo previo al primer texto.

Los fallos semánticos incluyeron aplicar una tasa a la entrada en vez de al resultado del auxiliar, confundir el tipo que devuelve una función con la representación de un ejemplo y omitir el método de cálculo de un indicador. En arquitectura faltó hacer explícita la escritura condicional o simular la recuperación después de una caída. También se observó texto de instrucciones repetido en alguna respuesta que sí resolvía el encargo. Se puntuó el resultado mostrado, incluidas las trazas locales verificadas y citadas.

Se verificaron los 60 envíos con razonamiento `MEDIUM`, los 60 conjuntos de archivos y 100 fragmentos citados literales. El CSV conserva el orden de envío y la revisión manual, sin rutas ni cuerpos de las solicitudes. Las columnas de archivos comprueban presencia. La calificación exige además que las fuentes sean adecuadas para las afirmaciones.

## Trabajo posterior sin llamadas al proveedor

La revisión 47 (`894d678`) limita la instrucción sobre tasas a su significado dimensional. Una unidad por segundo o por canal ya no introduce lenguaje de facturación. Se pide seguir las unidades desde la entrada hasta la salida de una función auxiliar y describir por separado si la entrada se modifica. Al comparar un cálculo vigente con un método para medir observaciones reales, la segunda parte puede solicitar medición aunque la primera se refiera al código actual.

La 47 pasó las 584 pruebas de biblioteca ejecutadas, las dos auditorías explícitas y la comprobación de las 2.466 referencias en 810 casos. Se compiló la aplicación normal y se verificó la firma local. Los ejercicios de la 46 no se repitieron con el proveedor. La 47 carece de puntuación en vivo.

El próximo ensayo debe comparar en desarrollo los mismos problemas alternando el orden por bloques pequeños, con revisión de pérdidas por pregunta. Antes de validar se debe fijar una única candidata. Se mantienen los fallos de servicio en el denominador y la exigencia de dos series inéditas consecutivas. Si la disponibilidad del proveedor vuelve a caer, se conservará el registro de lo ya enviado para evitar reintentos o sustituciones.

## Auditoría de pérdidas entre revisiones

La revisión 44 es la referencia de rendimiento observado en las series exclusivas de ingeniería. Es la que más aciertos conjuntos obtuvo en una serie. Se desconoce cómo habrían contestado la 44 y la 46 a las mismas 60 preguntas en las mismas condiciones. La 47 sigue como candidata local.

### Comparación de las mismas preguntas en vivo

En las 12 parejas de desarrollo de la 44 y la 45 se conservaron el enunciado, los archivos y la rúbrica. Se comparó cada cuerpo de solicitud como JSON. En diez parejas solo cambiaron las instrucciones del sistema. En P10 cambiaron también los contenidos y la configuración al pasar de lectura a solución. En P07 el cuerpo enviado fue idéntico.

| Condición | Aciertos conservados | Ganancias de la 45 | Pérdidas de la 45 |
| --- | ---: | --- | --- |
| Correcta con citas | 7 | P01, P10, P12 | P07 |
| Correcta con citas en menos de 5 s | 4 | P01, P05, P10, P12 | P02, P07, P08 |

P02 pasó de 4.695 a 5.259 ms y P08 de 3.283 a 5.718 ms. Ambas conservaron el contenido correcto. P05 hizo el recorrido inverso, de 5.279 a 2.813 ms. P07 omitió explicar la implementación actual en la segunda respuesta. Como el cuerpo de P07 era el mismo, atribuir esa pérdida a un cambio de instrucciones carecería de fundamento. El piloto se ejecutó por versión, en momentos distintos. El aumento de 7 a 8 aciertos conjuntos no acredita ausencia de regresiones.

### Reproducción sin red

Se compilaron por separado los lectores de las revisiones 44 a 47. Los cuatro procesaron los mismos 118 textos completos de Gemini de la ruta de implementación con la misma pregunta y los mismos pasajes enviados originalmente. Se recalcularon las ayudas locales y se comparó el texto final retirando el prefijo interno de propuesta. De los 144 intentos quedaron fuera 14 errores HTTP y 12 respuestas de otras rutas. El control incluye los dos intentos de desarrollo cuando pertenecen a la ruta de implementación. No representa 118 preguntas inéditas.

| Lector | Respuestas admitidas | Correctas originales con texto conservado | Recuperadas respecto al lector anterior |
| --- | ---: | ---: | --- |
| 44 | 110/118 | 98/98 | Referencia |
| 45 | 111/118 | 98/98 | U29 |
| 46 | 113/118 | 98/98 | D06 y D27 |
| 47 | 113/118 | 98/98 | Ninguna |

[Resultado de cada lectura](comparacion-lectores-44-47.csv) · [Calificación original y tiempos](validacion-ingenieria-revision-44.csv)

Las 110 salidas que admitía el lector de la 44 conservaron su texto en las otras revisiones, incluidas las 12 que habían fallado en contenido o atribución. Los lectores de la 46 y la 47 produjeron resultados idénticos en los 118 casos. Los tres casos recuperados prueban mejoras concretas de formato. Este control no vuelve a ejecutar la recuperación de fuentes ni demuestra cómo respondería el modelo a una nueva petición. Se mantienen los resultados en vivo originales.

### Criterio para consolidar cambios

La referencia de generación y la referencia de lectura pueden ser distintas. Para estudiar una modificación de instrucciones hay que mantener el lector fijo, conservar las preguntas de desarrollo y alternar el orden de las variantes. El informe debe identificar las pérdidas y ganancias por caso en contenido, citas, tiempo y selección de ruta. Se debe distinguir la variación con una solicitud idéntica de los casos donde cambió la petición. La confirmación sigue requiriendo dos series nuevas con el mismo ejecutable. Las parejas de diagnóstico no se suman a esa confirmación.

El [control histórico](validacion-gemini-7e489c6.md) ya documenta la recuperación de las instrucciones de ingeniería y del razonamiento medio para diseño. De los diez aciertos históricos de ingeniería seleccionados de la rama 0.1.50, nueve conservaron calidad y citas, y solo dos conservaron también el plazo en aquel control. La [evaluación de la 0.1.59](validacion-gemini-atlas-0.1.59.md) utilizó otro modelo. Ninguna de las dos permite deducir la velocidad de la candidata actual.

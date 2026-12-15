# Ingeniería con Gemini 3.5 Flash-Lite · Revisión 40

## Resultado de la validación del 2026-12-15

La revisión 40 (`97dac80`) no supera el objetivo. La misma compilación sirvió para las dos series consecutivas, cada una con 18 preguntas de ingeniería, seis de lectura y seis de contraste. Se exigían 24/30 en total y 15/18 en ingeniería por serie, con citas suficientes y menos de cinco segundos. Se usó exclusivamente `gemini-3.5-flash-lite`.

| Serie | Peticiones con todas las fuentes mínimas | Correctas con citas | También antes de 5 s | Ingeniería con citas | Ingeniería también antes de 5 s | Mediana | P90 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 30/30 | 15/30 | **14/30** | 8/18 | **7/18** | 3.432 ms | 6.042 ms |
| B | 29/30 | 21/30 | **12/30** | 10/18 | **6/18** | 4.358 ms | 7.835 ms |

De 60 preguntas inéditas, 26 cumplieron las tres condiciones. En ingeniería fueron 13 de 36. La recuperación no explica por sí sola el resultado. Incluso aceptando todas las tardías correctas, ninguna serie habría alcanzado el mínimo. Estos conjuntos tienen preguntas distintas y no permiten afirmar que una revisión sea más rápida que otra.

| Motivo excluyente | A | B |
| --- | ---: | ---: |
| Falta una fuente en el cuerpo enviado | 0 | 1 |
| Contenido incorrecto, incompleto o sin justificación suficiente con las fuentes presentes | 10 | 7 |
| Flujo incompleto tras HTTP 200 | 3 | 1 |
| Rechazo de formato o de referencia | 2 | 0 |
| Respuesta correcta con citas, guardada tarde | 1 | 9 |

**Tiempo.** En los diez aciertos tardíos el primer texto del proveedor llegó después de 5 s. El inicio de la petición se registró a los 21 y 18,5 ms de mediana desde el inicio del procesamiento local. Desde el primer texto hasta terminar y comprobar el guardado transcurrieron aproximadamente 258 y 292 ms de mediana. En B, cinco de los seis contrastes fueron correctos pero tardíos. En uno de ellos el primer texto llegó a los 7,80 s con 694 tokens de razonamiento. El tiempo incluye red y servicio, sin desglose del tiempo de espera del servidor. Mostrar antes un borrador o acelerar el renderizado no habría recuperado esos diez puntos.

**Peticiones.** Tres preguntas de edición y verificación recibieron la instrucción de limitarse a proponer pruebas. En una de ellas el selector también excluyó la nota necesaria. Dos preguntas sobre medidas reales recibieron instrucciones de lectura de código. En otras respuestas el modelo presentó excepciones inexistentes, olvidó demostrar un límite, confundió unidades o hizo una operación prohibida con un array auxiliar. Las instrucciones pedían comprobar excepciones incluso cuando no había ninguna documentada.

**Validación.** En un rechazo, el modelo incluyó la referencia de la regla dentro del cambio sin separar el hecho documentado. En el otro, los resultados y la corrección eran útiles, pero aparecieron índices y listas numéricas sin delimitar que podían confundirse con referencias. Se mantienen ambos fallos. Los cuatro flujos incompletos no permiten distinguir el límite de salida de otras terminaciones con los datos que guardaba la revisión 40. Al interrumpirse A tras ocho intentos se conservaron los ocho, incluidos los dos últimos fallos. Se comprobó la huella y se procesaron solo los 22 restantes.

[Registro por intento](ingenieria-revisiones-37-40.csv) con identificadores sintéticos. `sent` indica que se enviaron todas las rutas mínimas y `cited` que aparecen en las citas. `quality` exige además juicio favorable, guardado válido y atribución suficiente. `pass5` añade la condición estricta de tiempo. `ms` mide desde el clic hasta la relectura, incluso si termina en error. `start` y `first` son tiempos internos y `done` mide desde el clic hasta la devolución del comando. Los contadores ausentes se dejan en blanco. La validación no requiere datos personales ni incluye los textos de las sesiones.

## Qué se recuperó de versiones anteriores

El [análisis de los dos fallos del ensayo de cuatro](validacion-ingenieria-revision-38.md) corresponde a la revisión 36 con Flash-Lite 3.1. El primer texto llegó a los 6.156 y 6.450 ms. Una respuesta fue rechazada por mezclar en la misma línea dos clases de citas y la otra dejó ambiguo el método de cálculo. La revisión 38 redujo la longitud de las instrucciones y el presupuesto de razonamiento en algunos casos. En el ensayo en vivo el modelo copió partes del formato, confundió cambios de código con mutaciones de la entrada, omitió comprobaciones y usó referencias en las propuestas. La velocidad por sí sola no compensó estas pérdidas.

| Grupo de desarrollo | Configuración | Correctas con citas | También antes de 5 s | Mediana de guardado |
| --- | --- | ---: | ---: | ---: |
| 8 de listas y medición | 37 · MEDIUM | 4/8 | 4/8 | 4.398 ms |
| Mismas 8 | 38 · MEDIUM | 3/8 | 2/8 | 4.949 ms |
| Mismas 8 | 38 · LOW | 1/8 | 1/8 | 944 ms |
| 12 de implementación | Instrucción general · MEDIUM | 9/12 | 6/12 | 4.398 ms |
| Mismas 12 | Instrucción general · LOW | 4/12 | 4/12 | 1.141 ms |
| Las primeras 8, repetidas | 39 · MEDIUM | 3/8 | 1/8 | 4.580 ms |

Los 56 intentos de desarrollo corresponden a 20 preguntas distintas. Dentro de cada comparación de nivel se comprobó que la única diferencia de la petición era `thinkingLevel`. El orden se alternó y la 37 se repartió antes y después de la 38. Las muestras pequeñas y la variación de red impiden atribuir todo el tiempo al razonamiento. El conjunto de doce incluye un caso con una nota ausente en ambas variantes. La revisión 39 conservó el contexto de la 37 en parte de las instrucciones, con ejemplos tipados y otro formato de medición. Perdió tres aciertos conjuntos de la 37 en ocho intentos. Dos respuestas válidas tardaron 5,13 y 9,82 s. En la segunda ya había texto a los 3,27 s, pero la generación no concluyó hasta los 9,08 s.

La candidata 40 conserva la configuración de generación de la 37 para esos casos. En los ocho controles originales se compararon los cuerpos completos antes de usar la candidata. El intervalo UTC derivado se muestra en el cliente cuando falta la ventana, sin convertirlo en dato de la fuente. En las doce preguntas adicionales se volvió a inspeccionar la petición local y se recuperaron todas las referencias previstas. Este último control acredita cobertura. No vuelve a puntuar respuestas antiguas.

El selector da prioridad a la función que el usuario pide explicar aunque el auxiliar a modificar tenga un nombre compuesto. Las rutas y llamadas explícitas mantienen preferencia. Antes, una pregunta sobre la función pública que pedía cambiar solo el auxiliar perdió la nota sobre el límite permitido en ambos niveles y las respuestas propusieron un tope incorrecto.

El verificador separa los campos aunque compartan línea. Cuando el modelo antepone los resultados, solo acepta esa línea adicional si coinciden con el cálculo local y la referencia de implementación. Una referencia repetida al final de una frase de propuesta puede eliminarse si los hechos previos ya la justifican. Las referencias nuevas, de tipo incorrecto o mal ubicadas siguen dando error. Se contrasta cada par explícito de llamada y resultado con la expresión admitida. El subconjunto de operaciones que se puede comprobar sigue siendo limitado.

## Método

Se registraron 116 solicitudes de una sola tentativa, 56 de desarrollo y 60 de confirmación. Se reservaron 119 plazas de las 120 permitidas, incluidas tres que no llegaron a usarse. El máximo observado en una ventana de 60 s fue seis. No hubo ningún 429. Se mantuvo la reserva diaria y no se cambió la aplicación instalada.

Se cronometró el clic en el formulario de pregunta de la aplicación hasta releer la respuesta guardada con texto y permisos coincidentes. El formulario se montó en una WebView de ensayo con el cliente real, reuniones aisladas y datos ficticios. El tiempo incluye los comandos de la aplicación y la persistencia. Excluye la pintura de la biblioteca completa. No se usaron anticipos, reintentos ni sustituciones de resultados. La WebView oculta suspendió una espera entre las primeras preguntas. Se conservó la primera respuesta y se reanudó únicamente con preguntas sin enviar tras mover la espera fuera de la vista. Los tiempos entre casos no forman parte de la medida.

Las rúbricas y las referencias mínimas se fijaron antes de ejecutar. La corrección de contenido se hizo en el mismo trabajo, en orden aleatorio con variante, tiempo y puntuación ocultos. Se comprobó el archivo y el tramo de cada cita, además del resultado, los requisitos, los casos límite, el método y la ausencia de datos cuando correspondía. No hubo un segundo revisor externo. En los cuatro flujos incompletos no hubo una respuesta con guardado confirmado. Los errores y los rechazos puntúan cero. Un acierto conjunto requiere respuesta correcta, citas suficientes y guardado confirmado en menos de 5.000 ms.

## Cambios posteriores a la evaluación

La revisión 41 es local. Conserva los niveles de razonamiento y los límites de generación de la 40. Se modificaron el selector de fuentes, la clasificación de las tareas y las instrucciones de ingeniería. Se retiró una barra invertida literal en la instrucción y la petición general de buscar excepciones y situaciones alternativas. Ahora se pide el resultado actual de cada ejemplo, la regla respaldada por la nota, la lógica concreta y los resultados posteriores, incluidos los límites solicitados. El cliente no debe atribuir ejecución a pruebas que solo se proponen.

El selector y el intérprete comparten los verbos de edición en español e inglés. Una solicitud de reparación seguida de pruebas conserva ambos objetivos. Diseñar una prueba para un cambio existente sigue siendo una petición de prueba. En las mediciones, una petición posterior puede referirse a un valor observado en otra frase, incluidos los pronombres unidos al infinitivo en español. Se distinguen las restricciones de no ordenar y no expandir un array de la prohibición de modificarlo. La comprobación de propuestas solo identifica algunas infracciones explícitas en expresiones compatibles con JavaScript o TypeScript.

Se añadió `incompleteReason` por intento. Registra una categoría cerrada para límite de tokens, fin ausente, texto posterior al fin, exceso de tamaño u otra terminación. Las pruebas simulan la transmisión localmente y comprueban que no se guarde el texto del modelo ni etiquetas arbitrarias del proveedor. Los datos nuevos no permiten reconstruir el motivo de los cuatro fallos anteriores.

### Comprobaciones locales

Se reconstruyeron sin red las 60 peticiones de confirmación a partir de sus proyectos aislados y se compararon con los cuerpos enviados. La ruta cambió en cinco, tres de pruebas a edición con verificación y dos de lectura a medición. La nota que faltaba volvió a la petición afectada. Las otras 59 conservaron las mismas rutas de archivo. No cambió ningún parámetro de generación. En 27 casos se conservó el cuerpo completo. En los 60 llegaron las fuentes mínimas y se solicitó la tarea prevista. Las preguntas ya vistas pasaron a ser pruebas de regresión. Las puntuaciones de A y B no se recalcularon.

Hubo además 24 controles de desarrollo sin red. Uno mostró que pedir el diseño de una prueba podía provocar una edición. Otro reveló una referencia a un valor observado que el clasificador no resolvía si el pronombre iba unido al infinitivo. La inspección de las instrucciones también descubrió que la segunda prohibición de una lista podía desaparecer. Tras las correcciones, los 24 conservaron las fuentes y la tarea esperadas. Se verificaron también las instrucciones para restricciones combinadas en ambos idiomas.

En el banco histórico de 810 preguntas se siguieron enviando 2.431 de las 2.466 referencias previstas. En 788 preguntas llegaron todas. Persisten 35 referencias ausentes, 17 de Markdown y 18 de TypeScript. El control de ruta general no encontró desvíos, pero solo distingue lectura de ingeniería. Por esa razón se comprueba por separado la tarea concreta en el cuerpo serializado. La mediana de la instrucción del sistema aumentó de 850 a 932 bytes. La comparación en vivo debe comprobar si la precisión adicional de las instrucciones compensa ese coste.

Pasaron 570 pruebas ordinarias de Rust, seis pruebas adicionales sin red y 20 de Python. La ejecución ordinaria dejó 34 pruebas marcadas para ejecución explícita, entre ellas las seis ejecutadas por separado. Se reconstruyó y verificó el paquete normal de desarrollo sin instrumentación de ensayo. No se instaló ni se publicó ninguna versión.

## Próxima comparación

1. Comprobar la cuota disponible tras renovarse, la reserva semanal y la ausencia de otro ensayo. Usar material ficticio aislado y la autorización habitual. El presupuesto propio es de 120 solicitudes por día, ocho por minuto como máximo y al menos 50 peticiones de reserva. Detenerse ante un 429.
2. Comparar la 40 y la candidata con doce problemas de desarrollo distintos de A y B. Intercalar las dos mitades de la base alrededor de la candidata, comparar el cuerpo completo y examinar las pérdidas de aciertos por pregunta. El panel incluye cálculos con signo, límites, cambios restringidos a una función, agregados, listas y ausencias de observaciones.
3. Congelar la compilación seleccionada. Reservar dos nuevas series consecutivas de 30, cada una con 18 de ingeniería. Cerrar preguntas, datos, rúbricas y referencias antes de ver respuestas. No reutilizar como confirmación los ejercicios de este informe ni los del panel.
4. Revisar a ciegas e independientemente cada afirmación, solución y resultado. Contar errores, rechazos, citas insuficientes y respuestas que tardan 5 s o más como fallos. Exigir por separado 24/30 en total y 15/18 en ingeniería en **cada** serie. Un resultado local de preparación de peticiones no acredita precisión ni tiempo de respuesta de Gemini.

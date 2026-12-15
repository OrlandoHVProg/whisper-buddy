# Ingeniería con Gemini 3.5 Flash-Lite en las revisiones 48 y 49

Fecha de prueba 2026-12-15. Compilación local de la rama 0.1.67 para Apple Silicon. **La revisión 49 no alcanza el objetivo de publicación.** La condición es 24/30 en cada una de dos series inéditas con el mismo ejecutable. Cada respuesta debe ser correcta, estar respaldada por citas y quedar guardada en menos de cinco segundos. [Resultados por intento](validacion-ingenieria-revision-48.csv).

| Resultado | A | B | Total |
| --- | ---: | ---: | ---: |
| Preguntas con todas las fuentes requeridas en la petición | 30 | 30 | 60 |
| Respuestas guardadas | 24 | 18 | 42 |
| Correctas con citas, sin exigir el plazo | 20 | 16 | 36 |
| Correctas con citas y en plazo | **4** | **1** | **5** |
| Correctas que llegaron tarde | 16 | 15 | 31 |
| Guardadas con errores de contenido o respaldo | 4 | 2 | 6 |
| Rechazadas en la verificación | 2 | 0 | 2 |
| Transmisiones incompletas | 2 | 0 | 2 |
| Errores 503 por HTTP o dentro del flujo | 2 | 12 | 14 |

El resultado conjunto es 5/60 (8,3 %). Los intervalos de Wilson del 95 % son 5,3–29,7 % en A y 0,6–16,7 % en B. Son descriptivos porque varias preguntas comparten repositorio y las demoras y errores se agrupan en el tiempo. En español hubo 20/30 correctas con citas y cuatro en plazo. En inglés hubo 16/30 y una en plazo. Las preguntas no son traducciones emparejadas, por lo que la diferencia no permite atribuir un efecto al idioma.

La revisión 44 consiguió 21/30 y la 46 consiguió 14/30 y 12/30 en otras series de ingeniería. **La 49 tuvo un resultado en vivo peor.** Los conjuntos y las condiciones del servicio cambiaron. No se puede atribuir la diferencia entera a una versión del programa. La prueba emparejada de este informe aísla el nivel de razonamiento y la reproducción local aísla la lectura de las respuestas.

## Dónde se pierde el tiempo

Medianas en milisegundos sobre las respuestas guardadas. Los tiempos de cada columna se resumen por separado. El primer texto se mide desde el inicio de la consulta nativa y la confirmación desde el clic.

| Serie | Recuperación | Inicio de la petición | Primer texto | Del primer texto a la confirmación | Relectura | Confirmación |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 12 | 22 | 6.222 | 244 | 3 | 6.438 |
| B | 12 | 22 | 8.534 | 264 | 4 | 8.851 |
| Ambas | 12 | 22 | 7.661 | 252 | 4 | 7.879 |

De las 31 respuestas correctas tardías, 29 cruzaron el límite antes del primer texto. Solo dos lo cruzaron después. La comprobación de persistencia no hizo perder ningún acierto. Restar a cada respuesta su tiempo de preparación deja el mismo total de cinco aciertos. Ni siquiera entregar al recibir el primer texto habría elevado ese total por encima de siete manteniendo el contenido. En 43 observaciones con tiempo y tokens de razonamiento disponibles, la correlación de Pearson fue 0,28. Con este registro no se puede separar el efecto de la carga del servicio del esfuerzo de generación.

Las 60 peticiones incluyeron las 126 referencias necesarias. Se verificaron 89 pasajes citados literales en las respuestas guardadas. Hubo casos en que se recuperó la fuente y el modelo aplicó mal la regla. Por ejemplo, contó paquetes fraccionarios, descontó créditos antes de llamar a un auxiliar de coste y confundió el estado actual de un filtro con el estado corregido. Una respuesta omitió el estado de la cola después de extraer un elemento. En otra, el resultado de los ejemplos coincidía pero la expresión regular excluía saltos de línea admitidos por el dominio ASCII. Se marcó incorrecta. También se rechazó una sugerencia que daba ejemplos correctos sin especificar suficientemente la operación general.

Un rechazo del lector contenía un prefijo de metadatos antes de la respuesta válida. El otro incluía referencias repetidas en la propuesta y además describía mal el código actual. Admitir indiscriminadamente cualquier texto rechazado dejaría pasar ese error. En B se conservan los doce errores de servicio, once por HTTP y uno dentro del flujo. Tras las interrupciones se reanudó en las posiciones 3, 14, 19 y 29, sin llamadas duplicadas ni sustituciones. El piloto y la confirmación sumaron 84 envíos con un máximo observado de seis por minuto y ningún 429.

## Qué se comparó

Las revisiones del mensaje y del lector tienen efectos distintos. La [evaluación anterior](validacion-ingenieria-revision-44.md) muestra qué aciertos se intercambiaron al pasar de la 44 a la 45. La 46 conservó 41 aciertos con citas en las 47 preguntas que recibieron respuesta del proveedor, pero se perdieron 15 por tiempo y otras 13 por HTTP 503. Verificamos las 13 cabeceras y los 13 intentos únicos. Los errores ocurrieron con entre dos y ocho solicitudes en una ventana de 60 segundos. Este dato no permite atribuirlos a una ráfaga ni aislar el tiempo en cola.

La 0.1.50 consiguió 20/30 en una serie mixta, con 10/18 en ingeniería. No sirve de control directo para una serie de 30 soluciones. Las versiones posteriores también cambiaron de modelo, de corpus y de temporizador. El [control histórico](validacion-gemini-7e489c6.md) explica por qué se recuperaron las instrucciones sobre el cálculo, la operación y la verificación. La [comparación de lectores](comparacion-lectores-44-47.csv) permite aislar qué cambió al interpretar la misma salida.

La revisión 48 (`9add0c3`) conserva la comprobación por sustitución, el orden de entrada y las pruebas adicionales que se piden en palabras. Un único esquema de campos gobierna la petición y la validación. Los cálculos locales se muestran cuando se pueden atribuir al símbolo citado. Las consultas sobre arquitectura y criterios de aceptación conservan su propio formato. Los rechazos se registran como fallos de verificación y se devuelven como error antes de guardar una respuesta.

### Dos revisiones adversariales antes del primer envío

Se hicieron dos revisiones de solo lectura con Claude CLI, Opus 5.5 y esfuerzo alto. Primero se le dio código del producto y de la evaluación sin adelantar los objetivos. Después recibió los problemas, los resultados y el diseño del experimento. Los extractos se revisaron localmente. El revisor no tuvo herramientas ni acceso a las reuniones. Las objeciones se contrastaron con el código y con peticiones capturadas antes del envío.

- Se corrigió el tratamiento de etiquetas en español, la indicación de conservar las claves de formato y la entrega de diagnósticos como respuestas. El control de identidad de las peticiones ahora falla si difiere cualquier campo salvo el que se quiere probar.
- El selector de una prueba antigua no intervenía en el ensayo original con dos ejecutables. En seco se verificó que 12 parejas cambiaban únicamente la instrucción del sistema. Se priorizó el tiempo hasta el primer texto para el piloto real y se usó un único ejecutable. No se midió en vivo una diferencia causal entre los mensajes de la 44 y la 48.
- El registro ya incluía los tokens de razonamiento cuando el servicio los informaba. Un campo ausente se considera desconocido. El servicio no proporciona en estas trazas una medida separada del tiempo de espera en cola.
- La revisión también señaló riesgos fuera de las series medidas, entre ellos la selección léxica de notas en consultas de lectura, el foco de archivos y las respuestas automáticas. Los ensayos de este informe no validan esas interacciones.

## Piloto con la revisión 48

Las doce preguntas de desarrollo se enviaron con ambos niveles de razonamiento en bloques de tres, alternando el nivel que contestaba primero. En cada pareja se comprobó la igualdad de las fuentes, pregunta, instrucciones, límite de salida y resto del cuerpo salvo `thinkingLevel`. Se conservó la configuración de producción al no mejorar simultáneamente el número de aciertos y la calidad. El tiempo al primer texto usa las peticiones que registraron ese evento. La latencia de guardado solo incluye respuestas guardadas.

| Nivel | Correctas con citas | También en plazo | Primer texto p50 / p90 | Guardado p50 / p90 |
| --- | ---: | ---: | ---: | ---: |
| MEDIUM | 8/12 | 3/12 | 4.920 / 6.506 ms | 5.117 / 7.692 ms |
| LOW | 5/12 | 3/12 | 1.692 / 11.352 ms | 2.775 / 11.784 ms |

LOW ganó C01, C03 y C05 en la métrica conjunta. En C01 evitó una explicación contradictoria del orden de las operaciones y en las otras dos respondió a tiempo. Perdió C02 por demora, C09 por un error 503 dentro del flujo y C11 por invertir los numeradores. MEDIUM recibió dos HTTP 503 y LOW recibió el evento 503 con HTTP 200. Los tres se cuentan como fallos. Doce parejas no bastan para estimar la variación del proveedor ni para concluir que un nivel gane siempre.

### Revisión del lector para la confirmación

La revisión 49 admite claves entre acentos graves equilibrados y reconoce el final de un fragmento de código antes de otra clave fuera del fragmento. Una referencia repetida junto a una ruta exacta se puede quitar de la propuesta si la misma fuente Git ya avalaba el comportamiento actual. Se siguen comprobando los identificadores, la procedencia y la integridad de cada campo.

Al reproducir las 17 salidas de ingeniería del piloto que llegaron al lector, se recuperaron tres soluciones útiles que antes no se mostraban. Una cuarta salida pasó el formato sin explicar el cálculo completo de una media. Se mantuvo como fallo de calidad. La quinta, sin una propuesta identificable, siguió bloqueada. Ninguna reproducción cambió el resultado del piloto. En las 118 salidas históricas hubo igualdad exacta del texto o del motivo de rechazo con el lector de la 46. Esta comprobación conserva las 98 salidas calificadas como correctas en el control histórico. No predice qué generará otra llamada.

## Alcance y controles de las dos series

Antes del piloto se congelaron dos series nuevas con 30 preguntas cada una. Se construyeron doce repositorios sintéticos pequeños con sus decisiones Markdown, cinco preguntas por repositorio y otros símbolos como distractores. Se comprobaron en Node las implementaciones y las soluciones de referencia de 54 preguntas antes de enviar nada. En las seis restantes se utilizó una rúbrica. No se ejecutó código generado por Gemini. Las preguntas incluyen efectos laterales, operaciones con auxiliares, cálculos, trabajo con cadenas y listas, arquitectura, criterios de aceptación y ausencia de observaciones. Predominan los ejercicios de programación con funciones TypeScript breves. Repetir un patrón de tarea con otros datos no equivale a validar un repositorio real de gran tamaño.

El ejecutable de prueba usa el formulario React de la app con un manejador de envío instrumentado, el comando nativo real y una biblioteca aislada. El reloj comienza en el clic y termina al releer el texto guardado y comprobar su coincidencia. El recorrido excluye el resto de la pantalla de reunión, la voz, la transcripción, la selección de turno, el cambio de foco y el coste inicial de indexar. No mide la primera vista previa. Se suprimieron los reintentos del cliente. El proveedor fue Gemini 3.5 Flash-Lite con longitud estándar y nivel MEDIUM. Se espaciaron los inicios al menos 10,2 segundos dentro de cada bloque. Tras dos fallos seguidos, el ensayo se pausa y solo se reanuda con preguntas aún sin enviar. No se volvió a solicitar una respuesta ya evaluada.

Se exigieron al menos 24/30 en cada serie, con contenido completo, hechos respaldados por sus fuentes numeradas, resultados actuales y previstos correctos cuando se pedían, una solución aplicable y lectura confirmada en menos de 5.000 ms. Se comprobaron programa, ruta, intervalo de líneas, literalidad y presencia de las fuentes exigidas. El autor de los ejercicios calificó los textos en orden aleatorio con las referencias y la rúbrica a la vista, sin mostrar tiempos individuales en esa lista. Tuvo acceso a la marcha del ensayo y a diagnósticos de fallos. No hubo una segunda calificación independiente de las respuestas. La revisión de Claude fue anterior a las llamadas.

Los bancos de desarrollo, A y B tienen prefijos SHA-256 `d8bc7860c20c0`, `bc87bea4d819b` y `591371bf1e4d3`. El piloto usó el ejecutable `a9f095417407`. A y B se realizaron en `d9811b4`, con el mismo ejecutable `a107e7cdc5b7`. Las 60 peticiones generadas en seco coincidieron byte por byte antes y después del cambio de lector. La auditoría sin red de ambas revisiones recuperó 2.466 pasajes de 810 casos sin cambiar el texto. Las pruebas locales incluyeron 586 pruebas de biblioteca, 34 omitidas de forma predeterminada y dos auditorías activadas aparte.

### Comparación de las salidas originales

Se reprodujeron las mismas 177 salidas con los lectores de las revisiones 44, 46 y 49. Incluyen 118 históricas y 59 nuevas que llegaron a la etapa de lectura de soluciones, 17 del piloto y 42 de la confirmación. Las respuestas de discusión siguen otra ruta. Los errores sin salida completa no se incluyen en esta comparación local y sí en la puntuación en vivo.

Los lectores 44 y 46 rechazaron diez de las 59 salidas nuevas. La revisión 49 rechazó tres. No hubo cambios de texto en las aceptadas por los tres lectores ni se perdió ninguna de esas respuestas. De las siete aceptaciones adicionales, cuatro pertenecían al piloto y se describen en la revisión del lector. Las otras tres fueron A20, B13 y B06. Eran correctas con citas, pero sus guardados tardaron 9.527, 12.957 y 5.329 ms. Esta mejora de lectura no explica el descenso de aciertos conjuntos. Se comprobó que las 42 decisiones de la 49 sobre las series nuevas coincidían con lo registrado en vivo tras retirar la marca interna de propuesta del texto mostrado.

## Cómo verificar el recuento

Desde la raíz del repositorio se puede ejecutar el siguiente control sin Gemini.

```sh
python3 -B src-tauri/tests/fixtures/technical-qa/audit_engineering.py docs/validacion-ingenieria-revision-48.csv
```

La opción `--require-target` devuelve error si no se ha alcanzado el objetivo en ambas series. El archivo público conserva únicamente los identificadores de casos, los dictámenes resumidos y las métricas. Los nombres `alpha48` y `beta48` del CSV identifican los bancos congelados antes del cambio de lector. La columna `revision` corresponde al commit evaluado. El control reproduce los recuentos y comprueba la integridad de las series. No permite volver a calificar el texto privado ni certifica una evaluación independiente.

## Decisión

Mantener la revisión en local. La siguiente prueba de desarrollo debe comparar instrucciones más cortas con el mismo lector y los mismos datos, medir desde el envío hasta el primer texto por nivel y separar los errores de transporte. La evidencia favorece conservar el lector nuevo y revisar las indicaciones sobre unidades, mutaciones y la diferencia entre resultados actuales y previstos. No justifica generalizar LOW ni cambiar el tiempo límite, reintentar hasta acertar o contar una vista previa como respuesta completa. Antes de consumir otras dos series hay que comprobar en desarrollo que los tiempos de respuesta permiten siquiera alcanzar el umbral.

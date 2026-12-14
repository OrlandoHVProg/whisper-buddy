# Tiempos de respuesta de Gemini en la 0.1.50 y la rama actual

2026-12-14 · macOS Apple Silicon · gemini-3.5-flash-lite · Longitud estándar

## Qué explica la diferencia

[Transfer en la rama 0.1.50](validacion-mac-0.1.50.md) obtuvo 20/30 respuestas correctas, con citas y en menos de cinco segundos. [Nexo](validacion-gemini-7e489c6.md) obtuvo 8/30. Cambiaron la serie, el momento del ensayo y la aplicación. La primera serie tuvo 21 aciertos de contenido y 29 respuestas a tiempo. En la segunda fueron 24 y 10 respectivamente.

Para aislar el efecto de la versión se recompilaron las revisiones `c20952e` y `7e489c6`. Se repitieron los diez aciertos históricos de ingeniería de Transfer en las dos compilaciones, con el mismo orden por versión. En cada pareja se alternó qué versión se ejecutaba primero. Se usaron dos bibliotecas aisladas, únicamente los repositorios y notas sintéticos de Transfer, una petición a la vez y los reintentos propios de cada versión. No se eligieron las respuestas más rápidas de varias repeticiones.

| Medida | Histórico de los diez aciertos | 0.1.50 recompilada | Rama actual |
|---|---:|---:|---:|
| Correctas con citas | 10 | 7 | 9 |
| Dentro del plazo | 10 | 3 | 2 |
| Cumplen ambas condiciones | 10 | 3 | 2 |
| Mediana al primer texto | 2.969 ms | 7.044,5 ms | 7.819 ms |
| Mediana hasta observar el guardado | 3.332 ms | 7.493,5 ms | 8.488 ms |

La selección favorece a la versión histórica por construcción. Es una prueba de retención con un solo revisor. La nota de contenido se asignó con textos y citas en orden enmascarado. Se exigieron los resultados solicitados y se penalizaron las afirmaciones incorrectas adicionales. En el ensayo original se midió desde la interfaz. En ambas recompilaciones se midió desde la orden nativa hasta leer la respuesta guardada, sin el tiempo de interacción previo. El primer texto se midió desde la orden nativa en los tres casos.

[Los datos por pareja](gemini-latencia-transfer-2026-12-14.csv) incluyen los dos relojes, resultado, citas, orden de envío, tokens y códigos HTTP. Cada versión terminó antes en cinco parejas. La mediana de la diferencia por pareja fue de 229,5 ms más en la actual. Restar las medianas de las dos columnas da una cifra diferente. Diez pares no bastan para afirmar que una versión sea sistemáticamente más rápida.

## Qué se envió y dónde se perdió tiempo

Se comprobó la petición serializada en los dos ejecutables de prueba. Se mantuvieron el endpoint de streaming, la reutilización del cliente HTTP, el modelo informado por el proveedor, la pregunta íntegra, el nivel `MEDIUM` y el máximo de 2.560 tokens. Las instrucciones y el contexto sí variaron. En A03 y A05 la versión histórica pidió una lectura del código y la actual pidió una solución. La actual seleccionó menos fragmentos y conservó la comprobación de citas.

| Mediana en las mismas preguntas | 0.1.50 recompilada | Rama actual |
|---|---:|---:|
| Tamaño de petición | 3.817,5 bytes | 2.974 bytes |
| Fragmentos | 5 | 2,5 |
| Tokens de entrada | 812 | 604,5 |
| Tokens de razonamiento informados | 1.133,5 | 1.233 |
| Tokens de salida | 113,5 | 127,5 |
| Preparación local | 35 ms | 40 ms |
| Desde el primer envío al primer texto | 7.015 ms | 7.781 ms |
| Desde el primer texto al guardado | 429,5 ms | 559,5 ms |

En las dos versiones, siete de diez llamadas ya superaban los cinco segundos al llegar el primer texto. En A05 ambas recibieron un 503 y reintentaron. Incluso sin esa pareja, las medianas desde el envío hasta el primer texto fueron de 6.818 y 7.751 ms. Esta fase incluye la red, la espera y el procesamiento remoto. Los registros no separan esas tres causas.

En nueve de diez casos de la recompilación antigua coincidió el recuento de tokens de entrada con el histórico. El recuento no prueba igualdad byte por byte. Volver a la rama anterior no recuperó sus tiempos del día anterior. El [control de razonamiento bajo](validacion-gemini-7e489c6.md) tampoco justificó sacrificar la precisión de las soluciones.

## Entrega de la respuesta en la candidata

En la 0.1.50 se mostraba el texto incremental. La ruta técnica posterior retenía también la prosa breve hasta recibir y validar el final. La candidata conserva las instrucciones, el nivel de razonamiento y la validación final de `7e489c6`. Cambia la entrega en las respuestas técnicas breves.

- Cuando el evaluador acotado ya calculó una entrada numérica de una implementación inequívoca, puede mostrar el cálculo local mientras Gemini prepara la respuesta. No ejecuta archivos ni evalúa la corrección sugerida antes de recibirla.
- La primera frase o bloque de prosa con cita de código puede mostrarse como borrador después de comprobar el formato, la referencia, el símbolo y los cálculos compatibles, y volver a verificar permisos. Se ocultan las respuestas JSON parciales y los bloques de código sin terminar. Al reintentar se retira el borrador anterior.
- La respuesta final exige `STOP`, permisos vigentes y la verificación completa. Los borradores no se guardan ni cuentan como aciertos. La aplicación registra por separado el instante de emisión del cálculo, el primer texto del proveedor, el avance con referencias y la finalización. También mide el tamaño del mensaje breve que antes quedaba fuera del contador al no llevar esquema.

### Dos comprobaciones reales de entrega

Se usaron un repositorio y notas sintéticos nuevos. Un receptor de eventos de la aplicación comprobó las emisiones. Se mide el tiempo hasta la emisión nativa. No se midió el pintado de la interfaz.

| Caso | Cálculo local | Primer texto de Gemini | Borrador con cita | Respuesta guardada |
|---|---:|---:|---:|---:|
| Cuota fija solo con pedidos no vacíos | 38 ms | 5.556 ms | 5.777 ms | 6.033 ms |
| Unir etiquetas ya limpias sin mutar el arreglo | — | 3.522 ms | 3.677 ms | 3.909 ms |

En el primer caso, los valores para 0, 1 y 4 unidades pasaron de 4, 9 y 24 céntimos a 0, 9 y 24. En el segundo, el resultado propuesto fue `red/blue` y el arreglo se conservó. Ambas respuestas citaron el código y la regla. Solo la segunda llegó a tiempo. Estas dos comprobaciones no establecen precisión sostenida ni se suman al ensayo por parejas.

## Controles y reserva

Se compararon sin red las peticiones de 750 preguntas entre la versión previa y la candidata. Las instrucciones y el tipo de respuesta se conservaron. Se encontraron 2.311 de 2.346 pasajes requeridos y 728 preguntas con todas las referencias esperadas. Se reprodujeron 746 cuerpos byte por byte. Variaron fragmentos adicionales en S05 de Blind, S10 de Marea, I06 de Summit y C10 de Transfer. Al repetir las cuatro series con el mismo código, S10 y C10 volvieron a variar. La presencia de referencias necesarias se evalúa por separado de la calidad de la respuesta.

Se ejecutaron 548 pruebas de Rust, cuatro evaluaciones técnicas adicionales y 199 pruebas de interfaz. La ejecución general de Rust omitió 32 pruebas y la de interfaz omitió una. Se verificó la compilación local de la aplicación sin el modo de prueba.

Fueron 22 intentos en el ensayo por parejas y dos más para comprobar la entrega. Se registraron dos 503 recuperados y ningún 429. Partiendo de la estimación anterior de 52 solicitudes diarias disponibles, quedan unas 28 si no hubo otros consumos. Repetir dos series de 30 agotaría esa reserva. No se certifica el umbral del 80 % con citas dentro de cinco segundos.

# Instrucciones de ingeniería en WhisperBuddy 0.1.67

2026-12-15 · Gemini 3.5 Flash-Lite · [Registro de 30 intentos](comparacion-instrucciones-gemini-0.1.67.csv)

**Se conserva la versión base.** La variante breve ganó un acierto dentro de plazo y perdió dos aciertos con citas al considerar todas las respuestas, incluidas las tardías. Solo cuatro preguntas tuvieron una respuesta guardada por ambas versiones. El piloto reunió menos de las ocho parejas previstas para tomar una decisión a favor del cambio. La mitad de las llamadas terminó en un error 503. Con esa disponibilidad ninguna variante podía alcanzar el objetivo.

| Medida | Base | Breve |
| --- | ---: | ---: |
| Peticiones con todas las fuentes requeridas | 15/15 | 15/15 |
| Error 503 en las cabeceras HTTP | 6 | 8 |
| Error 503 dentro del flujo tras HTTP 200 | 1 | 0 |
| Rechazo del lector | 0 | 2 |
| Respuestas guardadas | 8 | 5 |
| Guardadas con errores u omisiones | 2 | 1 |
| Correctas con citas, sin exigir el plazo | **6/15** | **4/15** |
| Correctas con citas y guardadas en menos de 5 s | **1/15** | **2/15** |
| Mediana al primer texto entre guardadas | 5.731 ms | 5.528 ms |
| Mediana de guardado entre guardadas | 6.395,5 ms | 5.550 ms |

El resultado conjunto fue del 6,7 % y del 13,3 %, respectivamente. Los intervalos de Wilson del 95 % fueron 1,2–29,8 % y 3,7–37,9 %. Son orientativos porque hay preguntas del mismo proyecto y errores de servicio agrupados. La prueba exacta bilateral de McNemar sobre los aciertos en plazo dio p = 1,00. Las diferencias no permiten declarar una variante superior.

La base acertó a tiempo en K07. La breve lo hizo en K05 y K14. En K05 la base sufrió un 503 durante la respuesta. En K14 ambas acertaron, con 9.528 ms para la base y 4.386 ms para la breve. En K07 el lector rechazó la salida breve. Si se quita el límite de tiempo, la breve gana K05 y pierde K02, K07 y K09 respecto a la base. K09 recibió HTTP 503 en la variante breve.

## Qué cambió en la petición

Las dos compilaciones parten de `ee3e7af`. La base usa las instrucciones de la revisión 49 con la [búsqueda de funciones importadas corregida](comparacion-gemini-0.1.50-0.1.52-0.1.67.md). La variante breve resume la descripción del cambio, el tratamiento de los casos adicionales y las instrucciones de cada campo. En lugar de enumerar dónde citar cada clase de fuente, indica que se eviten citas en la propuesta y en las comprobaciones. El lector conserva las mismas restricciones de formato y procedencia. La versión breve solo se compiló para este ensayo.

Se fijaron los enunciados, las referencias, el orden, la configuración, las rúbricas y los ejecutables antes de las llamadas. Los 15 pares usan la misma evidencia en el mismo orden y cálculos locales idénticos. En cada pareja se comprobó que la única diferencia de la petición era `systemInstruction`. Las dos variantes usaron nivel MEDIUM, longitud estándar y un máximo de 2.560 tokens de salida. El total de bytes de las instrucciones bajó de 21.873 a 17.661 (19,3 %) y el de las peticiones de 39.357 a 35.145 (10,7 %). Son tamaños de JSON compacto en UTF-8. Las dos variantes recuperaron las 34 referencias necesarias. En K06 ambas incluyeron además un archivo ajeno a la solución.

## Tiempo y disponibilidad

Se comprobaron los 30 cuerpos enviados contra sus respectivas peticiones locales. Todos coincidieron. Se registraron 30 intentos, sin reintentos ni estados 429. En los 15 fallos del servicio se recibieron 14 HTTP 503 y un error de proveedor 503 después de recibir texto con HTTP 200. No se puede inferir la causa interna de la indisponibilidad a partir de esas trazas.

Las búsquedas locales tardaron entre 9 y 19 ms. De las diez respuestas correctas con citas, siete llegaron tarde. En seis ya se había superado el límite al recibir el primer texto. En la otra, K09, llegó a los 4.746 ms y el guardado se confirmó a los 5.094 ms. La relectura final añadió como máximo 11 ms.

| Pregunta con ambas respuestas guardadas | Primer texto base / breve | Guardado base / breve | Tokens de razonamiento base / breve |
| --- | ---: | ---: | ---: |
| K01 | 7.104 / 12.561 ms | 7.220 / 13.042 ms | 1.918 / 1.279 |
| K11 | 10.827 / 8.797 ms | 11.444 / 9.349 ms | 1.637 / 950 |
| K13 | 5.401 / 5.528 ms | 6.160 / 5.550 ms | 1.758 / 1.306 |
| K14 | 9.307 / 3.845 ms | 9.528 / 4.386 ms | 1.145 / 978 |

En las cuatro parejas el modelo empleó menos tokens de razonamiento con la instrucción breve. La mediana de la reducción porcentual por pareja fue del 29,5 %. Recibimos el primer texto antes en dos parejas y confirmamos el guardado antes en tres. La mediana de las diferencias por pareja favorece a la breve en 951,5 ms hasta el primer texto y en 1.352,5 ms hasta el guardado. En K01 el guardado se retrasó 5.822 ms pese a usar menos tokens. Las cifras no separan la espera en el servicio del tiempo de cálculo.

## Revisión de resultados

Se reprodujeron sin red las 15 salidas completas con el lector original. Coincidieron los 13 textos guardados y los dos rechazos. Se probaron tres cambios diagnósticos sobre copias de las salidas. Se mantuvieron los resultados en vivo y no se cambió la aplicación.

| Caso | Qué ocurrió | Comprobación |
| --- | --- | --- |
| K02, breve | La solución y los resultados eran correctos. Una cita de la regla se repetía en el campo reservado al comportamiento del código. | El lector aceptó la copia al retirar la explicación de la regla de ese campo y conservarla con su cita en el campo de requisitos. El rechazo original llegó a los 1.552 ms. |
| K07, breve | El modelo presentó un campo de resultado actual y otro de comprobación por cada ejemplo. | Al agrupar los ejemplos bajo una sola clave de cada tipo, el lector aceptó el mismo contenido. El intento ya había tardado 5.264 ms. |
| K06, base | La fórmula propuesta era correcta. El texto daba 21 para doce piezas y el cálculo de la aplicación mostraba 18. | El lector aceptó tanto la contradicción como la copia con el resultado corregido. Se contó como fallo. |
| K11, ambas | Se pidió calcular el precio vigente y verificar el precio corregido. Ambas respuestas omitieron los precios vigentes, 2 y 32. | La consulta nombraba la función principal y la auxiliar. En ambas solicitudes faltaba el formato por campos presente en las otras 14 preguntas. La coincidencia merece una prueba específica antes de atribuirle la omisión. |

Los dos rechazos se corresponden con riesgos señalados antes del ensayo. La muestra no permite atribuirlos exclusivamente al recorte. Conviene conservar las instrucciones explícitas de citas y cardinalidad, contrastar resultados numéricos con el cálculo local antes de mostrarlos y verificar que las consultas con varios símbolos mantengan la distinción entre el estado actual y el propuesto. Estas medidas requieren controles de regresión antes de cambiar el lector.

## Método y límites

- Se crearon cinco repositorios sintéticos pequeños con sus propias notas y tres preguntas por repositorio. Ocho preguntas estaban en español y siete en inglés. Cuatro exigían seguir una función auxiliar. También se evaluaron límites, redondeo, cambios de unidad, mutaciones, cadenas, casos vacíos y condiciones de coste. Se ejecutaron en Node las implementaciones y las soluciones de referencia del autor. No se ejecutó código generado por Gemini. El banco se centra en correcciones porque el prototipo solo cambia las instrucciones de esa tarea. No mide conversaciones abiertas de arquitectura.
- Se alternaron los órdenes base–breve y breve–base, comenzando por la base. Hubo un único intento por variante y pregunta. Se dejó una pausa de 11 segundos entre el final de una llamada y la siguiente, ampliada a 35 segundos tras cada dos fallos consecutivos. No se reemplazaron los errores. El banco tiene prefijo SHA-256 `1d33619dadcee6`. Los ejecutables de prueba tienen prefijos `78cf3257ae64` y `460d56c51bcf`.
- El inicio se mide en el clic del formulario React con el envío instrumentado. Se ejecuta el comando nativo y se comprueba la respuesta guardada mediante relectura en una biblioteca aislada. El tiempo de búsqueda, el inicio de la solicitud, las cabeceras y el primer texto se miden desde el comienzo de la consulta nativa. Se excluyen indexación, captura de voz, transcripción, foco de archivos y el resto de la pantalla. El servicio puede dar un error dentro del flujo después de enviar las cabeceras. En ese caso se mantienen ambos estados en el CSV.
- La revisión adversarial de Claude Opus 5.5 en alto se realizó antes del ensayo en dos pasos. Señaló riesgos de procedencia de las citas, claves omitidas y selección de notas. La calificación de los textos se hizo después en orden aleatorio con las referencias y la rúbrica, ocultando en esa lista la variante y los tiempos individuales. El autor conocía el desarrollo del ensayo y calificó sus propias preguntas. El estilo puede revelar la variante. No hubo una calificación independiente de las respuestas.
- Un acierto exige una solución general aplicable, resultados y condiciones pedidos, referencias literales correctas en el campo correspondiente y guardado confirmado en menos de 5.000 ms. Se admiten soluciones equivalentes. Las respuestas rechazadas, fallidas o parciales se mantienen en el denominador de 15 por variante. El análisis emparejado de tiempos se limita a preguntas guardadas por ambas.
- Para pasar a la fase siguiente se fijó un mínimo de ocho parejas guardadas por ambas versiones, conservar los aciertos y la calidad, evitar pérdidas por instrucciones omitidas o más rechazos de campos y citas, y reducir la mediana de la diferencia por pareja en al menos un segundo hasta el primer texto o un 25 % de tokens de razonamiento. Las 30 llamadas de desarrollo corresponden a 15 preguntas distintas. La validación de publicación sigue exigiendo 24 de 30 en dos series inéditas consecutivas con el mismo ejecutable.

## Recuento local

```sh
python3 -B src-tauri/tests/fixtures/technical-qa/audit_engineering.py --compare-revisions docs/comparacion-instrucciones-gemini-0.1.67.csv
```

El control verifica el orden de las parejas, el nivel de razonamiento, la consistencia de tiempos, los indicadores de evidencia declarados y los recuentos. El CSV omite el contenido de las conversaciones y las credenciales. Para volver a calificar los textos harían falta los registros del ensayo.

# Validación de Gemini con Git y Markdown en las versiones 0.1.53 y 0.1.54

El 2026-12-14 se obtuvieron **6 aciertos de 30** con citas y dentro de cinco segundos. En ingeniería fueron **2 de 18**. El objetivo era 24/30 y 15/18, respectivamente. Esta prueba no permite recomendar una publicación por mejora de precisión. El [CSV por pregunta](gemini-summit-0.1.54.csv) conserva todos los primeros intentos, incluidos los errores.

## Resultados

| Primera ejecución | Aciertos en plazo | Ingeniería | Ejecución | Contraste | Español | Inglés |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.1.53 · `6b5df4c` | 2/14 | 1/10 | 1/2 | 0/2 | 2/7 | 0/7 |
| 0.1.54 · `6de1de6` | 4/16 | 1/8 | 3/4 | 0/4 | 2/8 | 2/8 |
| Serie mixta | 6/30 | 2/18 | 4/6 | 0/6 | 4/15 | 2/15 |

Ambas tandas usaron `gemini-3.5-flash-lite`. Las preguntas y proyectos difieren entre versiones y la distribución de tareas cambió. Tras el segundo 503 consecutivo se hizo una pausa y se comprobó el presupuesto antes de retomar las preguntas pendientes con la siguiente versión. Los recuentos describen una prueba de desarrollo. Ni la comparación entre tramos ni la comparación con [field](validacion-gemini-field-0.1.52.md) aíslan el efecto de los cambios.

| Qué ocurrió con los 30 envíos | Casos |
| --- | ---: |
| Error 503 del proveedor, sin respuesta | 9 |
| El fragmento literal devuelto por el modelo no coincidió con la fuente | 5 |
| El lector rechazó una referencia o etiqueta dentro de un campo de texto | 2 |
| Las citas superaron los controles formales, pero el contenido falló | 7 |
| Incidencia en el traslado de la pregunta de prueba | 1 |
| Acierto con citas en los dos relojes | 6 |

Dos revisiones independientes coincidieron en las siete respuestas semánticamente correctas. En T08 el navegador de control convirtió dos espacios en uno dentro de un literal antes de rellenar la pregunta. La función separa por secuencias de espacios y el resultado es el mismo. Se asignó cero por la desviación del protocolo, se conservó el intento y se corrigió el instrumento. En este único caso se conservó la hora de creación de la fila en vez de la observación del guardado. Excluyendo T08 quedarían 6 aciertos de 29. Ninguno de los tres casos de dato ausente superó la rúbrica.

Los siete fallos con citas se pueden comprobar en el CSV. Por ejemplo, I10 ignoró una rama de una disyunción, T09 trató firmas repetidas como si el código exigiera personas distintas y E05 confundió dos niveles de redondeo. Una prueba que pasara todos los rechazos del lector sin resolver esos errores seguiría sin llegar al objetivo.

## Tiempo y consumo

Fueron 30 intentos, sin reintentos ni 429 y con un pico de tres solicitudes por minuto. El proveedor informó de 14.930 tokens de entrada en las respuestas que incluyeron consumo. Se contabilizaron también los intentos fallidos al controlar el presupuesto.

Sobre las 20 salidas guardadas con reloj externo observado, incluidos avisos y excluido T08, la mediana de búsqueda local fue de 13 ms, la del primer texto de 802,5 ms y la de respuesta interna completa de 1.499 ms. Entre Enviar y el guardado transcurrieron 1.610,5 ms de mediana y 4.635 ms en el percentil 95 por rango más próximo. T06 tardó 6.312 ms y también falló por contenido. Eliminar el límite de tiempo no sumaría aciertos.

## Recuperación local

Una reproducción posterior usa las preguntas originales y los mismos proyectos ficticios en un índice temporal. Se excluye T08. No se registraron los cuerpos de las peticiones reales. Las cifras de recuperación son una reconstrucción y pueden variar con los empates del buscador.

| Preguntas del tramo | Todos los pasajes mínimos | Coincidencias | Fragmentos de otros archivos |
| --- | ---: | ---: | ---: |
| 0.1.53 | 12/14 | 38/40 | 41/73 |
| 0.1.54 | 14/15 | 49/51 | 46/86 |
| Total | 26/29 | 87/91 | 87/159 |

Faltaron pasajes en I03, I08 y E03. El primer pasaje de código coincidía con una referencia esperada en 28 de 29 consultas. Un archivo fuera de los mínimos puede aportar contexto útil. El volumen de fragmentos adicionales aconseja medir su efecto con comparaciones sobre las mismas entradas y sin modificar los criterios.

En las 239 preguntas anteriores se mantuvo la cobertura de 29/29 en `field` y 192/210 en las demás baterías. En las 61 consultas de control que solo requerían código, las que recibieron notas bajaron de 49 a 20. Se comprueba cada caso contra la base previa para detectar pérdidas.

## Qué cambió

La búsqueda local ordena los pasajes de código por símbolo, archivo, operación y relación entre funciones. La aplicación distingue las notas de una decisión de los borradores y permite priorizar o excluir un archivo consultado para la siguiente pregunta. El filtro conserva las restricciones de la reunión. El documento de [contexto local](local-context-design.md) describe sus límites.

Las preguntas escritas independientes de longitud Estándar sobre Git y Markdown tienen un contrato específico. Gemini recibe las fuentes numeradas antes de la pregunta. Cada afirmación sobre la implementación debe citar código. Las decisiones requieren notas. La aplicación comprueba la referencia, un fragmento literal, los permisos y la revisión del archivo. Distingue la ausencia de evidencia de la propuesta y de su comprobación. La existencia de una cita válida no demuestra que la conclusión sea cierta.

La segunda compilación mejoró el tratamiento de los flujos interrumpidos y los errores recibidos dentro de un HTTP 200. Al leer una respuesta tiene en cuenta las negaciones, las flechas de transformación y los bloques de código. Pide resultados concretos para cada entrada y una comprobación independiente del cambio. Los diagnósticos guardan códigos de rechazo. No conservan el borrador rechazado para intentar adivinar después por qué lo escribió Gemini.

## Prueba y criterios

Se fijaron los tres proyectos ficticios y la [rúbrica](../src-tauri/tests/fixtures/technical-qa/summit/rubrica.md) antes de consultar Gemini. El ensayo usa la aplicación instalada, en modo Entrevista, sin captura, contexto previo ni adjuntos. Cada entrevista tiene un repositorio y una carpeta de Markdown creados para la prueba. Se verificaron los archivos y los permisos por reunión. Solo se envió cada pregunta una vez. Los evaluadores examinaron la respuesta y las líneas citadas sin ver tiempos ni consumo. La revisión de calidad es un juicio semántico asistido por modelos. No equivale a una certificación humana.

Se exige un resultado correcto y completo, citas verificables y menos de 5.000 ms tanto en el reloj interno como desde Enviar hasta guardar. El observador consulta SQLite cada 25 ms. El primer texto del proveedor puede ser JSON incompleto. Los errores de servicio, los avisos sin respuesta y los resultados tardíos conservan su lugar en el denominador.

## Reproducir sin consultar a Gemini

Desde la raíz del proyecto, el primer comando comprueba las referencias y vuelve a calcular la puntuación con los dictámenes guardados. El segundo reconstruye las búsquedas con el recuperador local. Los casos enviados pasan a ser ejemplos de regresión.

```sh
python3 -B src-tauri/tests/fixtures/technical-qa/score.py docs/gemini-summit-0.1.54.csv
cd src-tauri
cargo test --locked --offline --lib offline_technical_coverage -- --ignored --nocapture
```

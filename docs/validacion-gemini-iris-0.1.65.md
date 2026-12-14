# WhisperBuddy 0.1.65 y Gemini en la serie Iris

2026-12-14 · macOS Apple Silicon · Edición local firmada · `47d0671`

**5 de 30 respuestas fueron correctas, tuvieron citas suficientes y se guardaron en menos de cinco segundos** (16,7 %). En ingeniería cumplieron las tres condiciones **2 de 18** (11,1 %). Los objetivos eran 24/30 y 15/18. Sin límite de tiempo habrían pasado 11/30 y 5/18, respectivamente.

[Resultados por pregunta](gemini-iris-0.1.65.csv) · [Preguntas y fuentes sintéticas](../src-tauri/tests/fixtures/technical-qa/iris/) · [Rúbrica](../src-tauri/tests/fixtures/technical-qa/iris/rubrica.md)

## Resultados con Gemini 3.1 Flash-Lite

| Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|---:|
| Total | 30 | 11 | 15 | 5 |
| Ingeniería | 18 | 5 | 8 | 2 |
| Ejecución | 6 | 2 | 4 | 2 |
| Contraste | 6 | 4 | 3 | 1 |
| Español | 15 | 4 | 6 | 1 |
| Inglés | 15 | 7 | 9 | 4 |
| Proyecto A, casos Y | 10 | 5 | 3 | 2 |
| Proyecto B, casos Z | 10 | 4 | 6 | 2 |
| Proyecto C, casos A | 10 | 2 | 6 | 1 |
| Datos ausentes, subconjunto de ingeniería | 3 | 1 | 1 | 0 |
| Prueba solicitada, subconjunto de ingeniería | 6 | 2 | 2 | 1 |

En [Hiedra con la 0.1.64](validacion-gemini-hiedra-0.1.64.md) hubo seis respuestas correctas con citas y cuatro dentro del plazo. En Iris hubo once y cinco, respectivamente. **En ingeniería se mantuvieron los cinco aciertos con citas, pero los aciertos dentro del plazo bajaron de tres a dos.** Se pasó de razonamiento `LOW` a `MEDIUM`. También cambiaron las preguntas, los proyectos y la versión de la app. La comparación entre series no permite aislar el efecto del nivel de razonamiento.

Los 25 fallos del criterio conjunto se repartieron entre dos errores del servicio, tres avisos sin citas, 14 respuestas con errores de contenido o respaldo y seis respuestas correctas pero tardías. Las 15 consultas que terminaron a tiempo incluyen ocho respuestas incorrectas y dos avisos.

## Cómo se clasificaron las preguntas de ingeniería

La app envió 14 de las 18 preguntas de ingeniería por la ruta `engineering`. Una terminó en HTTP 503 y dos en avisos de verificación. De las 11 propuestas restantes, siete fallaron la revisión, tres fueron correctas pero tardías y solo Z10 alcanzó el objetivo. En Z10 la respuesta aplicó el tope de pago acumulado a los dos cargos y comprobó que la tarifa adicional fuera cero una vez alcanzado el límite.

Las otras cuatro siguieron la ruta de explicación del código (`code_trace`). Una superó la revisión y llegó a tiempo.

| Caso | Qué se pidió | Qué ocurrió |
|---|---|---|
| Y02 | Una regla para combinar ediciones simultáneas y representar conflictos | La petición terminó con HTTP 503. Se conoce la ruta elegida, pero falta la respuesta para juzgar su efecto. |
| Y09 | Adaptar la lectura y la escritura de una caché a la política de uso reciente | La respuesta expulsó B en la ejecución actual. Leer A no altera el orden de inserción y la clave expulsada es A. |
| A05 | Generalizar una progresión a dos semillas cualesquiera | Calculó la alternancia actual, la serie corregida con paso −3 y los resultados para cero y una celda. Se guardó en 3.738 ms. |
| A08 | Determinar si podía calcularse el percentil 95 real de octubre y dar el procedimiento | Identificó el máximo actual y ejemplificó el rango, pero omitió que faltaban eventos reales y qué hacer sin datos. |

En las otras dos mediciones sin registros, Y05 explicó correctamente cómo agrupar los reintentos de edición y calcular el porcentaje, pero se guardó en 13.001 ms. Z06 terminó con HTTP 503.

## Evidencia recuperada y respaldo de las respuestas

La reconstrucción sin red del JSON final encontró **154 de 157 referencias mínimas**. Cada una cabía en un pasaje citable. En 29 preguntas estaban todas las referencias previstas. De esas 29, dos terminaron sin respuesta, tres en avisos, 13 fallaron la revisión de contenido o citas y once la superaron.

En Z07 faltaron las tres referencias de `pautas/calendario.md`. El código devuelve verdadero cuando hay servicio semanal aunque se haya dado de baja la línea. La pauta vigente da prioridad a la baja. La respuesta identificó la discrepancia, pero citó solo el código para justificar la pauta. También afirmó que siempre se compara el tipo de excepción antes de aplicar el operador `||`. Cuando el operando izquierdo es verdadero se omite esa comparación.

De los 100 extractos recuperados, 24 procedían de archivos fuera de las referencias mínimas. En Z05, que preguntaba por cambios entre líneas de transporte, se citó la pauta de calendario para explicar un filtro que elimina los trayectos a pie. En A03 la respuesta calculó bien las cabeceras de una hoja de cálculo y luego usó una nota de traslado de fórmulas para afirmar que las columnas AA y AB estaban dentro de los límites A–Z.

En los 30 casos coincidieron el tamaño del cuerpo reconstruido y el número de pasajes con las medidas registradas por la app. Los diagnósticos conservan esas medidas sin guardar los cuerpos. La coincidencia no demuestra que los textos fueran idénticos.

## Errores de cálculo, diseño y formato

- **Estado inicial y estado corregido.** En A09 se afirmó que el rechazo de un valor negativo dejaba la fila en `[3,4,5]`. El programa ya había escrito el primer valor y dejaba `[8,4,5]`. La solución propuesta de validar antes de escribir sí conserva la fila original.
- **Coste del algoritmo.** En Z09 se presentó la ocupación corregida `[3,5,6,4]` como resultado actual. El bucle incluye el destino y devuelve `[3,5,9,6]`. La propuesta recorría cada tramo de cada viaje, sin garantizar el coste lineal solicitado.
- **Prueba de regresión.** En Z03 faltó la duración actual de −1.365 minutos. El ejemplo de las 23:59 a las 24:01 cubría dos minutos cuando se había pedido uno.
- **Referencias ambiguas.** En Z08, A06 y A10 se recibió HTTP 200 y la aplicación rechazó grupos numéricos entre corchetes (`inline_numeric_group`). El diagnóstico no permite determinar si eran listas de datos o intentos de citar. Se puntuó con cero el aviso que quedó en la app.

## El desacuerdo sobre la regla de ciclos en Y10

Los dos evaluadores iniciales coincidieron en 29 casos. En Y10 la respuesta acertó los cuatro resultados de una comprobación de ciclos entre recetas. Un evaluador consideró suficiente la distinción entre las visitas y la pila activa. El otro señaló que faltaba explicar cómo descartar en tiempo constante las recetas ya procesadas para garantizar coste lineal.

El tercer evaluador rechazó la respuesta por la atribución de una obligación adicional a la cita 3. La [nota aprobada](../src-tauri/tests/fixtures/technical-qa/iris/a.json) permite que dos ramas compartan una receta y exige rechazar los ciclos alcanzables desde la receta elegida. La respuesta atribuyó a la nota la exigencia de detectar también las dependencias compartidas de todo el grafo. Se mantuvo el arbitraje. Como Y10 se guardó en 3.532 ms, aceptarla habría elevado los aciertos conjuntos a 6/30 y 3/18 en ingeniería.

## Tiempo y consumo

| Medida | Casos | Mediana | Percentil 95 |
|---|---:|---:|---:|
| Petición completa en bytes | 30 | 3.219 | 4.546 |
| Contexto en bytes | 30 | 940 | 2.202 |
| Salida del modelo en bytes | 28 | 846 | 1.417 |
| Recuperación en ms | 30 | 17 | 26 |
| Hasta el primer fragmento en ms | 28 | 3.470,5 | 8.004 |
| Primer fragmento a fin interno en ms | 28 | 660,5 | 3.977 |
| Fin interno, incluidos errores, en ms | 30 | 4.463 | 9.245 |
| Enviar a guardado en ms | 28 | 4.777,5 | 9.364 |

De las seis respuestas correctas fuera de plazo, en Y03 y Z01 el primer fragmento ya llegó tarde. En Y04, Y05, Z04 y A02 el primer fragmento llegó antes de cinco segundos. Z04 y A02 se guardaron en 5.109 y 5.178 ms. Ambas ya superaban el límite en el reloj interno, con 5.005 y 5.028 ms. En Y05 transcurrieron 8.509 ms desde el primer fragmento hasta el fin interno.

Se usaron 32 de los 45 intentos reservados para Iris, con un máximo estimado de seis en 60 segundos y un tope de nueve. Se registraron 13.410 tokens de entrada en las 28 consultas con datos de consumo. No hubo errores 429. De los cuatro errores HTTP 503, dos fueron terminales y dos se recuperaron con un reintento automático cada uno. Y03 se guardó en 9.326 ms y Y07 en 8.865 ms.

## Método y comprobaciones de entrega

Se fijaron con SHA-256 las 30 preguntas inéditas, los criterios y las fuentes antes del primer envío. Cada proyecto tuvo una reunión de Entrevista sin grabación ni historial heredado. Se comprobaron los 64 archivos y los permisos del repositorio TypeScript y de la carpeta Markdown de cada proyecto. Solo se autorizaron las fuentes sintéticas correspondientes. Las respuestas esperadas y la rúbrica quedaron fuera del índice.

Se usó la app instalada con `gemini-3.1-flash-lite`, razonamiento `MEDIUM`, longitud Estándar y preguntas escritas. Se comprobó que las 30 preguntas coincidían con las originales. Dos evaluadores independientes revisaron los resultados y las 65 citas sin conocer versión, proveedor ni tiempos. Un tercero revisó solo Y10. Se mantuvo el primer resultado de cada pregunta, sin reintentos manuales.

La columna «A tiempo» exige menos de 5.000 ms tanto en el reloj interno como desde pulsar Enviar hasta observar el guardado completo, con sondeo cada 25 ms. Incluye la búsqueda, los reintentos y la generación. Los dos errores sin respuesta cuentan como fallos. El intervalo posterior al primer fragmento se calculó por pregunta antes de ordenar los valores. El percentil 95 corresponde al valor 29 de 30 o al 27 de 28.

Pasaron 520 pruebas de Rust y 193 de interfaz. Se omitieron 30 y una, respectivamente. Se verificaron las copias de seguridad de las tres sesiones sintéticas.

## Verificación local

Desde la raíz se pueden comprobar las fuentes y recalcular la puntuación a partir de los dictámenes registrados.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/score.py" docs/gemini-iris-0.1.65.csv
```

Para repetir la reconstrucción sin red, prepara una copia de `47d0671` con el [entorno de desarrollo](DEVELOPMENT.md) y añade la carpeta de la serie Iris junto a las otras baterías. Con las dependencias disponibles en local, ejecuta desde la raíz de esa copia lo siguiente.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
WB_TECHNICAL_MODEL=gemini-3.1-flash-lite WB_TECHNICAL_SUITE=iris \
  cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
```

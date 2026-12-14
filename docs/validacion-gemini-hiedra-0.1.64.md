# WhisperBuddy 0.1.64 y Gemini en la serie Hiedra

2026-12-14 · macOS Apple Silicon · Edición local firmada · `0aeee32`

**4 de 30 respuestas fueron correctas, tuvieron citas suficientes y se guardaron en menos de cinco segundos** (13,3 %). En ingeniería cumplieron las tres condiciones **3 de 18** (16,7 %). Los objetivos eran 24/30 y 15/18. Sin límite de tiempo habrían pasado 6/30 y 5/18, respectivamente.

[Resultados por pregunta](gemini-hiedra-0.1.64.csv) · [Preguntas y fuentes sintéticas](../src-tauri/tests/fixtures/technical-qa/hiedra/) · [Rúbrica](../src-tauri/tests/fixtures/technical-qa/hiedra/rubrica.md)

## Resultados con Gemini 3.1 Flash-Lite

| Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|---:|
| Total | 30 | 6 | 22 | 4 |
| Ingeniería | 18 | 5 | 13 | 3 |
| Ejecución | 6 | 0 | 4 | 0 |
| Contraste | 6 | 1 | 5 | 1 |
| Español | 15 | 2 | 10 | 2 |
| Inglés | 15 | 4 | 12 | 2 |
| Proyecto A, casos V | 10 | 3 | 7 | 2 |
| Proyecto B, casos W | 10 | 1 | 8 | 1 |
| Proyecto C, casos X | 10 | 2 | 7 | 1 |
| Datos ausentes, subconjunto de ingeniería | 3 | 0 | 3 | 0 |
| Prueba solicitada, subconjunto de ingeniería | 6 | 1 | 4 | 1 |

En [Faro con la 0.1.63](validacion-gemini-faro-0.1.63.md) hubo 12/30 aciertos conjuntos y 6/18 en ingeniería. En Hiedra se perdieron ocho y tres aciertos, respectivamente. Cambiaron los proyectos, las preguntas y la disponibilidad del servicio. La diferencia entre series no permite atribuir la caída a un cambio concreto de la aplicación.

De las 26 preguntas que quedaron fuera del objetivo, cuatro se quedaron sin respuesta, 20 recibieron respuestas con errores de contenido o citas y dos recibieron respuestas correctas pero tardías. En Faro la app había rechazado ocho respuestas por referencias incrustadas o grupos numéricos ambiguos. En Hiedra las 26 respuestas guardadas pasaron la comprobación de formato. De ellas, **18 llegaron a tiempo y aun así fallaron la revisión**.

## Qué ocurrió en las 18 preguntas de ingeniería

La app clasificó 13 como peticiones de ingeniería (`engineering`). Dos acabaron en un 503 y 11 generaron propuestas. De esas propuestas, siete fallaron la revisión, una fue correcta pero tardía y tres cumplieron el objetivo.

Las otras cinco siguieron la ruta de explicación del código (`code_trace`) aunque requerían un cambio o una fórmula general. Cuatro llegaron a tiempo y fallaron la revisión. Solo X04 resolvió bien el problema, a los 24.859 ms.

| Caso | Qué se pidió | Qué ocurrió |
|---|---|---|
| W04 | Calcular el ancho mínimo de un tejido con dos bordes | Atribuyó a la pauta tres anchos de 20 puntos antes de dar los valores corregidos de 14, 14 y 20. |
| W05 | Intercambiar direcciones al invertir una fila | El cambio produjo `IOPOID` en la respuesta. El intercambio simultáneo da `DIDOPI`. |
| W09 | Transformar coordenadas para girar un rectángulo | Describió la transposición actual. Faltó la nota que exigía el giro horario. |
| X04 | Corregir la mezcla de tres canales | Explicó cómo sumar antes de limitar la amplitud y calculó bien ambas salidas. |
| X06 | Derivar dos intervalos que sumaran un pulso | Acertó los dos pares corregidos, pero afirmó que los originales incumplían la suma. Ambos sumaban 600 ms. |

Los errores también aparecieron cuando la app eligió la ruta de ingeniería y recuperó las referencias necesarias.

- **Cálculo.** En V03 se propuso iniciar una ráfaga al superar cuatro segundos desde la primera foto. Al aplicar esa regla se agrupó el segundo 14 con el 9, aunque habían transcurrido cinco segundos. El resultado correcto era tres ráfagas.
- **Prueba de regresión.** En X08 la respuesta calculó que el eco reaparecía en la última muestra con amplitud 0,25 y presentó ese resultado como la salida esperada de la prueba. La nota exigía una sola copia retardada. La última muestra debía valer cero.
- **Mediciones sin registros.** V09 devolvió cero en ausencia de sitios elegibles. W02 omitió excluir los tiempos nulos antes de calcular la mediana. En X05 faltó filtrar por julio en UTC y se citó el código para justificar una condición de la pauta.

## Qué llegó al modelo y qué se citó

En la reconstrucción sin red del JSON enviado a Gemini aparecieron **135 de 139 referencias mínimas**. Cada una cabía en un pasaje citable. En 28 de las 30 peticiones estaban todas las referencias previstas. De esas 28, cuatro acabaron sin respuesta, 18 fallaron la revisión y seis la superaron. Los dos casos incompletos también fallaron la revisión.

- En W09 faltaban tres referencias de `pautas/giro.md`. El código explicaba las filas `AD, BE, CF`. La pauta pedía `DA, EB, FC`.
- En W10 faltaba la división con redondeo hacia abajo de `pitch` en `studio/interval.ts`. Esa operación explica por qué el llamador genera las filas 2, 4, 6 y 8 al distribuir cuatro aumentos en once filas.

De los 81 extractos, diez procedían de archivos fuera de las referencias mínimas. En V08 la respuesta acertó las tres horas locales, pero citó una regla de longitud geográfica para justificar el cálculo horario. En X02 devolvió las cuatro notas musicales correctas. Citó la tabla de nombres de `scale.ts` y dejó fuera la línea que consulta la tabla por índice.

En los 30 casos coincidieron el tamaño de la petición reconstruida y el número de pasajes con las medidas registradas por la app. Los diagnósticos conservan esas medidas sin guardar los cuerpos. La coincidencia no demuestra que los textos fueran idénticos.

## El desacuerdo sobre la unidad en V07

Los dos evaluadores iniciales coincidieron en 29 casos. En V07 la respuesta sumó correctamente las distancias originales hasta 32. Después omitió los pares que contenían un valor nulo, conservó el cero y obtuvo 7. Un evaluador consideró imprescindible indicar la unidad en el texto. El otro aceptó el resultado. El tercer evaluador confirmó el acierto porque la cuarta cita, en la [nota de la ruta](../src-tauri/tests/fixtures/technical-qa/hiedra/a.json), establece que las distancias se miden en metros. Se conservó su decisión. Rechazar V07 habría dejado 3/30 en total y 2/18 en ingeniería dentro del plazo.

## Tiempo y consumo

| Medida | Casos | Mediana | Percentil 95 |
|---|---:|---:|---:|
| Petición completa en bytes | 30 | 3.003,5 | 3.659 |
| Contexto en bytes | 30 | 733 | 1.547 |
| Salida del modelo en bytes en respuestas guardadas | 26 | 963 | 1.474 |
| Recuperación en ms | 30 | 16 | 47 |
| Hasta el primer fragmento en ms | 26 | 1.429 | 14.266 |
| Primer fragmento a fin interno en ms | 26 | 809,5 | 1.289 |
| Fin interno, incluidos errores, en ms | 30 | 2.321,5 | 14.894 |
| Enviar a guardado en ms | 26 | 2.434,5 | 15.007 |

Las dos respuestas correctas fuera de plazo, V10 y X04, tardaron 15.007 y 24.859 ms en guardarse. El primer fragmento llegó a los 14.266 y 24.100 ms. V06 y X07 también se guardaron tarde y fallaron la revisión.

Se usaron 31 de los 45 intentos reservados para Hiedra, con un máximo estimado de seis en 60 segundos y un tope de nueve. Se registraron 10.222 tokens de entrada en las 26 respuestas con datos de consumo. No hubo errores 429.

- W01, W07 y X09 terminaron con HTTP 503. X05 se recuperó de un 503 con un reintento automático y se guardó en 4.899 ms.
- V01 recibió HTTP 200 y 140 bytes de salida del modelo. La transmisión quedó incompleta a los 7.419 ms. La app registró `incomplete_stream` y no guardó una respuesta.

## Piloto independiente de disponibilidad con Gemini 3.5 Flash-Lite

El piloto Greda se interrumpió tras cuatro preguntas y cinco intentos con `gemini-3.5-flash-lite` y razonamiento `LOW`. Dos peticiones agotaron la espera de 45 segundos. De las dos respuestas guardadas, una tardó 2.025 ms y la otra 16.562 ms. La segunda requirió un reintento tras un 503 dentro de una transmisión que comenzó con HTTP 200. La serie incompleta quedó sin puntuación de calidad y fuera del recuento de Hiedra.

## Método y comprobaciones de entrega

Se fijaron con SHA-256 las 30 preguntas inéditas, los criterios y las fuentes antes del primer envío. Cada proyecto tuvo una reunión de Entrevista sin grabación ni historial heredado. Se comprobaron los 63 archivos y los permisos del repositorio TypeScript y de la carpeta Markdown de cada proyecto. Solo se autorizaron las fuentes sintéticas correspondientes. Las respuestas esperadas y la rúbrica quedaron fuera del índice.

Se usó la app instalada con `gemini-3.1-flash-lite`, razonamiento `LOW`, longitud Estándar y preguntas escritas. Se comprobó que las 30 preguntas coincidían con las originales. Dos evaluadores independientes revisaron las respuestas y sus 63 citas sin conocer versión, proveedor ni tiempos. Un tercero revisó solo V07. Se mantuvo el primer resultado de cada pregunta, sin reintentos manuales.

La columna «A tiempo» exige menos de 5.000 ms tanto en el reloj interno como desde pulsar Enviar hasta observar el guardado completo, con sondeo cada 25 ms. Incluye la búsqueda, los reintentos y la generación. Los cuatro errores sin respuesta cuentan como fallos. El intervalo posterior al primer fragmento se calculó por pregunta antes de ordenar los valores. El percentil 95 corresponde al valor 29 de 30 o al 25 de 26.

Pasaron 517 pruebas de Rust y 193 de interfaz. Se omitieron 30 y una, respectivamente. Se verificaron las copias de las sesiones sintéticas, se retiraron las reuniones de prueba y se comprobó la integridad de la biblioteca previa y las preferencias.

## Verificación local

Desde la raíz se pueden comprobar las fuentes y recalcular la puntuación a partir de los dictámenes registrados.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/score.py" docs/gemini-hiedra-0.1.64.csv
```

Para repetir la reconstrucción sin red, prepara una copia de `0aeee32` con el [entorno de desarrollo](DEVELOPMENT.md) y añade la carpeta de la serie Hiedra junto a las otras baterías. Con las dependencias disponibles en local, ejecuta desde la raíz de esa copia lo siguiente.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
WB_TECHNICAL_MODEL=gemini-3.1-flash-lite WB_TECHNICAL_SUITE=hiedra \
  cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
```

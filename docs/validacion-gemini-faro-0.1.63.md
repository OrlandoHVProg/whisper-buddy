# WhisperBuddy 0.1.63 y Gemini en la serie Faro

2026-12-14 · macOS Apple Silicon · Edición local firmada · `c7ffd42`

**27 de 30 consultas terminaron en menos de cinco segundos. Solo 12 de 30 dieron una respuesta correcta con citas en ese plazo** (40 %). Las 18 preguntas de ingeniería terminaron a tiempo y seis superaron la revisión (33,3 %). Los objetivos eran 24/30 y 15/18. Sin límite de tiempo habría pasado una respuesta más, hasta 13/30 en total.

[Resultados por pregunta](gemini-faro-0.1.63.csv) · [Preguntas y fuentes sintéticas](../src-tauri/tests/fixtures/technical-qa/faro/) · [Rúbrica](../src-tauri/tests/fixtures/technical-qa/faro/rubrica.md)

## Resultados con Gemini 3.1 Flash-Lite

| Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|---:|
| Total | 30 | 13 | 27 | 12 |
| Ingeniería | 18 | 6 | 18 | 6 |
| Ejecución | 6 | 2 | 5 | 2 |
| Contraste | 6 | 5 | 4 | 4 |
| Español | 15 | 8 | 13 | 7 |
| Inglés | 15 | 5 | 14 | 5 |
| Proyecto A, casos P | 10 | 4 | 10 | 4 |
| Proyecto B, casos Q | 10 | 5 | 9 | 4 |
| Proyecto C, casos R | 10 | 4 | 8 | 4 |
| Datos ausentes, subconjunto de ingeniería | 3 | 0 | 3 | 0 |
| Prueba solicitada, subconjunto de ingeniería | 5 | 0 | 5 | 0 |

De los 18 casos que quedaron fuera del objetivo, ocho terminaron en avisos sin citas, nueve contenían errores de contenido o respaldo y uno fue correcto pero tardío. Los tres grupos se cuentan por separado.

## Por qué hubo ocho avisos sin citas

La app rechazó siete respuestas por grupos de números entre corchetes en P01, P02, Q03, Q10, R02, R04 y R07. El diagnóstico `inline_numeric_group` identifica un formato ambiguo. Una lista de índices o coordenadas puede tener el mismo aspecto que un grupo de citas. Los registros no permiten determinar qué representaban los números ni si la respuesta descartada habría sido correcta.

En Q01 la app detectó una referencia incrustada en el texto y registró `inline_reference`. Las ocho solicitudes recibieron HTTP 200. En los ocho casos se evaluó el aviso que quedó en la app y se asignó cero. Siete de esos avisos llegaron en menos de cinco segundos.

## Qué falló en las soluciones de ingeniería

Cinco de las 18 preguntas de ingeniería terminaron en uno de esos avisos. De las otras 13, siete fallaron la revisión.

- **Datos ausentes.** En P08 faltaron los filtros de ciclos completados en febrero UTC y el tratamiento del denominador cero. En Q05 la respuesta afirmó que faltaba el campo de fecha pese a que la cita incluía `fin`. Faltaban los registros reales. En R06 el método omitió excluir los retrasos nulos, delimitar mayo en UTC y pasar de segundos a minutos.
- **Pruebas solicitadas.** En P07 se pidió un ejemplo mínimo para detectar el emparejamiento incorrecto de calcetines. Las dos pruebas usaban seis calcetines cuando bastaban dos distintos. En R10 la respuesta dio dos resultados incompatibles para el mismo ejemplo. Q01, Q10 y R04 terminaron en avisos.
- **Restricciones.** En P10 faltó explicar qué elemento elige el código actual al comparar las horas locales. En Q04 el resultado numérico era correcto, pero filtrar la colección y recorrerla otra vez para reducirla incumplía el requisito de una sola pasada.

## P04 y la interpretación de la cita 4

P04 pedía explicar las etiquetas generadas por `bagLabel`. La respuesta conservó los ceros iniciales, calculó las sumas ponderadas 9 y 22 y devolvió correctamente `023-1` y `071-8`. Se guardó en 2.945 ms.

La respuesta también afirmó que se aplicaba una regla de rendimiento de secado identificada como `S4.1` y a continuación dijo que esa regla era ajena a la generación de etiquetas. La clave interna `S4.1` corresponde al primer pasaje de la cuarta fuente. La [nota de secado](../src-tauri/tests/fixtures/technical-qa/faro/a.json) define una medida de kilogramos por hora. La nota carece de una regla con ese nombre y no respalda su aplicación a `bagLabel`.

Fue el único desacuerdo entre los dos evaluadores iniciales. Uno leyó la segunda frase como una rectificación explícita y aceptó la solución. El otro consideró contradictoria la atribución. El tercer evaluador rechazó la respuesta por la atribución sin respaldo y la contradicción. La puntuación conserva ese arbitraje.

**Si se aceptara P04, pasarían 14/30 la revisión de calidad y 13/30 el criterio conjunto.** El resultado de ingeniería seguiría en 6/18 porque P04 era una pregunta de ejecución. La interpretación alternativa tampoco alcanzaría los umbrales.

## Qué evidencia llegó al contexto

La reconstrucción sin red encontró **120 de 120 referencias mínimas en el JSON final de las 30 peticiones**. Cada referencia cabía en un solo pasaje citable. De los 96 extractos, 19 procedían de archivos fuera de las referencias mínimas. Pueden aportar evidencia adicional, aunque en P04 una de esas fuentes introdujo una regla ajena al cálculo.

En las 30 peticiones coincidieron el tamaño del cuerpo reconstruido y el número de pasajes con los valores registrados por la aplicación. La app conserva medidas de diagnóstico sin guardar los cuerpos. Esa coincidencia no demuestra que los textos reconstruidos fueran idénticos a los originales. La cobertura mide si las líneas necesarias estaban disponibles. La revisión de la respuesta comprueba si el modelo las interpretó y citó correctamente.

## Tiempo y consumo

| Medida | Mediana | Percentil 95 |
|---|---:|---:|
| Petición completa en bytes | 3.300 | 4.176 |
| Contexto en bytes | 826 | 1.534 |
| Salida del modelo en bytes | 937 | 1.341 |
| Recuperación en ms | 16 | 20 |
| Hasta el primer fragmento en ms | 1.413 | 4.950 |
| Primer fragmento a fin interno en ms | 755,5 | 1.181 |
| Fin interno en ms | 2.166 | 5.584 |
| Enviar a guardado en ms | 2.263 | 5.681 |

En Q09 el reloj interno marcó 4.897 ms y el guardado se observó a los 5.012 ms. Fue la única respuesta correcta fuera de plazo. En R02 el primer fragmento tardó 13.699 ms y el aviso se guardó a los 14.629 ms. R03 terminó en 5.681 ms y dio por válida la publicación de una ficha con foto que aún no tenía la revisión exigida.

Se usaron 30 de los 45 intentos reservados para Faro, con un máximo estimado de seis en una ventana de 60 segundos y un tope de nueve. Las 30 solicitudes recibieron HTTP 200 al primer intento, sin errores de servicio ni respuestas truncadas. Se registraron 13.342 tokens de entrada.

## Método y comprobaciones de entrega

Se fijaron con SHA-256 las 30 preguntas inéditas, los criterios y las fuentes antes del primer envío. Cada proyecto tuvo una reunión de Entrevista sin grabación ni historial heredado. Se comprobaron los 63 archivos del índice y los permisos del repositorio TypeScript y de la carpeta Markdown de cada proyecto. Solo se autorizaron las fuentes sintéticas de la reunión. Las respuestas esperadas y la rúbrica quedaron fuera del índice.

Se usó la app instalada con `gemini-3.1-flash-lite`, razonamiento `LOW`, longitud Estándar y preguntas escritas. Se verificó que las 30 preguntas guardadas coincidieran con las originales. Se puntuó la primera respuesta completa, sin reintentos manuales. Dos evaluadores independientes revisaron los resultados y las 58 citas sin conocer versión, proveedor ni tiempos. Coincidieron en 29 casos. Un tercer evaluador revisó solo P04.

La columna «A tiempo» incluye respuestas erróneas y avisos. Exige menos de 5.000 ms tanto en el reloj interno como desde pulsar Enviar hasta observar el guardado completo, con sondeo cada 25 ms. El intervalo posterior al primer fragmento se calculó por pregunta antes de ordenar los valores. El percentil 95 corresponde al valor 29 de los 30 ordenados.

Pasaron 514 pruebas de Rust y 193 de interfaz. Se omitieron 30 y una, respectivamente. Se verificaron las copias de seguridad de las tres sesiones sintéticas, se retiraron las sesiones de prueba y se comprobó la integridad de la biblioteca previa.

## Verificación local

Desde la raíz del proyecto se pueden comprobar las fuentes y recalcular la puntuación a partir de los dictámenes registrados.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/score.py" docs/gemini-faro-0.1.63.csv
```

Para repetir la reconstrucción sin red, prepara una copia de `c7ffd42` con el [entorno de desarrollo](DEVELOPMENT.md) y añade la carpeta de la serie Faro junto a las otras baterías. Con las dependencias disponibles en local, ejecuta desde la raíz de esa copia lo siguiente.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
WB_TECHNICAL_MODEL=gemini-3.1-flash-lite WB_TECHNICAL_SUITE=faro \
  cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
```

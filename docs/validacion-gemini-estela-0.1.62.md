# WhisperBuddy 0.1.62 y Gemini en la serie Estela

2026-12-14 · macOS Apple Silicon · Edición local firmada · `e0eb93d`

**29 de 30 consultas terminaron en menos de cinco segundos. Solo 11 de 30 dieron una respuesta correcta con citas en ese plazo** (36,7 %). Las 18 preguntas de ingeniería terminaron a tiempo y seis superaron la revisión (33,3 %). Los objetivos eran 24/30 y 15/18. Eliminar el límite de tiempo no habría añadido ningún acierto.

[Resultados por pregunta](gemini-estela-0.1.62.csv) · [Preguntas y fuentes sintéticas](../src-tauri/tests/fixtures/technical-qa/estela/) · [Rúbrica](../src-tauri/tests/fixtures/technical-qa/estela/rubrica.md)

## Resultados con Gemini 3.1 Flash-Lite

| Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|---:|
| Total | 30 | 11 | 29 | 11 |
| Ingeniería | 18 | 6 | 18 | 6 |
| Ejecución | 6 | 2 | 5 | 2 |
| Contraste | 6 | 3 | 6 | 3 |
| Español | 15 | 5 | 15 | 5 |
| Inglés | 15 | 6 | 14 | 6 |
| Proyecto A, casos M | 10 | 3 | 9 | 3 |
| Proyecto B, casos N | 10 | 4 | 10 | 4 |
| Proyecto C, casos O | 10 | 4 | 10 | 4 |
| Datos ausentes, subconjunto de ingeniería | 3 | 1 | 3 | 1 |
| Prueba solicitada, subconjunto de ingeniería | 5 | 1 | 5 | 1 |

En 29 consultas la app aceptó formalmente las citas. De esas respuestas, 18 fallaron la revisión de contenido o respaldo. En la consulta restante, N09, la app detectó una referencia incrustada en el texto y mostró un aviso sin citas. Los 19 fallos se mantuvieron en el denominador.

## Dónde fallaron las respuestas

- **Ejecución del código.** En M01 la respuesta ignoró que una orden interrumpía el recorrido antes de los dos últimos movimientos. En M03 propuso una corrección válida, pero calculó mal la salida actual con un resto negativo. En O04 acertó la secuencia y explicó mal por qué `??` conserva la cadena vacía.
- **Propuestas y pruebas.** En M04 la app trató una petición de diseño como una pregunta de ejecución. La respuesta conservó duplicados y omitió el algoritmo lineal solicitado. En M09 atribuyó al acuerdo la exigencia de una búsqueda en anchura que la nota no imponía. En M10 volvió a tomar el valor absoluto del saldo en lugar de sumar la magnitud de cada movimiento. Solo N06 superó la revisión entre los cinco casos que pedían una prueba.
- **Datos ausentes.** M07 reconoció que faltaban registros y explicó el cálculo por kilómetro y el tratamiento del denominador cero. N04 omitió la ausencia de rondas observadas y la semana en UTC. O09 tampoco señaló que faltaban datos y dio un método en milisegundos cuando se pedían segundos.

## N10 y la interpretación de una clave interna

N10 pedía corregir la clasificación de seis puntuaciones con empates. La respuesta dio la secuencia actual, calculó correctamente los puestos `1, 1, 3, 4, 4, 6`, propuso una sola pasada y resolvió la entrada vacía. Se guardó en 3.071 ms.

Fue el único desacuerdo entre los dos evaluadores iniciales. Uno consideró insuficiente la explicación de que la implementación actual devuelve el índice más uno incluso en los empates. El otro aceptó la solución. El tercer evaluador la rechazó por presentar la fórmula como «Rule S2.1».

La [nota aprobada de N10](../src-tauri/tests/fixtures/technical-qa/estela/b.json) respalda la fórmula y la cita 2 apunta al pasaje correcto. `S2.1` identifica internamente el primer pasaje de la segunda fuente. La nota carece de una regla con ese nombre. La respuesta trasladó la clave al texto y permitió interpretarla como una denominación oficial. La app la dejó pasar pese a reservar las claves para el campo de referencias.

La puntuación conserva el arbitraje previsto en la rúbrica. **Si se aceptara N10 al interpretar la etiqueta como una referencia redundante, el resultado sería 12/30 en total y 7/18 en ingeniería.** Aun así faltarían 12 aciertos para alcanzar el objetivo general y ocho para el de ingeniería.

## Qué evidencia llegó al contexto

Al reconstruir las peticiones sin red se encontraron **102 de 104 referencias mínimas** en el JSON final. En 29 de los 30 casos estaban todas. Los 100 extractos dieron lugar a 100 pasajes citables. De ellos, 23 procedían de archivos fuera de las referencias mínimas. Algunos podían aportar contexto adicional. En O07 y O10 se citaron pasajes sobre otras operaciones.

En M06 faltaron las dos referencias de `clean/grid.ts` necesarias para explicar la inversión de las columnas en las filas impares. La respuesta citó la importación sin acreditar el cálculo del auxiliar. En los 29 casos con evidencia completa hubo 11 aciertos, 17 respuestas con citas que fallaron la revisión y un aviso.

En los 30 casos coincidieron el tamaño del cuerpo reconstruido y el número de pasajes con los valores registrados por la aplicación. Los registros de diagnóstico conservan medidas, sin guardar los cuerpos. Esa coincidencia no demuestra que los textos reconstruidos fueran idénticos a los originales.

## Tiempo y consumo

| Medida | Mediana | Percentil 95 |
|---|---:|---:|
| Petición completa en bytes | 3.927 | 5.410 |
| Contexto en bytes | 833,5 | 1.790 |
| Salida del modelo en bytes | 729 | 1.087 |
| Recuperación en ms | 18 | 39 |
| Hasta el primer fragmento en ms | 1.176 | 2.583 |
| Primer fragmento a fin interno en ms | 980,5 | 3.617 |
| Fin interno en ms | 2.547,5 | 4.648 |
| Enviar a guardado en ms | 2.633 | 4.742 |

La única consulta fuera de plazo fue M06. El primer fragmento llegó en 829 ms. Transcurrieron otros 4.694 ms hasta el fin interno y se observó el guardado a los 5.633 ms. Esta respuesta también falló la revisión de contenido y citas.

Se usaron 30 de los 45 intentos reservados para Estela, con un máximo estimado de seis en una ventana de 60 segundos y un tope de nueve. Las 30 solicitudes recibieron HTTP 200 al primer intento, sin errores de servicio ni respuestas truncadas. Se registraron 15.848 tokens de entrada.

## Método y comprobaciones de entrega

Se fijaron con SHA-256 las 30 preguntas inéditas, los criterios y las fuentes antes del primer envío. Cada proyecto tuvo una reunión de Entrevista sin grabación ni historial heredado. Se comprobaron los 63 archivos del índice y los permisos del repositorio TypeScript y de la carpeta Markdown de cada proyecto. Solo se autorizaron las fuentes sintéticas de la reunión. Las respuestas esperadas y la rúbrica quedaron fuera del índice.

Se usó la app instalada con `gemini-3.1-flash-lite`, razonamiento `MINIMAL`, longitud Estándar y preguntas escritas. Se verificó que las 30 preguntas guardadas coincidieran con las originales. Se puntuó la primera respuesta completa, sin reintentos manuales. Dos evaluadores independientes revisaron los resultados y las 72 citas sin conocer versión, proveedor ni tiempos. Coincidieron en 29 casos. Un tercer evaluador revisó solo N10.

La columna «A tiempo» incluye respuestas erróneas y avisos. Exige menos de 5.000 ms tanto en el reloj interno como desde pulsar Enviar hasta observar el guardado completo, con sondeo cada 25 ms. El intervalo posterior al primer fragmento se calculó por pregunta antes de ordenar los valores. El percentil 95 corresponde al valor 29 de los 30 ordenados.

Pasaron 505 pruebas de Rust y 193 de interfaz. Se omitieron 30 y una, respectivamente. Se verificaron las copias de seguridad de las tres sesiones sintéticas, se retiraron las sesiones de prueba y se comprobó la integridad de la biblioteca previa.

## Verificación local

Desde la raíz del proyecto se pueden comprobar las fuentes y recalcular la puntuación a partir de los dictámenes registrados.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/score.py" docs/gemini-estela-0.1.62.csv
```

Para repetir la reconstrucción sin red, prepara una copia de `e0eb93d` con el [entorno de desarrollo](DEVELOPMENT.md) y añade la carpeta de la serie Estela junto a las otras baterías. Con las dependencias disponibles en local, ejecuta desde la raíz de esa copia lo siguiente.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
WB_TECHNICAL_MODEL=gemini-3.1-flash-lite WB_TECHNICAL_SUITE=estela \
  cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
```

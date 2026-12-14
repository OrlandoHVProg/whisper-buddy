# WhisperBuddy 0.1.61 y Gemini en la serie Delta

2026-12-14 · macOS Apple Silicon · Edición local firmada · `d947caf`

**10 de 30 respuestas fueron correctas, estuvieron respaldadas por citas y llegaron en menos de cinco segundos** (33,3 %). En ingeniería cumplieron los tres requisitos 6 de 18 (33,3 %). Los objetivos eran 24/30 y 15/18. Sin límite de tiempo habrían pasado 16/30 en total y 10/18 en ingeniería.

[Resultados por pregunta](gemini-delta-0.1.61.csv) · [Preguntas y fuentes sintéticas](../src-tauri/tests/fixtures/technical-qa/delta/) · [Rúbrica](../src-tauri/tests/fixtures/technical-qa/delta/rubrica.md) · [Ajustes técnicos](ajustes-gemini-0.1.61.md)

## Resultados con Gemini 3.1 Flash-Lite

| Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|---:|
| Total | 30 | 16 | 19 | 10 |
| Ingeniería | 18 | 10 | 12 | 6 |
| Ejecución | 6 | 4 | 4 | 3 |
| Contraste | 6 | 2 | 3 | 1 |
| Español | 15 | 9 | 13 | 8 |
| Inglés | 15 | 7 | 6 | 2 |
| Proyecto A, casos J | 10 | 5 | 7 | 3 |
| Proyecto B, casos K | 10 | 3 | 7 | 2 |
| Proyecto C, casos L | 10 | 8 | 5 | 5 |
| Datos ausentes, subconjunto de ingeniería | 3 | 3 | 2 | 2 |

En [Boreal con la 0.1.60](validacion-gemini-boreal-0.1.60.md) hubo 6/18 soluciones de ingeniería correctas con citas y cuatro dentro del plazo. En Delta hubo diez y seis, respectivamente. El total de aciertos conjuntos bajó de 11/30 a 10/30. Cambiaron las preguntas y los proyectos, así que los resultados de ambas series no permiten atribuir la diferencia a un ajuste concreto.

Las tres preguntas sobre mediciones sin registros reales recibieron una respuesta correcta. J06 distinguió el máximo del percentil 90 solicitado. K07 agrupó los kilos de papel por día antes de tomar el máximo. L09 explicó el porcentaje de portadas manuales y qué hacer sin observaciones. K07 se guardó en 5.118 ms y quedó fuera del plazo.

## Qué impidió alcanzar el objetivo

- **Dos avisos sin citas.** La app rechazó una referencia incrustada en J09 y un grupo numérico entre corchetes en K01. El registro no permite saber si el grupo era una lista de datos o un intento de citar.
- **Doce respuestas con citas fallaron la revisión.** En J02 la prueba propuesta contradecía el resultado calculado. En J07 el cambio podía borrar letras al retirar la sangría y una cita remitía a comentarios. En K02 se excluyó el 80 % exacto pese al umbral inclusivo de la norma. En L07 se atribuyó al programa la regla del acuerdo, aunque el operador `??` conserva la cadena vacía.
- **Seis respuestas correctas llegaron tarde.** Fueron J04, J10, K07, L02, L06 y L08. Cuatro eran soluciones de ingeniería.

Al reconstruir las peticiones sin red se encontraron **68 de 69 referencias mínimas** en el JSON final. En 29 de los 30 casos estaban todas. En J08 faltó la definición de `bounds` que ordena los extremos de la selección. La respuesta omitió esa cita y calculó mal la cadena resultante. De los 72 extractos recuperados, 11 procedían de archivos fuera de las referencias mínimas. Pueden aportar evidencia adicional o distraer al modelo.

El tamaño del cuerpo y el número de pasajes coincidieron con los registros de la app en los 30 casos. Los registros de diagnóstico conservan medidas, sin guardar los cuerpos. Esa coincidencia no demuestra que los textos reconstruidos fueran idénticos a los originales.

## Tiempo y consumo

| Medida | Mediana de los 30 casos | Percentil 95 | Mediana a tiempo, 19 casos | Mediana tardía, 11 casos |
|---|---:|---:|---:|---:|
| Petición completa en bytes | 3.340 | 4.042 | 3.339 | 3.452 |
| Contexto en bytes | 630,5 | 1.139 | 530 | 682 |
| Salida del modelo en bytes | 687,5 | 1.313 | 686 | 689 |
| Recuperación en ms | 13 | 33 | 13 | 13 |
| Hasta el primer fragmento en ms | 4.108 | 6.324 | 2.888 | 5.265 |
| Primer fragmento a fin interno en ms | 514 | 837 | 519 | 454 |
| Fin interno en ms | 4.376,5 | 6.953 | 3.299 | 5.585 |
| Enviar a guardado en ms | 4.469 | 7.041 | 3.406 | 5.675 |

**En siete de las once respuestas tardías ya habían transcurrido cinco segundos cuando llegó el primer fragmento.** La diferencia entre grupos se concentró en esa espera. El tamaño mediano de la salida varió solo tres bytes. Tras el primer fragmento, la mediana hasta completar la respuesta fue incluso menor en el grupo tardío. En J04 el primer fragmento tardó 22.253 ms y la respuesta se guardó a los 22.701 ms. Los tiempos del cliente no permiten separar la espera del proveedor, el procesamiento y la red.

En K04 y K06 el reloj interno quedó por debajo de cinco segundos, pero el guardado se observó en 5.038 y 5.011 ms. Ambas respuestas también fallaron la revisión de contenido.

Se usaron 32 de los 45 intentos reservados para Delta, con un máximo estimado de seis en una ventana de 60 segundos y un tope de nueve. Se registraron 12.329 tokens de entrada. No hubo errores 429. Los dos errores HTTP 503 se recuperaron con un reintento automático por pregunta. J01 fue correcta y se guardó en 4.873 ms. J08 se guardó en 5.675 ms.

## Método

Se fijaron con SHA-256 las 30 preguntas inéditas, los criterios y las fuentes antes del primer envío. Cada proyecto tuvo una reunión de Entrevista sin grabación ni historial heredado. Se comprobaron los 58 archivos del índice y los permisos del repositorio TypeScript y de la carpeta Markdown de cada proyecto. Solo se autorizaron las fuentes sintéticas de la reunión. Las respuestas esperadas y la rúbrica quedaron fuera del índice.

Se usó la app instalada con `gemini-3.1-flash-lite`, razonamiento `LOW`, longitud Estándar y preguntas escritas. Se verificó que las 30 preguntas guardadas coincidieran con las originales. Se puntuó la primera respuesta completa, sin reintentos manuales. Dos evaluadores independientes revisaron los resultados y las 58 citas sin conocer versión, proveedor ni tiempos. Coincidieron en 28 casos. Un tercer evaluador resolvió únicamente las discrepancias, rechazó K08 y aceptó L10.

La columna «A tiempo» incluye respuestas erróneas y avisos. Exige menos de 5.000 ms tanto en el reloj interno como desde pulsar Enviar hasta observar el guardado completo, con sondeo cada 25 ms. Incluye la búsqueda, los reintentos y la generación. El intervalo posterior al primer fragmento se calculó por pregunta antes de ordenar los valores. El percentil 95 corresponde al valor 29 de los 30 ordenados.

## Piloto independiente de disponibilidad con Gemini 3.5 Flash-Lite

El piloto Cirrus se interrumpió tras diez preguntas y doce intentos en la misma app con `gemini-3.5-flash-lite`. Se guardaron cuatro respuestas, una de ellas tras un reintento. Los otros seis envíos terminaron sin respuesta.

| Resultado terminal por pregunta | Casos |
|---|---:|
| Respuesta guardada | 4 |
| Error 503 comunicado dentro de una transmisión HTTP 200 | 3 |
| Error HTTP 503 | 2 |
| Tiempo de espera agotado tras 45 segundos | 1 |

El estado HTTP inicial por sí solo habría ocultado tres fallos de servicio. Se conservó el resultado terminal de cada pregunta. Este piloto incompleto se informa por separado y queda fuera de las puntuaciones de Delta y de la evaluación del objetivo.

## Verificación local

Desde la raíz del proyecto se pueden comprobar las fuentes y recalcular la puntuación a partir de los dictámenes registrados.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/score.py" docs/gemini-delta-0.1.61.csv
```

Para repetir la reconstrucción sin red, prepara una copia de `d947caf` con el [entorno de desarrollo](DEVELOPMENT.md) y añade la carpeta de la serie Delta junto a las otras baterías. Con las dependencias disponibles en local, ejecuta desde la raíz de esa copia lo siguiente.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
WB_TECHNICAL_MODEL=gemini-3.1-flash-lite WB_TECHNICAL_SUITE=delta \
  cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
```

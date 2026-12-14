# WhisperBuddy 0.1.59 y Gemini en la serie Atlas

2026-12-14 · macOS Apple Silicon · Edición local firmada · `96e8d30`

**14 de 30 respuestas fueron correctas, estuvieron respaldadas por citas y llegaron en menos de cinco segundos** (46,7 %). En ingeniería cumplieron los tres requisitos 6 de 18 (33,3 %). La serie queda por debajo de los objetivos de 24/30 y 15/18. Incluso sin límite de tiempo habrían pasado 16/30 en total y 7/18 en ingeniería.

[Resultados por pregunta](gemini-atlas-0.1.59.csv) · [Preguntas y fuentes sintéticas](../src-tauri/tests/fixtures/technical-qa/atlas/) · [Rúbrica](../src-tauri/tests/fixtures/technical-qa/atlas/rubrica.md)

## Resultados

| Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|---:|
| Total | 30 | 16 | 26 | 14 |
| Ingeniería | 18 | 7 | 15 | 6 |
| Ejecución | 6 | 4 | 5 | 3 |
| Contraste | 6 | 5 | 6 | 5 |
| Español | 15 | 10 | 12 | 8 |
| Inglés | 15 | 6 | 14 | 6 |
| Proyecto A | 10 | 7 | 9 | 7 |
| Proyecto B | 10 | 5 | 7 | 3 |
| Proyecto C | 10 | 4 | 10 | 4 |
| Datos ausentes, subconjunto de ingeniería | 3 | 0 | 3 | 0 |

En [Crosscheck con la 0.1.58](validacion-gemini-crosscheck-0.1.58.md) se habían registrado 10/30 aciertos conjuntos y 2/18 en ingeniería. Atlas sumó cuatro aciertos más en ambos recuentos. La mediana desde Enviar hasta el guardado pasó de 3.670,5 a 2.652,5 ms. Cambiaron las preguntas, los proyectos y la configuración de razonamiento. Esta comparación entre series no permite atribuir la diferencia a un ajuste concreto. El [diagnóstico previo de cuatro preguntas](validacion-gemini-crosscheck-0.1.58.md#diagnóstico-independiente-de-la-0159) queda fuera del recuento.

## Dónde se perdieron los aciertos

La app aceptó formalmente las 30 respuestas. Los revisores comprobaron 62 citas y rechazaron 14 respuestas por su contenido o por el respaldo de sus afirmaciones. Doce de las rechazadas habían llegado a tiempo. Solo B01 y B09 fallaron exclusivamente por el plazo.

- **Citas.** En A04 el cálculo de las máscaras de bits era correcto, pero una cita remitía al registro de presión de una bomba. B06 y C06 acertaron los valores sin acreditar las funciones auxiliares que calculaban la columna y la escala.
- **Soluciones de ingeniería.** En A10 la propuesta cambiaba el resultado de una búsqueda vacía de `undefined` a `null`. En B10 obtenía los cuatro minutos correctos, pero `sort` modificaba el arreglo original. En C02 faltaba aplicar el cambio al catálogo solicitado. En C10 se alteraron las reservas del ejemplo y se invirtió el orden de los eventos simultáneos.
- **Mediciones sin registros.** En A09 la app trató una petición de cálculo como una consulta de ejecución. Faltaron los filtros de fugas confirmadas y la regla para una muestra vacía. B08 confundió la hora de valor más alto con la de mayor afluencia. En C05 se comparó el prefijo de la fecha sin convertirla antes a UTC.

## Qué evidencia llegó al contexto

Se reconstruyeron sin red las 30 peticiones con el código de la versión evaluada. En cada caso coincidieron el tamaño del cuerpo y el número de pasajes con los valores registrados por la app. Esta comprobación no demuestra que los textos fueran idénticos. El diagnóstico de la app guarda medidas, sin conservar el cuerpo enviado.

En el JSON final, **66 de las 68 referencias mínimas** aparecían en el archivo esperado y cada una cabía en un solo pasaje citable. Había evidencia completa en 28/30 preguntas. Faltó la definición de la función auxiliar en B06 y C06. De los otros 28 casos, 12 fallaron la revisión de contenido o citas y dos fueron correctos pero tardíos.

De 125 extractos, 65 procedían de archivos fuera de las referencias mínimas. Pueden aportar evidencia equivalente o introducir distracciones. En extractos con alguna referencia mínima, seis de las 31 funciones completas detectadas se repartieron entre dos claves de cita. El recuento considera funciones TypeScript de varias líneas con el cierre en la primera columna. Las medianas por petición fueron de 3.956 bytes, cinco extractos y cinco pasajes citables.

## Tiempo y consumo

| Tiempo en ms | Mediana | Percentil 95 |
|---|---:|---:|
| Recuperación | 13 | 21 |
| Primer fragmento | 1.705,5 | 6.221 |
| Fin interno | 2.544 | 7.115 |
| Enviar a guardado | 2.652,5 | 7.226 |

Se usaron 32 de los 45 intentos reservados para la serie. El máximo estimado fue de siete en una ventana de 60 segundos, con un tope de nueve. Se registraron 17.385 tokens de entrada. No hubo errores 429. Los dos errores 503 se recuperaron con un reintento automático por pregunta. B01 fue correcta y se guardó a los 9.437 ms. B03 se guardó a los 4.803 ms, pero interpretó mal el prefijo numérico de `7a`.

## Método

Se fijaron con SHA-256 las 30 preguntas inéditas, los criterios y las fuentes antes del primer envío. Cada proyecto tuvo su propia reunión de Entrevista sin grabación ni historial heredado. Se verificaron los 58 archivos del índice y los permisos de cada pareja de repositorio TypeScript y carpeta Markdown. Solo esas fuentes sintéticas quedaron autorizadas en su reunión. Las respuestas esperadas y la rúbrica quedaron fuera del índice.

Se usó la app instalada con `gemini-3.1-flash-lite`, razonamiento `LOW`, longitud Estándar y preguntas escritas. Se comprobó que las 30 preguntas guardadas coincidieran con las originales. Se puntuó la primera respuesta completa, sin reintentos manuales. Dos evaluadores independientes revisaron el texto y las líneas citadas sin conocer la versión, el proveedor ni los tiempos. Coincidieron en 29 casos. Un tercer evaluador resolvió únicamente C08 y aceptó la solución de ajuste de palabras en una sola pasada.

La columna «A tiempo» incluye respuestas erróneas. Exige menos de 5.000 ms tanto en el reloj interno como desde pulsar Enviar hasta observar el guardado completo, con sondeo cada 25 ms. Incluye la búsqueda, los reintentos y la generación. Los percentiles 95 corresponden al valor 29 de los 30 tiempos ordenados.

## Verificación local

Desde la raíz del proyecto se pueden comprobar las fuentes y recalcular la puntuación a partir de los dictámenes registrados, sin consultar a Gemini.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/score.py" docs/gemini-atlas-0.1.59.csv
```

Para repetir la reconstrucción histórica, prepara una copia aparte de `96e8d30` con el [entorno de desarrollo](DEVELOPMENT.md) y añade la carpeta de la serie Atlas. De `9857eed` incorpora únicamente los dos archivos de pruebas `local_context/technical_coverage.rs` y `providers/tests.rs` bajo `src-tauri/src/whisperbuddy/`. Conserva la selección de fuentes de `96e8d30`. Desde la raíz de esa copia, ejecuta la prueba con las dependencias disponibles en local.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
WB_TECHNICAL_SUITE=atlas cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
```

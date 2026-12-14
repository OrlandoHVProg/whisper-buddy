# WhisperBuddy 0.1.60 y Gemini en la serie Boreal

2026-12-14 · macOS Apple Silicon · Edición local firmada · `3ef96e9`

**11 de 30 respuestas fueron correctas, estuvieron respaldadas por citas y llegaron en menos de cinco segundos** (36,7 %). En ingeniería cumplieron los tres requisitos 4 de 18 (22,2 %). Los objetivos eran 24/30 y 15/18. Incluso sin límite de tiempo habrían pasado 14/30 en total y 6/18 en ingeniería.

[Resultados por pregunta](gemini-boreal-0.1.60.csv) · [Preguntas y fuentes sintéticas](../src-tauri/tests/fixtures/technical-qa/boreal/) · [Rúbrica](../src-tauri/tests/fixtures/technical-qa/boreal/rubrica.md)

## Resultados

| Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|---:|
| Total | 30 | 14 | 21 | 11 |
| Ingeniería | 18 | 6 | 12 | 4 |
| Ejecución | 6 | 4 | 5 | 4 |
| Contraste | 6 | 4 | 4 | 3 |
| Español | 15 | 6 | 12 | 5 |
| Inglés | 15 | 8 | 9 | 6 |
| Proyecto A, casos D | 10 | 5 | 10 | 5 |
| Proyecto B, casos E | 10 | 3 | 3 | 2 |
| Proyecto C, casos F | 10 | 6 | 8 | 4 |
| Datos ausentes, subconjunto de ingeniería | 3 | 0 | 2 | 0 |

En [Atlas con la 0.1.59](validacion-gemini-atlas-0.1.59.md) se habían registrado 14/30 aciertos conjuntos y 6/18 en ingeniería. Boreal obtuvo tres aciertos menos en total y dos menos en ingeniería con el mismo modelo y nivel de razonamiento. Cambiaron las preguntas y los proyectos, por lo que la diferencia entre estas dos series no permite aislar el efecto de la versión.

## Por qué 19 preguntas quedaron por debajo del objetivo

- **Cinco rechazos de referencias.** La app mostró avisos sin citas en D01 y E02 por referencias incrustadas en el texto. En D07, E10 y F09 detectó grupos de números entre corchetes. El registro no permite distinguir si esos grupos representaban listas de datos o intentos de citar. Los cinco avisos contaron como fallos.
- **Once respuestas superaron la validación formal y fallaron la revisión.** En D08 se cambió la entrada del ejemplo. En D10 se citó una transferencia para explicar una colisión. En E05 se atribuyó la pérdida del signo a `Number('-00')`, que conserva el cero negativo. El fallo estaba en la comparación estricta con cero. En F10 se afirmó que el programa recorría varios niveles cuando solo consultaba el padre inmediato.
- **Tres respuestas correctas llegaron tarde.** E09 se guardó en 8.092 ms, F02 en 8.377 ms y F04 en 6.061 ms.

Entre los once fallos de contenido estuvieron las tres mediciones sin registros reales. D09 dio por disponibles las observaciones que faltaban. E04 se trató como una consulta de ejecución y omitió la conversión a horas y el trimestre en UTC. F05 confundió la ausencia de lecturas con la falta de lógica y citó una nota de velocidades nominales para hablar de oscilaciones.

## Qué evidencia llegó al contexto

La reconstrucción local de las peticiones de Boreal encontró **99/99 referencias mínimas en 30/30 casos**. Cada referencia cabía en un solo pasaje citable. Las 36 funciones TypeScript de varias líneas detectadas en extractos con referencia quedaron cada una bajo una sola clave de cita. De los 156 extractos, 81 procedían de archivos ajenos a las referencias mínimas. Algunos podían aportar contexto adicional. En E04 el modelo citó un filtro de bits ajeno al cálculo solicitado.

En las 30 peticiones reconstruidas coincidieron el tamaño del cuerpo y el número de pasajes con los valores registrados por la aplicación. La mediana fue de 4.311 bytes y cinco pasajes por petición. La app registra medidas sin guardar los cuerpos, así que no se puede comprobar que ambos textos fueran idénticos.

## Comparación local con la 0.1.59

Se repitió la búsqueda sobre las mismas fuentes sintéticas en ambas versiones. El recuento de casos completos exige todas las referencias mínimas de la pregunta. La última columna de cada versión indica cuántos extractos procedían de otros archivos respecto del total recuperado. Estas pruebas se hicieron sin consultar a Gemini y quedan fuera de la puntuación de Boreal.

| Serie | Completos 0.1.59 | Otros archivos 0.1.59 | Completos 0.1.60 | Otros archivos 0.1.60 |
|---|---:|---:|---:|---:|
| Atlas | 28/30 | 65/125 | 30/30 | 47/111 |
| Field | 29/29 | 116/190 | 29/29 | 86/160 |
| Controles históricos | 193/210 | 760/1.261 | 193/210 | 579/1.080 |
| Summit | 26/29 | 99/172 | 27/29 | 75/149 |
| Crosscheck | 28/30 | 85/159 | 28/30 | 79/153 |

En Atlas, la 0.1.60 recuperó las dos definiciones auxiliares que faltaban en B06 y C06. El JSON pasó de 66 a 68 referencias sobre 68. En los extractos con referencia, las funciones divididas entre varias claves pasaron de 6/31 a 0/33. La mediana del cuerpo bajó de 3.956 a 3.481 bytes. En Summit se recuperó la referencia que faltaba en I08. Las consultas de Crosscheck L01 y L09 siguieron incompletas.

## Tiempo y consumo

| Tiempo en ms | Mediana | Percentil 95 |
|---|---:|---:|
| Recuperación | 15 | 19 |
| Primer fragmento | 1.926,5 | 5.031 |
| Primer fragmento a fin interno | 1.454 | 14.866 |
| Fin interno | 3.570,5 | 20.451 |
| Enviar a guardado | 3.676,5 | 20.538 |

El proyecto B concentró siete de las nueve respuestas tardías. La mediana desde el primer fragmento hasta el fin interno fue de **4.522,5 ms en B**, frente a 832,5 ms en A y 1.226 ms en C. Se calculó la diferencia para cada pregunta antes de tomar la mediana. En E02 el primer fragmento llegó en 4.592 ms y transcurrieron otros 24.593 ms hasta el fin interno. Las diez consultas de B recibieron HTTP 200 al primer intento. Las mediciones del cliente no determinan la causa de la demora.

Se usaron 31 de los 45 intentos reservados para la serie. El máximo estimado fue de seis en una ventana de 60 segundos, con un tope de nueve. Se registraron 19.524 tokens de entrada. No hubo errores 429. El único 503 se recuperó con un reintento automático en D03. La respuesta fue correcta y se guardó en 3.586 ms.

## Método

Se fijaron con SHA-256 las 30 preguntas inéditas, los criterios y las fuentes antes del primer envío. Cada proyecto tuvo una reunión de Entrevista sin grabación ni historial heredado. Se verificaron los 63 archivos del índice y los permisos de cada repositorio TypeScript y carpeta Markdown. Solo esas fuentes sintéticas quedaron autorizadas en su reunión. Las respuestas esperadas y la rúbrica quedaron fuera del índice.

Se usó la app instalada con `gemini-3.1-flash-lite`, razonamiento `LOW`, longitud Estándar y preguntas escritas. Se comprobó que las 30 preguntas guardadas coincidieran con las originales. Se puntuó la primera respuesta completa, sin reintentos manuales. Dos evaluadores independientes revisaron los resultados y las 65 citas sin conocer versión, proveedor ni tiempos. Coincidieron en los 30 dictámenes.

La columna «A tiempo» incluye respuestas erróneas y avisos. Exige menos de 5.000 ms tanto en el reloj interno como desde pulsar Enviar hasta observar el guardado completo, con sondeo cada 25 ms. Incluye la búsqueda, los reintentos y la generación. Los percentiles 95 corresponden al valor 29 de los 30 tiempos ordenados.

## Verificación local

Desde la raíz del proyecto se pueden comprobar las fuentes y recalcular la puntuación a partir de los dictámenes registrados.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/score.py" docs/gemini-boreal-0.1.60.csv
```

Para repetir la reconstrucción en la 0.1.60, prepara una copia de `3ef96e9` con el [entorno de desarrollo](DEVELOPMENT.md) y añade la carpeta de la serie Boreal junto a la de Atlas. Con las dependencias disponibles en local, ejecuta desde la raíz de esa copia los tres controles sin red. Para la 0.1.59, sigue la [preparación de Atlas](validacion-gemini-atlas-0.1.59.md#verificación-local). La selección de extractos puede variar en caso de empate.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
WB_TECHNICAL_SUITE=boreal cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
WB_TECHNICAL_SUITE=atlas cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
cargo test --locked --offline --lib offline_technical_coverage -- --ignored --nocapture
```

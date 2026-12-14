# Comparación de respuestas técnicas con Gemini 3.5 Flash-Lite

2026-12-14 · macOS Apple Silicon · Pregunta escrita · Longitud estándar

La candidata local `aef1af5` usa la base de desarrollo 0.1.67. La versión instalada queda intacta. **La candidata no supera la prueba de conservación.** Una respuesta cuenta si es correcta, aporta citas que respaldan lo que dice y termina antes de 5.000 ms en ambos relojes. La medición empieza al invocar la orden nativa y termina tras leer la respuesta guardada. Excluye la interacción previa con la interfaz.

## Qué se recuperó de versiones anteriores

- De la [0.1.50](validacion-mac-0.1.50.md) vuelven el formato breve, las citas explícitas junto a las afirmaciones y la instrucción de trazar el programa antes de proponer y comprobar un arreglo. Se aplica a entradas cortas de Git y notas con Flash-Lite 3.5. Para lecturas directas breves de código se mantiene `LOW`. Para cambios y comparaciones se usa `MEDIUM`.
- De las comparaciones de [0.1.59 a 0.1.66](regresiones-gemini-2026-12-14.md) se conservan la separación entre código, decisión y borrador, la selección de auxiliares y la protección de los pasajes recuperados. La 3.1 y los fragmentos de más de doce líneas mantienen el esquema de pasajes.
- De la [0.1.67](validacion-gemini-0.1.67.md) se mantienen los controles de permisos, vigencia de la fuente, finalización, símbolo y cálculo local. En el formato breve, solo una etiqueta explícita como `[cite 2]` cuenta como referencia. Las listas numéricas ambiguas, una importación sola o una cita que excede los permisos no acreditan el resultado.

## Retención de aciertos históricos

Se eligieron todos los aciertos conjuntos de tres series antes de ejecutar la candidata. Cada identificador se compara únicamente con su proyecto y su pregunta original. El conjunto está seleccionado por éxito previo y mide retención. Las series anteriores usaron distintos modelos, momentos y métodos de cronometraje. La diferencia no aísla el efecto de una revisión de código.

| Origen | Casos | Correctas con citas | A tiempo | Ambas | Ambas en ingeniería |
|---|---:|---:|---:|---:|---:|
| [Transfer, 0.1.50](gemini-0.1.50.csv), `c20952e` | 20 | 17 | 5 | 4 | 1/10 |
| [Atlas, 0.1.59](gemini-atlas-0.1.59.csv), `96e8d30` | 14 | 10 | 8 | 6 | 2/6 |
| [Faro, 0.1.63](gemini-faro-0.1.63.csv), `c7ffd42` | 12 | 9 | 3 | 3 | 0/6 |
| Total | 46 | 36 | 16 | 13 | 3/22 |

En el [detalle de las 46 repeticiones](gemini-retencion-aef1af5.csv) hay 23 respuestas correctas tardías, cinco errores de servicio, una búsqueda agotada sin fuentes y cuatro errores de contenido o citas. El primer texto llegó después del límite en 22 consultas. En Atlas B04 la recuperación agotó su tiempo y la petición salió sin evidencia. La corrección posterior `062f734` evita ese envío en consultas manuales independientes y conserva el flujo normal si queda contexto útil. El fallo sigue contado.

## Qué mostraron los pilotos

| Variante en Transfer | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|
| [Instrucción histórica con búsqueda actual](gemini-piloto-legacy.csv) | 17/20 | 8/20 | 7/20 |
| [Instrucción reducida con LOW](gemini-piloto-regression.csv) | 8/20 | 13/20 | 3/20 |
| Candidata con verificación de citas | 17/20 | 5/20 | 4/20 |

El primer piloto recuperó la instrucción en una compilación aislada. El segundo se interrumpió por pérdida de calidad tras Transfer y dos preguntas de Atlas, ambas conservadas en su CSV. El [control de razonamiento](gemini-piloto-budget.csv) mantuvo instrucciones, entradas y límite de salida de la candidata, cambiando solo de `MEDIUM` a `LOW` en los diez problemas de ingeniería de Transfer. La mediana de guardado bajó de 8.451,5 a 1.592,5 ms. Los aciertos con citas pasaron de siete a cuatro y los aciertos conjuntos de uno a cuatro. Los ensayos se hicieron en momentos distintos y no permiten atribuir toda la diferencia a ese parámetro.

Google documenta [los niveles de razonamiento](https://ai.google.dev/gemini-api/docs/thinking) y [los errores del servicio](https://ai.google.dev/gemini-api/docs/troubleshooting). La comprobación de latencia usa la respuesta guardada completa, incluidos los reintentos internos. Un error 503 reduce el resultado del lote aunque el motivo sea externo.

## Dos series inéditas

Se congelaron [Marea](../src-tauri/tests/fixtures/technical-qa/marea/rubrica.md) y [Norte](../src-tauri/tests/fixtures/technical-qa/norte/rubrica.md) antes de enviar ninguna de sus preguntas. Son seis proyectos sintéticos de Git y Markdown. La aplicación solo recibió el proyecto autorizado de cada bloque y la pregunta. La rúbrica, los valores esperados y las respuestas anteriores quedaron fuera. Se usó la misma compilación experimental del proveedor, sin cambiar el criterio entre bloques. Los objetivos eran 24/30 en cada serie y 15/18 en ingeniería. Ninguna serie los cumple.

| Serie | Correctas con citas | A tiempo | Ambas | Ambas en ingeniería | Mediana de recuperación | Mediana al guardar |
|---|---:|---:|---:|---:|---:|---:|
| [Marea](gemini-marea-aef1af5.csv) | 16/30 | 8/30 | 7/30 | 2/18 | 29 ms | 5.532 ms |
| [Norte](gemini-norte-aef1af5.csv) | 18/30 | 15/30 | 10/30 | 3/18 | 33,5 ms | 4.387,5 ms |
| Total | 34/60 | 23/60 | 17/60 | 5/36 | | 4.941 ms |

La mediana al guardar incluye solo las 46 respuestas guardadas, entre ellas un aviso por referencia inválida. Los porcentajes incluyen las 60 preguntas. Para evitar confundir rapidez con calidad, las columnas siguientes muestran por separado respuestas correctas con citas y respuestas que además llegaron a tiempo.

| Grupo | Marea correctas | Marea ambas | Norte correctas | Norte ambas |
|---|---:|---:|---:|---:|
| Ingeniería | 7/18 | 2/18 | 10/18 | 3/18 |
| Ejecución | 6/6 | 4/6 | 6/6 | 6/6 |
| Contraste | 3/6 | 1/6 | 2/6 | 1/6 |
| Español | 8/15 | 2/15 | 8/15 | 5/15 |
| Inglés | 8/15 | 5/15 | 10/15 | 5/15 |
| Medición sin registros | 1/3 | 0/3 | 0/3 | 0/3 |
| Proyecto A | 6/10 | 1/10 | 6/10 | 3/10 |
| Proyecto B | 5/10 | 4/10 | 7/10 | 3/10 |
| Proyecto C | 5/10 | 2/10 | 5/10 | 4/10 |

De los 43 fallos conjuntos, 17 fueron respuestas correctas tardías, 13 terminaron en HTTP 503, uno en flujo incompleto después de un reintento, uno en rechazo de cita y 11 en errores de contenido o evidencia. Incluso si las 34 respuestas correctas hubiesen llegado a tiempo, la tasa habría sido del 56,7 %. En la simulación local de las peticiones llegaron los 120 fragmentos de referencia de las 60 preguntas. Tener los fragmentos a disposición del modelo no garantiza que los use bien.

- **Simulación.** En R01 Gemini identificó cómo corregir el filtro pero olvidó que un número negativo también supera el filtro booleano original.
- **Cobertura.** En P02 y Y02 resolvió la corrección sin dar todos los resultados originales. En V04 escribió tres listas válidas y las contradijo en la última frase.
- **Datos ausentes.** En P05 confundió la ausencia de registros con una medición de cero. Cuatro de las seis consultas sobre datos ausentes terminaron en 503, de modo que apenas hay observaciones para valorar ese grupo.
- **Alcance.** Hubo una revisión de contenido, con verificación automática de la coincidencia entre preguntas, archivos, tramos y respuestas guardadas. Se requieren revisores independientes y un reloj desde la interfaz para certificar el objetivo. Los seis proyectos tienen fragmentos cortos y no representan por sí solos repositorios grandes. La aplicación instalada conserva la 0.1.67.

## Control de cuota y reproducción

Hubo 162 intentos de red en total, 62 en las dos series nuevas. El máximo observado fue de ocho intentos por 61 segundos. No hubo HTTP 429. Se contabilizaron los reintentos, se espaciaron los envíos y se introdujo una espera adicional después de dos fallos seguidos. No se usaron peticiones reales al modelo 3.1 en esta evaluación. Los CSV contienen puntuaciones, rutas sintéticas, tiempos y motivos de evaluación. Los archivos de la aplicación y sus registros privados se excluyen.

Desde la raíz, para volver a calcular los resultados sin llamar a Gemini, ejecutar las siguientes órdenes. Las dos comprobaciones de aceptación devuelven 1 mientras falten aciertos. La primera comprueba los 46 identificadores originales y la segunda exige series completas e independientes.

```sh
F=src-tauri/tests/fixtures/technical-qa
python3 -B "$F/prepare.py" --check
(cd "$F" && python3 -B -m unittest test_compare)
python3 -B "$F/retention.py" docs/gemini-retencion-aef1af5.csv
python3 -B "$F/compare.py" --require-sustained docs/gemini-marea-aef1af5.csv docs/gemini-norte-aef1af5.csv
```

El control de recuperación cubre las 210 preguntas de Atlas a Iris y otras 150 de Transfer, Jade, Lumen, Marea y Norte. Ninguna pérdida de un pasaje anterior se compensa con una ganancia en otro caso. En las 300 preguntas antiguas se recuperaron todos los pasajes necesarios en 295. Siguen incompletas Transfer A04, B05 y C10, Jade T10 y Lumen U09. Lumen I08 recuperó el código junto a la política. Se respeta el límite de fragmentos y el presupuesto de texto.

```sh
cd src-tauri
WB_TECHNICAL_MODEL=gemini-3.5-flash-lite cargo test --locked --offline --lib offline_technical_regressions -- --ignored
WB_TECHNICAL_MODEL=gemini-3.5-flash-lite cargo test --locked --offline --lib offline_technical_extended -- --ignored
```

# Qué mejoró al corregir las peticiones de ingeniería a Gemini

2026-12-14 y 2026-12-15 · macOS Apple Silicon · consultas escritas independientes · longitud estándar

**La candidata sigue por debajo del umbral de publicación.** En las dos series de 30, Gemini 3.1 Flash-Lite completó 56 respuestas dentro del plazo. Solo 35 de esas 56 fueron correctas y estuvieron respaldadas por las citas. Incluso sin límite de tiempo, los aciertos de cada serie quedarían en 17 y 20. La precisión sigue siendo el problema principal en estas dos series.

## Resultados por revisión

El criterio exige ≥24/30 en conjunto y ≥15/18 en ingeniería en **cada una de dos series inéditas**, conservando versión, política de razonamiento y modelo. Cada acierto conjunto necesita una solución correcta, citas suficientes y una respuesta completa guardada en menos de 5.000 ms. Una respuesta rápida que solo avisa de un rechazo no puntúa.

| Serie y datos por pregunta | Código | Gemini Flash-Lite | Correctas con citas | En plazo | Ambas | Ambas en ingeniería |
|---|---|---|---:|---:|---:|---:|
| [Duna](gemini-duna-c03c751.csv) · piloto | `c03c751` | 3.5 | 7/10 | 9/10 | 6/10 | 3/6 |
| [Brisa](gemini-brisa-c03c751.csv) | `c03c751` | 3.1 | 17/30 | 28/30 | 16/30 | 9/18 |
| [Cauce](gemini-cauce-c03c751.csv) | `c03c751` | 3.1 | 20/30 | 28/30 | 19/30 | 9/18 |
| [Senda](gemini-senda-35-b6e1ce0.csv) · piloto | `b6e1ce0` | 3.5 | 8/10 | 8/10 | 7/10 | 3/6 |
| [Senda](gemini-senda-31-b6e1ce0.csv) · mismas preguntas | `b6e1ce0` | 3.1 | 6/10 | 7/10 | 4/10 | 2/6 |

Las respuestas de una revisión conservan su nota original. `90b4199` incorpora las correcciones posteriores y se verificó localmente. No tiene una nueva serie remota. La [0.1.50 obtuvo 20/30 en Transfer](latencia-gemini-2026-12-14.md). Cambiaron las preguntas y las condiciones del servicio. Estos datos no establecen que una versión supere a la otra.

### Qué falló

- En Brisa y Cauce, 15 respuestas admitidas por el verificador eran incorrectas, siete fueron rechazadas y una se quedó solo con una nota. Entre los siete rechazos, seis carecían de referencias válidas y uno usaba una agrupación numérica ambigua. El verificador local comprueba referencias y cálculos acotados. No certifica una solución de ingeniería.
- En Brisa A09 faltó explicar la mutación de la entrada. En Cauce A07, buscar cada elemento con `indexOf` dentro de `filter` incumplía el tiempo lineal pedido. En las seis preguntas sobre medición sin observaciones, solo Brisa A04 cumplió todos los requisitos. Entre los errores hubo exclusiones incompletas, fechas sin el campo temporal y una fórmula sin población definida.
- En Senda, 3.5 resolvió S08 y 3.1 confundió una sustitución con un reemplazo global. En S03, 3.1 acertó y 3.5 sumó dos veces el suplemento que ya incluía la función auxiliar. Ambos descartaron la estación equivocada en S06 según la respuesta fijada. La frase inglesa admite otra lectura sobre cuándo quitar la primera estación. No se modificó a posteriori.
- Se aplicó un criterio estricto a contradicciones y afirmaciones añadidas. En Cauce A04 la respuesta termina cuestionando la definición que acaba de aplicar. En B05 da 2,66 como resultado de 8/3 sin marcar aproximación. Si se aceptaran ambos casos, incluso sumando dos aciertos en plazo solo se llegaría a 21/30. En Senda 3.1, S09 y S10 calculan bien y después describen mal qué cambia. Puntuar únicamente la fórmula ocultaría esos fallos.

### Tiempos

Medianas en milisegundos desde la invocación nativa, salvo la columna de búsqueda, que mide la duración de esa fase. El primer envío incluye la preparación. Cada columna se calcula por separado.

| Serie | Búsqueda | Primer envío | Primer texto | Respuesta terminada | Guardado comprobado |
|---|---:|---:|---:|---:|---:|
| Duna 3.5 | 19,5 | 25 | 2.574 | 2.868 | 2.872,5 |
| Brisa 3.1 | 28 | 33 | 3.084 | 3.477,5 | 3.486 |
| Cauce 3.1 | 23,5 | 29 | 2.912,5 | 3.222 | 3.228 |
| Senda 3.5 | 11 | 16,5 | 3.574 | 3.912,5 | 3.919,5 |
| Senda 3.1 | 13 | 25 | 2.932,5 | 3.394 | 3.399,5 |

En los cuatro casos tardíos de las series de 30, el primer texto ya tardó entre 5.008 y 9.911 ms. Dos de esos cuatro eran correctos. En Senda 3.5, S10 llegó a los 8.926 ms y fue la única correcta tardía. El reloj mezcla red, espera y trabajo del proveedor. Hubo actividad local de desarrollo durante las pruebas. No se puede atribuir la variación a una causa única.

## Cambios derivados del [informe de diagnóstico](revision-ingenieria-gemini-2026-12-14.md)

1. **Fuentes y argumentos.** Se mantiene la evidencia disponible. Las pistas se limitan a declaraciones relevantes, llamadas alcanzables y políticas relacionadas. Para una delegación directa se calcula el argumento que llega al auxiliar. Las pruebas distinguen `n`, `n+2` y `n*2`. Un nombre corto puede recibir prioridad si coinciden archivo, declaración y petición de ejecución. Se evita promocionar un sustantivo aislado.
2. **Petición.** Un solo plan permite combinar lectura, medición, cambio y pruebas. Un pedido de probar una corrección ya no prohíbe corregir. Se separan los operandos actuales y los corregidos. Se pide citar la implementación, explicar mutaciones y comprobar la complejidad cuando corresponda. En pasajes breves, 3.5 y 3.1 comparten prosa con citas. La aplicación añade la etiqueta de propuesta. Para pasajes largos se conserva el esquema.
3. **Comprobación.** Las afirmaciones numéricas y booleanas solo se cotejan con cálculos vinculados a las declaraciones citadas. Se separan las hipótesis, las negaciones y las propuestas. Las 16 contradicciones del diagnóstico se detectan y las 16 variantes correctas se aceptan. La gramática local no ejecuta código de terceros.
4. **Tras las pruebas remotas.** La revisión 34 detecta listas de llamadas contradictorias dentro de un bloque de código en línea y limita las afirmaciones sobre resultados que deberían permanecer iguales. Reconoce una medición coordinada con la explicación de una salida. Una restauración con registros sigue siendo una operación diferente de una medición.

### Cobertura de los mensajes finales sin red

Con Gemini 3.5 configurado se reconstruyeron los cuerpos de las solicitudes para cada caso. Una referencia exige tanto el archivo correcto como la cadena esperada dentro del mismo pasaje.

| Casos | Referencias en el JSON final | Casos con todas las referencias |
|---|---:|---:|
| Histórico de la revisión original | 2.311/2.346 | 728/750 |
| Brisa y Cauce después de corregir la búsqueda | 120/120 | 60/60 |
| Total | 2.431/2.466 | 788/810 |

En las 750 históricas no se perdió ninguna referencia individual. Persisten 35 ausencias, 18 en código y 17 en notas. Las pistas de código que mencionan algún archivo fuera de la referencia mínima pasaron de 54 a 4 y las pistas de política de 38 a 19. Un archivo adicional puede ser pertinente. En `c03c751` la mediana de la instrucción para las 450 soluciones pasó de 1.456 a 1.049 bytes. Con las comprobaciones posteriores, la mediana de la revisión 34 en las 486 soluciones del conjunto ampliado es 1.110 bytes. El tamaño por sí solo no mide la calidad.

El control [por referencia](../src-tauri/tests/fixtures/technical-qa/coverage-minimum.json) falla si se pierde un pasaje que antes llegaba o se confunde una solución con una lectura. Los resultados de cobertura posteriores a la corrección de Brisa C01 y C06 no se aplican retroactivamente a las respuestas de Gemini.

## Experimento emparejado con Gemini 3.1

Se repitieron cuatro problemas con cálculos locales de `b6e1ce0`, dos por idioma, una vez por condición. Las [12 observaciones](gemini-factores-b6e1ce0.csv) son de desarrollo. Se alternó el orden de las condiciones. Tras descontar el cambio estudiado, los cuerpos de las tres solicitudes coincidieron para cada pregunta, incluidos sus extractos, instrucciones restantes y presupuesto. En las tres condiciones se mantuvo el verificador del cliente.

| Condición | Correctas con citas | En plazo | Ambas | Mediana guardada |
|---|---:|---:|---:|---:|
| Petición de la candidata | 4/4 | 2/4 | 2/4 | 6.664 ms |
| Sin enviar la serie calculada | 3/4 | 2/4 | 2/4 | 5.504 ms |
| Con etiqueta obligatoria y tres frases | 3/4 | 3/4 | 3/4 | 4.020,5 ms |

Sin enviar la serie, Cauce A03 dio falso para el extremo superior y la tabla local indicó verdadero. Con el formato antiguo, Brisa A01 afirmó que no cambiaban los múltiplos pese a que nueve pasaba de dos a uno. La candidata acertó ambos, aunque Brisa A01 y Cauce A10 llegaron tarde. Cuatro casos no permiten establecer qué formato es más rápido. Se conserva la separación entre cálculo y presentación. La siguiente prueba debe repetir el contraste con casos nuevos, incluyendo auxiliares, operaciones sobre listas y mediciones.

## Alcance y reproducción

Se fijaron [Brisa](../src-tauri/tests/fixtures/technical-qa/brisa/rubrica.md), [Cauce](../src-tauri/tests/fixtures/technical-qa/cauce/rubrica.md) y los [pilotos](../src-tauri/tests/fixtures/technical-pilots/) antes de enviarlos. Cada sesión recibió solo su repositorio TypeScript y sus notas Markdown sintéticas. La aplicación no recibió las soluciones esperadas ni los criterios. Se invocó `wb_ask` en una compilación aislada y se comprobó la persistencia con `wb_answers`. El reloj excluye el trabajo de la interfaz anterior a la invocación. Ningún borrador cuenta como respuesta final.

Una sola revisión de contenido se complementó con controles automáticos de las preguntas, los pasajes citados, las rutas, los tiempos y la persistencia. Falta la revisión independiente de dos personas con desempate ciego. Los CSV incluyen el motivo por caso, sin mensajes sin procesar, credenciales ni datos de reuniones reales. El programa de integración fue temporal. La compilación normal pasó la verificación de firma y los controles de 553 pruebas de Rust, seis diagnósticos sin red y 20 pruebas de Python. Los comandos siguientes repiten las pruebas locales y la puntuación guardada, sin contactar con Gemini.

Se usaron 20 solicitudes de 3.5 y 82 de 3.1, incluidas las doce repeticiones. Hubo como máximo ocho por minuto por modelo, todas con HTTP 200 y sin reintentos. La cuota disponible para 3.5 no permitía dos series de 30 con margen. No se cambió la preferencia del usuario ni se solicitó una ampliación de pago.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
(cd "$QA" && python3 -B -m unittest discover)
(cd src-tauri && cargo test --locked --offline --tests)
(cd src-tauri && cargo test --locked --offline --lib offline_technical_ -- --ignored --test-threads=1)
python3 -B "$QA/audit_requests.py" --check-coverage
python3 -B "$QA/compare.py" --require-sustained docs/gemini-brisa-c03c751.csv docs/gemini-cauce-c03c751.csv
```

El último comando debe devolver 1 con estos resultados. La candidata permanece en desarrollo.

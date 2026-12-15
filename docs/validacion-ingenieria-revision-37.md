# Ingeniería con Gemini · revisión 37

**2026-12-15. El objetivo sigue sin demostrarse.** Dos de las cuatro preguntas nuevas de la última tanda tuvieron una solución correcta, citada y guardada antes de cinco segundos. El cambio posterior de lectura de campos se validó localmente. Las revisiones identifican la petición y el procesamiento de respuestas dentro de la candidata de desarrollo, no versiones publicadas.

## Qué cambió y por qué

La [investigación de ingeniería](investigacion-ingenieria-gemini-2026-12-15.md) separó errores de intención, selección del símbolo, cálculo y presentación. La revisión 35 cambió esas cuatro partes juntas. La 36 corrigió rechazos del primer ensayo, acortó instrucciones y limitó pistas por coincidencias incidentales. La 37 admite dos campos contiguos fuera del código y recupera las instrucciones explícitas sobre sustitución de entradas, orden, invariantes y citas que detectaron las pruebas del repositorio.

- Una petición puede incluir una lectura, la implementación de una política y su comprobación. Se distinguen tiempo lineal y un solo recorrido. Aplicar una norma a unos ejemplos sin pedir una modificación sigue siendo una comparación.
- La selección da prioridad a llamadas, archivos explícitos y funciones vinculadas al verbo de la pregunta. Conserva fuentes y evita sugerir una entrada cuando hay declaraciones homónimas ambiguas.
- Para listas de enteros y expresiones compatibles se calcula el valor de retorno y el estado de la entrada. En delegaciones directas comprobadas se muestra la transformación del argumento con las dos fuentes. Se conserva el aislamiento del evaluador. No se ejecutan programas ni propuestas.
- Las respuestas breves de diseño con una entrada inequívoca separan hechos, norma, cambio y resultados esperados. En mediciones se separan método y observaciones. Se comprueba el tipo de cada referencia. La ausencia del primer rótulo solo se admite con evidencia explícita. Los campos de propuesta no adquieren citas por proximidad.
- La verificación de expresiones reconoce algunas mutaciones, recorridos encadenados y búsquedas repetidas, además de listas explícitas de resultados. No prueba algoritmos arbitrarios, el significado de una norma, la ausencia de otras mutaciones ni la complejidad de código general. Los ejemplos breves orientan el formato. No se aisló su efecto.

## Resultados en vivo

Se usaron proyectos ficticios aislados, sin conversaciones anteriores, con criterios fijados fuera de las fuentes antes de llamar a Gemini. Se midió desde la invocación de `wb_ask` hasta la relectura de la respuesta en `wb_answers`. Esto incluye guardar y releer, pero no el tiempo de pintar la interfaz. Cada fila del [registro de tiempos](ingenieria-revisiones-34-36.csv) representa una llamada sin reintentos. Un mensaje de rechazo guardado puntúa cero. En el fallo sin respuesta, el tiempo es hasta el error. La revisión de contenido se hizo en el mismo trabajo, sin revisor independiente.

| Modelo Flash-Lite | Revisión | Nivel | Casos | Aciertos con citas antes de 5 s | Mediana de fin |
| --- | --- | --- | --- | --- | --- |
| 3.1 | 34 | MEDIUM | P1–P4 | 2/4 | 2,87 s |
| 3.1 | 35 | MEDIUM | P1–P4 | 0/4 | 3,47 s |
| 3.1 | 35 | HIGH | P1–P4 | 0/4 | 5,61 s |
| 3.5 | 34 | MEDIUM | P5–P6 | 1/2 | 3,32 s |
| 3.5 | 35 | MEDIUM | P5–P6 | 0/2 | 5,62 s |
| 3.1 | 36 | MEDIUM | F1–F4, nuevas | 2/4 | 4,31 s |

La revisión 35 **perdió tres aciertos previos** en la comparación con 34. En las cuatro parejas de 3.1 se verificó la igualdad del cuerpo serializado tras retirar únicamente `thinkingLevel`. Se alternó qué nivel iba primero. Las cuatro con `HIGH` llegaron tarde, incluida una de 25,94 s. Tres con `MEDIUM` terminaron a tiempo pero el cliente descartó sus respuestas. Se mantiene `MEDIUM`. Las muestras no bastan para generalizar a otros proyectos ni para decidir entre modelos.

| Caso | Resultado observado |
| --- | --- |
| P1, negativos con duplicados | La 34 solo comparó. La 35 propuso un acumulador válido, pero faltó el primer rótulo en MEDIUM y HIGH llegó tarde. |
| P2, tasa mensual | Todas superaron los cinco segundos. MEDIUM de la 35 omitió el evento de recepción necesario para filtrar. |
| P3, llamada con dos unidades extra | La 34 acertó. La 35 calculó bien pero omitió el rótulo y la cita del auxiliar. Ahora se añade una traza propia cuando se comprueban las dos funciones. |
| P4, umbral inclusivo | La 34 acertó. La 35 perdió el rótulo inicial en MEDIUM. HIGH llegó tarde. |
| P5, inversión sin mutar | La 34 comparó arrays por identidad con `===` en una prueba inválida. La 35 omitió el rótulo, llegó tarde y no explicitó la mutación actual. |
| P6, entregas | La 34 respondió a tiempo con un dato adicional irrelevante. La 35 recibió HTTP 200 sin texto útil y terminó con `incomplete_stream`. |
| F1, lista no vacía y universal | La respuesta unió hecho y regla en una línea. Hubo rechazo a los 6,44 s. |
| F2, corregir solo el auxiliar | Acierto con las tres referencias en 2,04 s. |
| F3, media de espera | Entregó el método, límites y exclusiones en 6,71 s. El nombre del campo de fecha fue supuesto. |
| F4, redondeo por grupos | Acierto en 2,18 s. Comprobados cero, múltiplo y dos grupos parciales. |

Al reproducir localmente las 13 salidas completas de las revisiones 35 y 36, la 37 pudo presentar 13 con referencias. Se conservaron las comprobaciones negativas de fuente, cálculo y restricciones. Esta repetición solo mide el lector. No cambia ningún resultado en vivo, no recupera el flujo incompleto ni demuestra que las 13 soluciones sean correctas.

## Control local y criterio de publicación

En las 180 peticiones de sensibilidad, las 72 implementaciones, 36 mediciones y 72 lecturas o comparaciones conservaron tarea, fuente y restricciones. Para cada modelo, las preguntas naturales de implementación pasaron de 0/12 a 12/12 y las funciones de medición bien señaladas de 1/6 a 6/6. Se usan las mismas 30 preguntas en tres redacciones con dos configuraciones de modelo. No son 180 preguntas inéditas.

La auditoría de 810 preguntas exige conservar cada referencia anteriormente presente y la categoría esperada. El resultado fue 2.431 de 2.466 pasajes, 788 preguntas completas y 22 con alguna carencia. En el primer pase, tres preguntas recibieron pistas de código ajenas al conjunto de referencia. Se suprimieron al distinguir nombres de tipos y palabras sueltas de funciones pedidas. Quedan pistas adicionales sobre normas en 20 preguntas y sobre propuestas en cinco. No se comprobó individualmente su pertinencia. La cobertura de fuentes no puntúa el contenido de la respuesta.

Para reproducir los controles con el entorno de macOS configurado, ejecutar en serie desde la raíz.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/diagnose_objectives.py" --check > /tmp/whisperbuddy-objectives.csv
python3 -B "$QA/audit_requests.py" --check-coverage
python3 -B "$QA/prepare.py" --check
(cd "$QA" && python3 -B -m unittest discover)
(cd src-tauri && cargo test --locked --offline --tests)
(cd src-tauri && cargo test --locked --offline --lib offline_technical_ -- --ignored --test-threads=1)
```

La comprobación local incluyó 560 pruebas activas de Rust, seis pruebas técnicas adicionales y 20 de Python. La aplicación normal se recompiló para macOS y se verificó la firma local. Las compilaciones instrumentadas y las reuniones ficticias del ensayo se eliminaron.

El ensayo consumió 20 solicitudes repartidas entre ambos modelos. Se detuvo antes de agotar la reserva. Para publicar la mejora como validada siguen haciendo falta dos series nuevas y consecutivas de 30, revisión independiente y medición desde la interfaz, con al menos 24/30 en total y 15/18 en ingeniería en **cada** serie. No se puede sumar el ensayo de desarrollo ni extrapolar tiempos de reproducción local.

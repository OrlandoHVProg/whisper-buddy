# Respuestas de ingeniería con Gemini en WhisperBuddy

2026-12-14 · Pruebas en macOS Apple Silicon · Ediciones locales firmadas

En la 0.1.59, **14 de 30** respuestas a preguntas nuevas fueron correctas, estuvieron respaldadas por citas y llegaron en menos de cinco segundos. En ingeniería cumplieron las tres condiciones **6 de 18**. En la 0.1.65 fueron **5/30** y **2/18** respectivamente. El objetivo sigue sin acreditarse.

El [análisis de regresiones](regresiones-gemini-2026-12-14.md) separa los fallos de contenido, las respuestas tardías, los rechazos y los errores de servicio. Compara las mismas 210 preguntas en ocho versiones y detalla una pérdida de evidencia que el resultado agregado ocultaba.

## Siete tandas nuevas y una referencia anterior

Cada enlace incluye el CSV por pregunta, el diagnóstico de los fallos y los datos sintéticos. Se usó Gemini 3.1 Flash-Lite con respuestas estándar. Las preguntas y proyectos variaron entre versiones. La comparación describe la experiencia de cada tanda. Para aislar un cambio habría que controlar también los datos de entrada y la variación del servicio.

| Versión y serie | Correctas con citas | A tiempo | Ambas | Ingeniería con citas | Ingeniería con ambas | Mediana de guardado en s |
|---|---:|---:|---:|---:|---:|---:|
| [0.1.58 · Crosscheck](validacion-gemini-crosscheck-0.1.58.md) | 14/30 | 20/30 | 10/30 | 6/18 | 2/18 | 3,671 |
| [0.1.59 · Atlas](validacion-gemini-atlas-0.1.59.md) | 16/30 | 26/30 | 14/30 | 7/18 | 6/18 | 2,652 |
| [0.1.60 · Boreal](validacion-gemini-boreal-0.1.60.md) | 14/30 | 21/30 | 11/30 | 6/18 | 4/18 | 3,676 |
| [0.1.61 · Delta](validacion-gemini-delta-0.1.61.md) | 16/30 | 19/30 | 10/30 | 10/18 | 6/18 | 4,469 |
| [0.1.62 · Estela](validacion-gemini-estela-0.1.62.md) | 11/30 | 29/30 | 11/30 | 6/18 | 6/18 | 2,633 |
| [0.1.63 · Faro](validacion-gemini-faro-0.1.63.md) | 13/30 | 27/30 | 12/30 | 6/18 | 6/18 | 2,263 |
| [0.1.64 · Hiedra](validacion-gemini-hiedra-0.1.64.md) | 6/30 | 22/30 | 4/30 | 5/18 | 3/18 | 2,434 |
| [0.1.65 · Iris](validacion-gemini-iris-0.1.65.md) | 11/30 | 15/30 | 5/30 | 5/18 | 2/18 | 4,777 |

Cada tanda debe superar o igualar **24/30 en total y 15/18 en ingeniería**. Para hablar de un resultado sostenido se piden dos tandas consecutivas con proyectos y preguntas inéditos, la misma versión y la misma configuración. La columna de tiempo admite avisos y respuestas con errores de contenido guardados dentro del plazo. Un fallo del servicio sigue contando en el denominador. El plazo estricto se aplica al reloj interno y al que va de Enviar hasta observar el guardado completo.

Entre Atlas e Iris, 87 respuestas de 210 superaron la revisión de contenido y citas. De ellas, 20 excedieron el tiempo. Incluso con latencia cero habrían quedado 123 preguntas por resolver. Estos recuentos agrupan versiones distintas para clasificar fallos y carecen de valor como prueba de estabilidad de una versión concreta.

## Qué cambió

- Se dio prioridad a las declaraciones de las funciones solicitadas, sus auxiliares y las notas vinculadas. El [análisis de fragmentos por archivo](ajustes-gemini-0.1.61.md) permite comprobar el efecto sobre los mismos proyectos.
- El cálculo original, las reglas documentadas y la solución tienen campos diferentes. La revisión 22 pide el resultado del cambio sobre los ejemplos originales. Si se solicita también una prueba, debe incluir sus precondiciones y su resultado. Una medición pide declarar qué registros faltan. Los identificadores internos pertenecen a los campos de referencia. Se conservan las comprobaciones locales de tipo, rango y permisos.
- Se probó `MINIMAL` en Estela. A pesar de las 29 respuestas dentro de plazo, hubo 18 respuestas con citas que fallaron la revisión y un aviso. Faro e Hiedra vuelven a `LOW` e Iris usa `MEDIUM`. Google describe los [niveles de razonamiento admitidos](https://ai.google.dev/gemini-api/docs/thinking) y advierte que [la salida estructurada necesita validación semántica](https://ai.google.dev/gemini-api/docs/structured-output).
- El comprobador aritmético acepta llamadas explícitas a funciones sencillas de JavaScript y TypeScript con hasta tres argumentos enteros. Si una declaración es ambigua o la expresión supera su gramática, se abstiene. No ejecuta archivos de los repositorios.

## Prueba local con los mismos proyectos

Se reconstruyeron sin red las peticiones de cuatro series ya conocidas. El número de casos completos cuenta las preguntas con todas las referencias mínimas incluidas en el JSON final. Los bytes son la suma de las 30 peticiones por serie, incluidos esquema, instrucciones y fuentes.

| Serie | Completas en 0.1.62 | Completas en 0.1.63 | Referencias en 0.1.62 | Referencias en 0.1.63 | Bytes en 0.1.62 | Bytes en 0.1.63 |
|---|---:|---:|---:|---:|---:|---:|
| Atlas | 30/30 | 30/30 | 68/68 | 68/68 | 101978 | 83745 |
| Boreal | 30/30 | 30/30 | 99/99 | 99/99 | 108820 | 90623 |
| Delta | 29/30 | 30/30 | 68/69 | 69/69 | 101791 | 86558 |
| Estela | 29/30 | 30/30 | 102/104 | 104/104 | 112654 | 96558 |

Sobre estas 120 preguntas, la cobertura completa subió de 118 a 120. Los cuerpos pasaron de 425.243 a 357.484 bytes, un 15,9 % menos. Al ampliar un pasaje hasta la función que contiene una variable, se conserva el nombre de la función. Además, la mezcla con notas puede conservar una definición auxiliar que se perdería por su baja coincidencia léxica.

En los controles anteriores siguieron completos 29/29 casos de Field, 193/210 de las siete series históricas, 27/29 de Summit y 28/30 de Crosscheck. En las siete series históricas bajaron las pistas de reglas acertadas de 65 a 64 sobre 82. El resultado de 120/120 se limita a las cuatro series de la tabla.

Esta repetición comprueba la recuperación y el tamaño de las peticiones. No mide la calidad de una nueva respuesta. Cada serie nueva se mantuvo fuera de la evaluación local hasta terminar sus envíos reales.

Al reconstruir las cinco primeras series con la 0.1.64 aparecieron las 460 referencias mínimas de las 150 preguntas. En la nueva serie Hiedra aparecieron 135/139 en 28 preguntas completas de 30. No se registraron rechazos por grupos numéricos en esta serie. El clasificador identificó como explicación cinco de las 18 peticiones de ingeniería. En esos casos el sistema llegó a pedir explícitamente que se omitiera la solución. El detalle está en el [informe de Hiedra](validacion-gemini-hiedra-0.1.64.md).

La 0.1.65 conserva la implementación al pedir que se escriba una prueba y recupera notas sobre pautas aunque se pregunte por el resultado de una función. La revisión 23 reconoce peticiones de diseñar una fórmula general con restricciones y evita presentar cifras de ejemplo en el esquema de respuesta. En la repetición sin red de Atlas a Hiedra se incluyeron las 599 referencias mínimas y se eligió el tipo de respuesta esperado en los 180 casos. Los pasajes de otros archivos subieron de 75/502 a 79/509. Esta comprobación usa preguntas conocidas y queda fuera de los aciertos de Iris.

## Verificación local posterior en 0.1.66

El ensayo con razonamiento medio en Iris dejó 15/30 resultados dentro de plazo y 5/30 aciertos conjuntos. La versión 0.1.66 vuelve a `LOW` en las preguntas técnicas estándar de 3.1. Conserva la configuración de respuestas detalladas y del modelo predeterminado. Distingue las solicitudes de reglas generales, los métodos de medición y las peticiones de modificar una operación. La referencia a una norma vigente puede conservar las notas incluso cuando se pregunta también por el código actual.

La reconstrucción sin red incluyó **756/756 referencias mínimas en 210/210 preguntas ya conocidas**. El esquema eligió el contrato de propuesta en las 126 solicitudes de ingeniería y el de explicación en las 84 restantes. Se corrigieron los cuatro errores de clasificación y la pauta omitida en Iris. Los controles históricos independientes conservaron 29/29 en Field, 193/210 en las siete series anteriores, 27/29 en Summit y 28/30 en Crosscheck.

El [visor de respuestas](../DESIGN.md#lectura-de-respuestas) se comprobó con una respuesta real a una pregunta de Iris sobre traslados de celdas y con un bloque de código sintético. Se verificaron la selección de la cita, el texto que recibe el control de copia y la presentación en un panel estrecho. El formato no modifica la puntuación histórica. La 0.1.66 carece de una nueva medición de precisión con el servicio. Las siete series completas no alcanzaron el objetivo. Para evitar gastar cuota en repeticiones, no se volvieron a enviar las preguntas conocidas.

## Disponibilidad, privacidad y cuota

Las siete tandas con 3.1 sumaron 218 intentos para 210 preguntas. El [piloto separado con 3.5 Flash-Lite](validacion-gemini-delta-0.1.61.md) consumió 12 intentos para diez preguntas y se interrumpió después de seis fallos terminales. Las cinco incidencias 503 de ese piloto incluyeron tres errores dentro de una transmisión que comenzó con HTTP 200. En [Greda](validacion-gemini-hiedra-0.1.64.md) se interrumpió el segundo piloto de 3.5 tras dos esperas de 45 segundos en cuatro preguntas. Los dos pilotos sumaron 17 intentos y solo seis respuestas guardadas de 14 preguntas. Ninguno se puntuó como una serie completa. La app admite un único reintento temprano para código estructurado y vuelve a comprobar los permisos. Se conservan los errores en la medición. La [guía de incidencias de Google](https://ai.google.dev/gemini-api/docs/troubleshooting) distingue un 503 de un 429. Otros desarrolladores han descrito [esperas y errores 503](https://discuss.ai.google.dev/t/gemini-3-1-flash-lite-frequent-503s-and-high-latency-recently/138414), sin que ese informe permita atribuir la causa de cada intento.

El ensayo limita cada serie a 45 intentos, con un máximo de nueve en una ventana de 61 segundos y parada ante un 429. Solo se autorizaron carpetas con código y notas sintéticos. Las respuestas esperadas, los dictámenes y los proyectos personales quedaron fuera del contexto. Las reuniones de prueba se retiraron tras comprobar las copias.

## Reproducción

Los CSV conservan la decisión de contenido de la revisión a ciegas. Los programas locales comprueban las referencias y recalculan los tiempos y umbrales a partir de esas decisiones. Ejecutar desde la raíz con Bash o Zsh.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/prepare.py" --check
python3 -B "$QA/compare.py" docs/gemini-{atlas-0.1.59,boreal-0.1.60,delta-0.1.61,estela-0.1.62,faro-0.1.63,hiedra-0.1.64,iris-0.1.65}.csv
```

Para repetir la prueba local, usar el [entorno de desarrollo](DEVELOPMENT.md) con los datos ya congelados en [technical-qa](../src-tauri/tests/fixtures/technical-qa/). Los informes de cada serie identifican el commit del programa. La comparación requiere las mismas carpetas de datos en ambas revisiones.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
for suite in atlas boreal delta estela faro hiedra iris
do
  WB_TECHNICAL_SUITE="$suite" WB_TECHNICAL_MODEL=gemini-3.1-flash-lite \
    cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
done
```

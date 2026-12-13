# WhisperBuddy 0.1.49 · Validación local

[English](validacion-mac-0.1.49.en.md) · 2026-12-13 · Apple Silicon · Base pública [0.1.48](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.48)

La actualización mejora la recuperación de referencias y reduce la espera de Gemini Live. Las preguntas abiertas de comportamiento siguen siendo el punto débil. Para verificar una decisión, abre el fragmento citado y comprueba la cifra, la condición y el estado de aprobación.

## Gemini en la app instalada · `50ac75c`

**23 de 42 respuestas fueron correctas, con evidencia y en menos de cinco segundos.** La mediana hasta la respuesta completa fue de 4,06 s. En las ocho preguntas inéditas, cinco respuestas cumplieron la rúbrica y dos cumplieron además el plazo. Esta prueba de asistencia técnica por texto queda por debajo del objetivo de ocho de cada diez. Conviene verificar los cálculos, las referencias y el comportamiento ante fallos antes de aplicar una propuesta.

| Tarea | Correctas | Antes de 5 s | Ambas | Mediana total |
| --- | ---: | ---: | ---: | ---: |
| Proponer una solución | 15/28 | 24/28 | 12/28 | 4,36 s |
| Explicar el código | 5/7 | 7/7 | 5/7 | 2,42 s |
| Contrastar código y notas | 6/7 | 7/7 | 6/7 | 2,92 s |
| Total | 26/42 | 38/42 | 23/42 | 4,06 s |

Se puntuó la primera respuesta de `gemini-3.5-flash-lite` en dos entrevistas sin audio, con preguntas manuales en español y longitud estándar. El tiempo incluye la recuperación, la red y la generación hasta terminar. Las medianas de búsqueda local y primer token fueron de 14 ms y 3,49 s. En B01–B12, la mediana de entrada pasó de 7.075 a 4.238 bytes y la duración de 5,31 a 3,92 s. Las respuestas correctas en plazo pasaron de 5 a 10 sobre las mismas 12 preguntas. Una ejecución por pregunta no aísla el efecto de cada cambio.

| Conjunto | Correctas | Antes de 5 s | Ambas | Mediana total |
| --- | ---: | ---: | ---: | ---: |
| [Imprenta B y C](../src-tauri/tests/fixtures/gemini-engineering.json) | 17/22 | 22/22 | 17/22 | 3,41 s |
| [Salas G11–G15 y G18](../src-tauri/tests/fixtures/gemini-code.json) | 2/6 | 6/6 | 2/6 | 4,32 s |
| [Salas T](../src-tauri/tests/fixtures/gemini-transfer.json) | 2/6 | 6/6 | 2/6 | 3,95 s |
| [Inéditas N](../src-tauri/tests/fixtures/gemini-novel.json) | 5/8 | 4/8 | 2/8 | 4,79 s |

Para reproducirlo, crea los archivos de G en la primera entrevista y pregunta primero los seis G indicados, luego T y después N. En otra entrevista, usa solo los archivos de imprenta para B y C. El procedimiento de creación de las dos fuentes figura en la sección de `2b85e35`. Mantén las rúbricas fuera de la carpeta vinculada. Solo N era inédito en esta compilación. Se agruparon las respuestas según lo que pedía cada pregunta. Por ejemplo, N06 se clasificó como explicación del código y se evaluó como diseño.

### Qué falló

Los 94 fragmentos adjuntos coincidieron con sus archivos y líneas. Cubrieron 122 de los 128 pasajes de referencia. Se admite evidencia equivalente para un hecho. En B07 el cálculo era correcto, pero se mencionó una segunda referencia ausente. En T03, Gemini volvió a comprobar la caducidad sin garantizar que la eliminación se aplicara a la misma versión. En C04 recomendó cinco etiquetas donde solo cabían cuatro. La coincidencia del texto de una cita no acredita la conclusión del modelo.

### Búsqueda local y paquete

En cuatro repositorios, sin proveedor externo, la línea de referencia apareció entre las cinco primeras citas en 135/170 consultas, frente a 133 con el motor anterior sobre el mismo contenido. No se perdió ningún acierto. Los tres grupos dieron 120/148, 10/10 y 5/12. En este último grupo, seis respuestas podían fundamentarse con los fragmentos recuperados. Las doce consultas ya se conocían. Los 170 controles de vigencia y acceso pasaron. En otra prueba con 10.000 notas, la indexación tardó 3,64 s y el percentil 95 de búsqueda fue de 2,20 ms.

Pasaron 326 pruebas de Rust y 188 de interfaz. La ejecución ordinaria excluyó 21 pruebas opcionales de Rust y una de interfaz. Se comprobaron aparte la consulta a GitHub, la actualización firmada sobre una copia y nueve integraciones nativas en cada DMG. Clippy mantuvo 34 advertencias. El instalador comunitario y el paquete de actualización contienen las mismas 24 entradas, con idénticos permisos y contenido. El DMG tiene firma ad hoc sin notarizar. Las mediciones de voz y de interfaz que siguen corresponden a compilaciones anteriores.

## Gemini con código y notas · `3dd64a5`

Los [22 controles de imprenta](../src-tauri/tests/fixtures/gemini-engineering.json) terminaron en menos de cinco segundos. **Aprobaron 17**, con 8/12 en ingeniería, 5/5 en comportamiento y 4/5 en contraste. Las citas cubrieron los 66 pasajes exigidos. Una solución evitó una entrega falsa pero omitió la revisión obligatoria.

Se evaluó la primera respuesta completa de `gemini-3.5-flash-lite` por pregunta escrita en español. Se comprobaron cálculos, conclusiones, citas y garantías sobre código y notas ficticios. Al cotejar preguntas y fuentes se excluyó una ejecución de B01–B12 que usó por error los archivos de reuniones.

| Casos | Versión | Correctas | Correctas antes de 5 s | Mediana total |
| --- | --- | ---: | ---: | ---: |
| B01–B12 | Inicial | 8/12 | 5/12 | 5,31 s |
| B01–B12 | `2bd9182` | 8/12 | 8/12 | 2,57 s |
| B01–B12 | `efbed9e` | 9/12 | 8/12 | 3,61 s |
| B01–B12 | `c9c2279` | 9/12 | 9/12 | 3,77 s |
| B01–B12 | `3dd64a5` | 10/12 | 10/12 | 3,34 s |
| B01–B16 y C01–C06 | `c9c2279` | 14/22 | 13/22 | 3,62 s |
| B01–B16 y C01–C06 | `3dd64a5` | 17/22 | 17/22 | 3,26 s |
| [G11–G15 y G18](../src-tauri/tests/fixtures/gemini-code.json) | `2b85e35` | 1/6 | 0/6 | 8,39 s |
| G11–G15 y G18 | `3dd64a5` | 2/6 | 1/6 | 3,86 s |
| [T01–T06](../src-tauri/tests/fixtures/gemini-transfer.json) | `3dd64a5` | 2/6 | 2/6 | 3,67 s |

Los 22 controles incluyen B01–B12. Las seis T, nuevas preguntas sobre reuniones, terminaron en plazo. Solo dos aprobaron. En T03 todavía podía editarse un borrador entre comprobar su caducidad y borrarlo. La muestra pequeña y la repetición de casos conocidos limitan la generalización. Una ejecución por pregunta no garantiza la latencia.

## Gemini con código y notas · `2b85e35`

En la app instalada, `gemini-3.5-flash-lite` respondió por texto a veinte preguntas en español. La entrevista solo tenía acceso a ocho ficheros TypeScript y seis notas Markdown ficticias. Se fijaron los criterios antes de preguntar. Se puntuó el primer intento, incluida la explicación, las citas y, en los diseños, la viabilidad ante fallos. El tiempo va desde la consulta manual hasta la respuesta completa. Esta prueba no mide audio ni Auto-Answer.

Para repetir la prueba usa el [conjunto ficticio](../src-tauri/tests/fixtures/gemini-code.json). En una carpeta vacía, crea los archivos indicados en `files` con su contenido y guarda los ocho archivos de `repo` en un commit Git. Vincula únicamente `repo` como repositorio y `notes` como carpeta Markdown en una entrevista sin otras fuentes, con permiso para Gemini. Mantén fuera el JSON con los criterios. Envía cada `question` en orden, con longitud estándar. Compara el primer resultado con `expected` y verifica cada pasaje de `sources`. Cuenta un fallo si la conclusión es correcta pero el razonamiento o las garantías no lo son.

| Preguntas | Correctas con evidencia | Correctas antes de 5 s | Mediana total |
| --- | ---: | ---: | ---: |
| Comportamiento del código | 8/8 | 7/8 | 3,76 s |
| Código frente a acuerdos y propuestas | 6/6 | 4/6 | 4,43 s |
| Soluciones de ingeniería | 1/6 | 0/6 | 8,39 s |
| Total | 15/20 | 11/20 | 4,84 s |

Las trece preguntas iniciales pasaron de 8 a 11 aciertos entre `b91d6ac` y esta versión. La mediana subió de 1,20 a 3,77 s. Las diecisiete comunes con `fa9b49d` pasaron de 10 a 13 aciertos. De las tres reservadas para el final, dos pasaron y ninguna terminó antes de cinco segundos. En las veinte la mediana de búsqueda fue de 13 ms y la del primer token de 4,51 s. No hubo respuestas cortadas. Cambiaron la búsqueda, las instrucciones y el presupuesto de razonamiento. Una ejecución por pregunta no aísla el efecto de cada cambio.

Las 88 marcas de cita correspondieron a fragmentos registrados. La app recuperó los 49 pasajes exigidos en este ejemplo pequeño. Gemini distinguió los siete minutos de margen en el código de los diez aprobados y los doce en estudio. Propuso bloquear la sala durante la comprobación e inserción. En cambio, su propuesta para evitar duplicados no garantizaba la recuperación tras una entrega fallida. También confundió una estimación puntual con un ahorro mensual y atribuyó reglas al equipo basándose solo en el código. Conviene verificar supuestos y probar los casos límite. El objetivo de ocho respuestas correctas de cada diez en menos de cinco segundos sigue sin alcanzarse en este conjunto.

Un control separado con `gemini-3.8-flash` y los símbolos nombrados acertó el margen en 15,55 s en `f638470`. Una consulta de concurrencia agotó dos veces los 45 s. En `2b85e35`, una consulta sobre duplicados tardó 33,30 s. La operación atómica propuesta podía perder un aviso si la app se interrumpía antes de mostrarlo. Estas pruebas son demasiado pequeñas para comparar modelos en general.

En búsquedas sin enviar código a Gemini, los 88 controles conservaron 75 citas objetivo entre las primeras cinco. En 60 preguntas abiertas, la búsqueda general aportó contexto suficiente en 36 y encontró la cita exacta entre las primeras cinco en 29. Los cuatro pilotos paralelos de preguntas abiertas quedaron por debajo del umbral de cobertura. El percentil 95 optimizado fue de 15,81 ms en esas 60 búsquedas paralelas. En depuración algunos lotes superaron los 100 ms. Con 10.000 notas el índice tardó 3,02 s y el percentil 95 fue de 1,99 ms en 100 consultas.

Pasaron 310 pruebas de Rust. Se omitieron 21 en la ejecución habitual y se comprobaron aparte la actualización firmada sobre una copia y la consulta de la versión pública. Clippy mantuvo 34 advertencias en pruebas. Cada DMG superó nueve comprobaciones nativas. La versión privada para este Mac queda fuera de los archivos de distribución.

## Búsqueda en paralelo durante una reunión · `b91d6ac`

Se probó el [flujo de recuperación](validation.md#recuperación-nativa-con-markdown-y-git) con tres notas de proyecto y un repositorio. Usa las dos búsquedas de la app, el plazo compartido de 400 ms y la selección de cinco citas. Se enviaron las preguntas del piloto directamente al buscador, sin transcribir audio ni consultar a un modelo.

Al actualizar las notas, el piloto con una sola búsqueda pasó de 11 a 10 referencias sobre 12. Al probar las dos búsquedas en paralelo, encontró el permiso de los PDF, pero perdió la función solicitada y el pasaje sobre la versión del esquema. Con los cambios, la búsqueda en paralelo pasó de **9 a 11 referencias de 12**. Ahora conserva el nombre de una función aunque aparezca al final de una pregunta larga y reconoce nombres de archivo escritos como código en Markdown. El atajo de respuesta apareció en la guía de interfaz en lugar del README esperado. El piloto de una sola búsqueda se quedó en 10 de 12. Ambos recuperaron los 43 pasajes del conjunto ficticio y respetaron las quince exclusiones de los dos conjuntos.

Las 60 consultas de comportamiento conservaron sus 36 casos con evidencia suficiente y los 88 controles conocidos conservaron sus 75 coincidencias de línea. Pasaron 299 pruebas normales de Rust. Otras 21 quedaron fuera de la ejecución predeterminada. Se repitieron aparte el piloto nativo, el ensayo mixto con Ollama, la escala de 10.000 notas y la comprobación de actualizaciones firmadas.

## Comportamiento del código y citas de API · `0bf1aea`

En el control final de **diez preguntas inéditas en español**, cinco devolvieron información suficiente para responder, frente a una antes del cambio. Tres incluyeron la línea objetivo, frente a ninguna. Se mantuvieron aparte los ejemplos que ya habían servido para ajustar la búsqueda.

| Consultas | Línea entre las cinco primeras, antes → después | Evidencia suficiente, antes → después |
| --- | ---: | ---: |
| Diez inéditas sobre las bibliotecas plist y url | 0 → 3 | 1 → 5 |
| Cincuenta conocidas sobre WhisperBuddy, serde_json, plist y url | 11 → 26 | 19 → 31 |
| Otra batería de 88 controles conocidos | 64 → 75 | Sin calificación |
| De esos 88, las 30 consultas españolas de la ronda anterior | 13 → 25 | Sin calificación |

Ambos binarios buscaron en los mismos archivos. La referencia era la compilación local descrita en la sección siguiente. Se fijaron las preguntas y las líneas antes de buscar. Se admitió evidencia alternativa solo si el pasaje justificaba la respuesta. En el grupo inédito se recuperaron, entre otros, el método que recorre claves y la explicación del formato de fecha. El ejemplo de sangría del XML y la normalización del esquema de una URL se pudieron resolver por otras líneas. La consulta del índice con y sin Graphify produjo los mismos resultados. Todas las citas comprobadas seguían vigentes y las búsquedas para nube sin consentimiento devolvieron cero pasajes.

En las diez consultas de WhisperBuddy dentro del conjunto de 60, la evidencia suficiente bajó de tres a dos. La mejora se concentró en las bibliotecas plist y url. En los 88 controles dejaron de aparecer las líneas sobre la descarga con suma incorrecta, la espera de la búsqueda en la biblioteca y la confirmación de la frase de paso. En las otras 60 consultas se perdieron tres explicaciones antes suficientes. En la primera evaluación de las diez preguntas inmediatamente anteriores, la evidencia suficiente pasó de tres a cuatro. Tras utilizarlas durante el ajuste pasó a cinco. No se cuentan dos veces.

Los resultados miden **recuperación**, sin garantía sobre la respuesta generada. En una prueba local aislada se pasaron cinco referencias por cada una de diez preguntas conocidas a Gemma 3 4B. Aunque en las diez estaba la línea esperada, hubo tres respuestas completas, una parcial, cuatro erróneas y dos abstenciones. Solo una respuesta completa incluyó las citas numéricas correctas. La mediana fue de 1,84 s. Este ensayo usó una instrucción breve, fuera de la interfaz. Conviene comprobar la condición citada antes de dar una explicación por válida.

Con la compilación optimizada y tres notas de proyecto más el repositorio, se recuperaron 11/12 referencias y se respetaron cuatro exclusiones. La combinación para responder aparecía en la guía de interfaz en lugar del README fijado. El percentil 95 fue de 16,09 ms. Tres pilotos simultáneos con índices independientes registraron 15,97, 16,42 y 16,14 ms. La carga del Mac puede variar. Las 43 consultas con fuentes ficticias recuperaron su pasaje y se respetaron las 11 exclusiones. Indexar 10.000 notas tardó 3,51 s y el percentil 95 de 100 consultas fue de 2,24 ms. En el ensayo mixto nativo Ollama citó los 37 días de la nota y los tres intentos del código de trabajo en 6,71 s durante la compilación.

Pasaron 297 pruebas de Rust y 176 del frontend. La ejecución normal omitió 21 y una, respectivamente. Pasaron 107 comprobaciones de Chromium con el puente Tauri simulado. Se verificaron los dos DMG, nueve comprobaciones nativas en cada imagen, ONNX y la actualización firmada sobre una aplicación temporal. GitHub seguía ofreciendo la 0.1.48. La actualización desde una publicación posterior y el reinicio en otro Mac siguen sin medirse.

## Búsqueda en español y actualizaciones · `fd88221`

En las diez consultas nuevas de esa comparación, **cuatro devolvieron evidencia suficiente para responder**, frente a tres en la base. El código reconoce mejor operaciones ejecutables, llamadas asíncronas contiguas y expresiones sobre tipos, colecciones y límites. No se puede asumir que entienda cualquier pregunta sobre un repositorio.

Se compararon los ejecutables anterior y actual sobre los mismos archivos de cada proyecto. Se fijaron la pregunta, el archivo y la línea antes de buscar. Un acierto exacto exige esa línea entre los cinco primeros pasajes. Para la valoración de evidencia suficiente también se admite una explicación explícita en otra cita. No se generaron respuestas de un proveedor. Las búsquedas sin permiso para la nube no devolvieron pasajes para ese destino.

| Consultas en español | Línea exacta anterior → actual | Evidencia suficiente anterior → actual |
| --- | ---: | ---: |
| WhisperBuddy, cinco inéditas | 2 → 2 | 3 → 3 |
| serde_json 1.0.157, cinco inéditas | 0 → 1 | 0 → 1 |
| WhisperBuddy, diez ya estudiadas | 1 → 5 | 2 → 5 |
| serde_json 1.0.157, diez ya estudiadas | 1 → 5 | 2 → 7 |

La ganancia en la muestra inédita fue una consulta en el segundo proyecto. En una comparación adicional, el control de 58 preguntas conocidas pasó de 45 a 50 líneas exactas. De ellas, las diez preguntas que eran inéditas en `ceab934` pasaron de 4 a 9, y las ocho en español de 2 a 7. Estos casos ya se usaron durante el ajuste. Los resultados históricos de abajo identifican la compilación probada.

Pasaron 176 pruebas de frontend, con una omitida, y 288 de Rust, con 21 opcionales excluidas de la ejecución normal. En Chromium se comprobaron la biblioteca, la autoría de WhisperDev, Ajustes y los flujos de actualización en español e inglés con el puente Tauri simulado. La consulta nativa a GitHub detectó la etiqueta pública `v0.1.48`. En el ensayo del [actualizador](DEVELOPMENT.md#preparar-las-actualizaciones-comunitarias) el plugin real descargó el paquete firmado desde un servidor local, rechazó bytes alterados y una versión distinta de la firmada y sustituyó una app temporal por la válida. La descarga de una versión posterior publicada y el reinicio en otro Mac quedan sin probar.

El piloto de esta compilación de pruebas conservó 11/12 referencias en el repositorio y las notas, 43/43 en las fuentes ficticias y todas las exclusiones. Indexar 10.000 notas tardó 4,81 s, con un percentil 95 de 9,97 ms por búsqueda. Ollama recuperó y citó la nota y el código correctos en 11,55 s durante la compilación. Se verificaron ambos DMG, la carga de ONNX y nueve comprobaciones nativas en cada imagen. La instalación privada se abrió con el historial y los permisos anteriores. El enlace de autoría abrió el sitio de WhisperDev.

## Búsqueda en `ceab934`

La selección de pasajes autorizados ahora considera los filtros SQL y las condiciones en fragmentos contiguos. El índice carga el texto después de ordenar los candidatos. Se mantuvieron los permisos y las exclusiones.

| Línea esperada entre las primeras cinco citas | Anterior | Actual |
| --- | ---: | ---: |
| Tres grupos utilizados durante el desarrollo | 33/38 | 33/38 |
| Diez preguntas de la prueba ciega anterior, ahora conocidas | 5/10 | 8/10 |
| Diez preguntas inéditas en otros módulos | 3/10 | 4/10 |
| De ellas, en español | 2/8 | 2/8 |
| De ellas, en inglés | 1/2 | 2/2 |

En el último grupo se congelaron preguntas y líneas antes de comparar los dos ejecutables sobre el mismo árbol. La mejora fue de una línea en inglés. Al leer también la documentación devuelta, había información suficiente para resolver cinco preguntas, frente a cuatro en la versión anterior. Dos resultados perdieron pistas parciales. Las citas de FTS5 y Graphify coincidieron. Se midió la recuperación de referencias en un solo repositorio, sin generar respuestas.

Con tres notas de proyecto y el repositorio se encontraron 7/12 referencias en primera posición y 11/12 entre las cinco primeras. Se cumplieron las cuatro exclusiones. La compilación optimizada registró 17,54 y 42,50 ms en el percentil 95 en pasadas individuales. Al ejecutar tres pilotos simultáneos con índices independientes se midieron 84,45, 183,64 y 308,08 ms. Dos fallaron el objetivo de 100 ms, con los mismos aciertos. Con Git y Markdown ficticios se mantuvieron 40/43 referencias en primer lugar, 43/43 entre las cinco primeras y 11/11 exclusiones. Indexar 10.000 notas tardó 6,82 s y el percentil 95 de 100 búsquedas fue de 10,07 ms.

En una consulta local con Ollama y Gemma 3 4B, las citas devolvieron los 37 días de una nota ficticia y los tres intentos del código de trabajo, frente a los dos del último commit. Tardó 4,49 s. La misma búsqueda sin permiso de nube no devolvió pasajes para Gemini.

## Comprobación anterior de búsqueda · `d3155bb`

El buscador da más peso a condiciones, límites y alternativas. Encontró 17/18 líneas en las preguntas conocidas, 9/12 en las exploratorias y 7/8 en los otros módulos. Los tres juegos de preguntas estuvieron disponibles durante el desarrollo. Con Git y Markdown ficticios se obtuvieron 40/43 referencias en primera posición y 43/43 entre las cinco primeras. Se cumplieron las 11 exclusiones.

En una comparación ciega se fijaron diez preguntas con sus líneas objetivo antes de puntuar. La compilación previa de 0.1.49 y esta candidata buscaron sobre el mismo árbol. Ambas encontraron 5/10 líneas entre las cinco primeras citas. La primera posición pasó de 2/10 a 3/10 y las tres primeras de 3/10 a 5/10. La candidata ganó la regla de foco del flotante y perdió la que excluye las revisiones heredadas de las decisiones confirmadas. En inglés pasó de 3/5 a 4/5 y en español de 2/5 a 1/5. Se midió solo la búsqueda. El grafo no cambió los aciertos.

Con tres notas de proyecto y el repositorio, ambas devolvieron 11/12 referencias, siete en primera posición, y respetaron las cuatro exclusiones. Durante el ajuste la candidata superó dos veces el objetivo de 100 ms en el percentil 95. Tras limitar la búsqueda descriptiva a 128 candidatos por tipo de fuente y simplificar la comparación de prefijos se midieron 84,73 y 86,96 ms. La compilación previa tardó 73,71 ms en la pasada emparejada. Indexar 10.000 notas ficticias llevó 4,64 s y el percentil 95 de 100 búsquedas fue de 3,52 ms.

En una prueba de principio a fin con Ollama y Gemma 3 4B, el modelo recuperó los 37 días de una nota ficticia y los tres intentos del código local, aunque el último commit indicaba dos. Citó las dos fuentes en 4,48 s. Se verificaron ambas citas y que el acceso para la nube no devolviera fragmentos.

Una comprobación tras actualizar las notas conservó los 11/12 aciertos y las cuatro exclusiones. Con otros procesos activos, las dos compilaciones superaron el objetivo de 100 ms. Se midieron 151,08 ms en la anterior y 122,37 ms en la candidata. Al repetir la prueba se midieron 80,09 y 90,88 ms respectivamente. El rendimiento bajo carga sigue siendo variable.

## Mediciones anteriores de búsqueda

Se usaron índices locales temporales. Las preguntas no se enviaron a un modelo en estas mediciones. Una cita cuenta como acierto si contiene el pasaje esperado o, en las pruebas de código, la línea fijada. La posición se mide entre las cinco primeras citas.

| Prueba | 0.1.48 | 0.1.49 (primer pase) |
| --- | ---: | ---: |
| Markdown y Git ficticios, primera posición | 39/43 | 41/43 |
| Mismo conjunto, primeras cinco | 43/43 | 43/43 |
| Exclusiones correctas | 11/11 | 11/11 |
| Tres notas de proyecto y el repo, primeras cinco | 11/12 | 11/12 |
| Código, 18 preguntas conocidas | 8/18 | 17/18 |
| Comportamiento, 12 preguntas exploratorias | 0/12 | 2/12 |
| Otros ocho módulos, preguntas independientes | 2/8 | 4/8 |

Las 18 preguntas conocidas incluyen cinco con identificadores, cinco descripciones de implementación y ocho preguntas abiertas. La candidata recuperó 5, 5 y 7 líneas respectivamente. Para el permiso de PDF encontró la prueba por sesión en lugar de la línea fijada. Las 12 preguntas exploratorias sirvieron para ampliar el vocabulario. El archivo correcto apareció en 8 de 12, con evidencia suficiente en dos consultas y parcial en tres. Los ocho casos independientes se fijaron por separado. Se ganaron tres líneas y se perdió una sobre la validación de pendientes. La primera posición se mantuvo en 1/8. Con el grafo vigente y con FTS5 se obtuvieron los mismos aciertos. Estas muestras de un solo proyecto no permiten inferir la exactitud de las respuestas de un modelo.

La comparación con notas reales detectó una regresión al buscar una constante en mayúsculas. Tras corregir la prioridad de las declaraciones explícitas se recuperaron ocho citas en primera posición y pasaron los cuatro controles de exclusión. Las consultas de comportamiento pueden costar más. En el conjunto exploratorio, bajo carga compartida, la mediana de las medianas de FTS5 subió de 62 a 98 ms. El límite de búsqueda en la aplicación sigue siendo 400 ms.

Tras editar las notas se repitieron las 12 preguntas. Se encontraron 10 referencias en la versión anterior y 11 en la candidata, con siete en primera posición en ambas y las cuatro exclusiones respetadas. La referencia que faltaba era el atajo de **Responder** en el README en inglés. Al pedir una combinación de teclas, la búsqueda ahora da prioridad a las líneas donde aparecen juntas la acción y las teclas. La [guía de interfaz](interface.en.md) con **⌘↩** pasó a primera posición. Se conserva la puntuación de 11/12 porque el archivo esperado seguía siendo el README. Un control adicional con seis formulaciones en inglés y español pasó de cuatro a seis resultados con la combinación entre las cinco primeras citas. Se usaron esas preguntas durante el ajuste.

En dos pasadas de Ollama con Gemma 3 4B sobre la transcripción guardada del guion bilingüe de 50 minutos, las diez respuestas de cada pasada cumplieron los criterios de contenido y citas en cinco segundos. Las medianas de 678 y 657 ms se midieron desde la pregunta ya transcrita, antes del ajuste de atajos.

En el [piloto local](validation.md#recuperación-nativa-con-markdown-y-git), Ollama con Gemma 3 4B identificó los 37 días de una nota ficticia y los tres intentos configurados en Git, aunque el último commit indicaba dos. Se abrieron las dos citas y el acceso para la nube devolvió cero fragmentos. La consulta en frío tardó 6,76 s. En una pasada con 10.000 notas, el índice tardó 5,68 s y el percentil 95 de 100 búsquedas fue 5,24 ms. Bajo carga concurrente se midieron también 19,36 s y 30,77 ms.

## Diez preguntas distintas con Auto-Answer

Se reprodujeron las mismas dos pistas ficticias a velocidad normal en cinco entrevistas con Parakeet Ultra Auto. Cada una tenía diez intervenciones locales y diez preguntas remotas en español e inglés, con pausas, correcciones y negativas. Sin adjuntos, notas, repositorios, sesiones previas ni grabación WAV. Solo Live recibió audio. Flash recibió texto. La revisión comprobó la respuesta y el turno citado en cada caso.

| Versión y proveedor | Respuestas con el dato y la cita | Mediana desde petición | Menos de 5 s desde petición | Mediana desde fin del turno | Menos de 5 s desde fin |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0.1.49 previa · Live | 9/10 | 3,99 s | 9/10 | 6,14 s | 0/10 |
| `d3155bb` · Live | 10/10 | 3,91 s | 9/10 | 5,28 s | 3/10 |
| `d3155bb` · Flash | 7/10 | 2,31 s | 5/10 | 4,45 s | 4/10 |
| `ceab934` · Flash | 10/10 | 0,51 s | 10/10 | 1,85 s | 10/10 |
| `ceab934` · Live | 10/10 | 2,05 s | 10/10 | 3,36 s | 9/10 |

El tiempo de petición termina al completarse la respuesta. El segundo reloj estima la espera a partir de la marca final del turno transcrito y la hora de guardado de la respuesta. Incluye la confirmación de voz y el margen de Auto-Answer. No cronometra el último fotograma de la interfaz. Las medianas incluyen solo respuestas con el dato y la cita. Se contaron aciertos con datos y citas de los turnos pertinentes, con las diez preguntas como denominador.

La primera versión omitió la pregunta que comenzaba por «Wait a second». En `d3155bb`, Live recuperó el límite corregido de doce usuarios. La espera mediana previa al envío bajó de 2,17 a 1,37 s. La última respuesta separó los 30 días aprobados de los 90 propuestos sin aprobar, con una cita por cada cifra. Fue la más lenta de Live, con 6,73 s desde el fin de turno. En la primera pregunta, Live respondió en español a una pregunta en inglés. La transcripción también confundió «se encarga» con «se carga», aunque se identificó a la responsable correcta. Flash dejó tres preguntas sin respuesta y etiquetó como «Propuesta» dos respuestas factuales. La tabla cuenta esas dos porque se comprobó el dato y la cita. En la última consulta recuperó ambas citas y mostró el acuerdo como pendiente de revisión humana.

En `ceab934` Flash seleccionó turnos y la aplicación mostró las palabras originales con sus citas. La corrección de ocho a doce usuarios quedó visible dentro de la cita, en el idioma de la intervención. El acuerdo de 30 días se marcó para revisión y los 90 días se mantuvieron como propuesta sin aprobar. Live respondió con una frase corta y conservó las dos referencias en la última pregunta. Las dos modalidades alcanzaron el objetivo de ocho respuestas con evidencia en menos de cinco segundos desde el final de la voz en este guion. La prueba usa voces sintéticas y no mide habla espontánea, explicaciones largas ni consultas abiertas sobre código.

En una reproducción acelerada de las dos pistas del guion de 50 minutos, adelantar el cálculo de Parakeet mantuvo las mismas 34 intervenciones confirmadas, sus límites, los canales y los textos. Se midieron 30 errores sobre 396 palabras antes y después.

## Primeras mediciones de Gemini

Se reprodujeron dos pistas bilingües sintéticas a velocidad normal en una entrevista sin adjuntos, fuentes ni reunión anterior. Se preguntó por el acuerdo de 30 días y el cambio pendiente a 90. Se repitió la misma pregunta, con lo que aumentó el número de intervenciones. Las muestras miden la espera hasta la respuesta completa y no sustituyen diez preguntas distintas con habla espontánea.

| Proveedor y entrada | Tiempo total | Tramas de audio enviadas |
| --- | ---: | ---: |
| Flash | 0,756 s | 0 |
| Live con voz, tres intentos | 5,069 / 3,872 / 3,704 s | 23 cada uno |
| Live con silencio digital | 2,545 s | 0 |
| Live en pausa | 3,298 s | 0 |

En un control con 0.1.48 se midieron 15,49 s con voz y 10,76 s en pausa. Con la entrega al terminar la generación, antes de recortar el silencio, se midieron 5,63 y 3,41 s. El modelo Live predeterminado aprovecha el evento [generationComplete](https://aistudio.google.com/api-reference/live#BidiGenerateContentServerContent). Si los tokens del servicio llegan después, el registro puede carecer de ese dato. Los contadores locales son independientes. Cuando hay voz continua, recortar los extremos en silencio puede no ahorrar ningún byte.

Las tres respuestas con voz mantuvieron el acuerdo y la negativa. Dos mencionaron 90 días sin citar el turno que contenía esa cifra. La tercera omitió la cifra propuesta. Se añadió después el aviso de plazos sin respaldo literal, probado con texto, cifras y palabras en ambos idiomas. El aviso no modifica las citas. **Contrastar** señala también los grupos sin citar. Comprueba los textos antes de decidir. La presencia de dos citas no demuestra que la conclusión sea correcta.

## Alcance y distribución

Las primeras mediciones de Gemini y el ensayo de Ollama corresponden a la instalación de validación `059de98`, anterior al aviso de plazos, al ajuste de los bytes de entrada y a los últimos cambios en el índice. La llamada de 50 minutos sigue documentada en [0.1.48](validacion-mac-0.1.48.md). El historial y los permisos se verificaron contra una copia con la app cerrada.

Pasaron 176 pruebas de frontend, con una omitida, y 280 de Rust en `ceab934`, con 19 opcionales excluidas de la ejecución normal. Se ejecutaron aparte pruebas de recuperación, permisos, escala, historial, migración y Ollama. Pasaron 97 casos en Chrome con el puente Tauri simulado, las pruebas nativas de PDF, Vision y calendario y seis comprobaciones sin conexión del empaquetado. Clippy conserva las mismas 34 advertencias de la base. El análisis de npm no encontró vulnerabilidades conocidas en las dependencias instaladas.

La primera actualización de un índice antiguo puede ocupar CPU y retrasar otras escrituras del índice. Las migraciones grandes preparan los metadatos antes de escribir, verifican la identidad de cada referencia y reconstruyen FTS5 en una transacción por repositorio. Con 2.048 fragmentos sintéticos se midieron 533 ms al reemplazarlos uno a uno y 23 ms en lote. Actualizar una copia parcialmente migrada de cinco repositorios tardó 77,51 s y repetirla 239 ms, con comprobación de integridad después de cada pasada. Conserva una [copia antes de actualizar](whisperbuddy.md#datos-y-copia-del-mac).

La [distribución comunitaria](DEVELOPMENT.md#empaquetar-para-apple-silicon) ofrece el código y un DMG con firma ad hoc. Se comprobaron la firma, el manifiesto de recursos, la integridad y la carga de ONNX. El paquete local privado se mantiene aparte. Developer ID y la notarización quedan fuera de esta distribución. No se envió nada a Apple. La descarga publicada sigue siendo la 0.1.48.

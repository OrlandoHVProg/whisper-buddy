# Auditoría de las peticiones técnicas a Gemini en WhisperBuddy 0.1.56

2026-12-14 · 29 preguntas de Summit · Reconstrucción local del modo Entrevista con Git y Markdown

**El cuerpo de las 29 peticiones ocupa un 26,3 % menos al construirlo con la 0.1.56.** La mediana baja de 5.721 a 4.206 bytes. Se conservan 87 de las 91 referencias mínimas de la rúbrica en ambas ejecuciones. También desaparecen siete opciones de cita que el propio lector habría rechazado por falta de contenido.

El ensayo construyó los objetos JSON y comprobó el lector de citas en memoria. **No se enviaron peticiones a Gemini.** La reducción de bytes no permite deducir cuántos tokens habría cobrado el proveedor, cuánto habría tardado ni si habría resuelto mejor las preguntas.

## Qué se compara

- La [prueba original de Summit](validacion-gemini-summit-0.1.54.md) se hizo con las versiones 0.1.53 y 0.1.54. Hubo seis aciertos con citas dentro del plazo entre treinta preguntas. No se guardaron los cuerpos de aquellas peticiones. El [CSV original](gemini-summit-0.1.54.csv) identifica los casos, incluida la incidencia de espacios en T08.
- Para esta auditoría se reutilizaron las otras 29 preguntas, incluidos los errores de servicio, con sus fuentes ficticias. Se comparó el constructor de la 0.1.55, con la prueba de `5f9b09c`, y el de la 0.1.56, `624cb20`. El [piloto de la 0.1.55](validacion-gemini-piloto-0.1.55.md) fue otro ensayo y no aporta respuestas a esta comparación.
- La [prueba local](../src-tauri/src/whisperbuddy/local_context/technical_coverage.rs) reconstruye el índice y prepara cada pregunta manual en longitud Estándar para `gemini-3.5-flash-lite`. En las 29 parejas coinciden la pregunta, el nivel de razonamiento y el máximo de salida. Hay 27 consultas con `MEDIUM` y 2.560 tokens de límite, y dos con `LOW` y 2.048.

## Tamaño y contexto por consulta

Los tamaños se expresan en bytes UTF-8. Cada columna de totales suma las 29 consultas. La mediana describe una petición individual.

| Medición | Total 0.1.55 | Total 0.1.56 | Mediana 0.1.55 | Mediana 0.1.56 |
| --- | ---: | ---: | ---: | ---: |
| Cuerpo JSON completo | 157.948 | 116.363 | 5.721 | 4.206 |
| Instrucciones del sistema | 40.526 | 25.944 | 1.421 | 907 |
| Esquema de respuesta | 41.219 | 31.449 | 1.614 | 1.202 |
| Contexto de fuentes | 57.187 | 41.524 | 1.933 | 1.404 |
| Pregunta con su separador | 5.917 | 5.917 | 204 | 204 |
| Extractos seleccionados | 159 | 159 | 5 | 5 |
| Extractos de archivos fuera de la referencia | 87 | 87 | 3 | 3 |
| Pasajes ofrecidos para citar | 183 | 175 | 6 | 6 |
| Pasajes sin letras ni cifras | 7 | 0 | 0 | 0 |

El cuerpo incluye la estructura JSON, los caracteres de escape y la configuración. Las partes de texto se miden una vez decodificadas y el esquema se mide en JSON compacto. Por eso la suma de las partes no coincide con el cuerpo completo. Los últimos cuatro renglones son recuentos.

Las 29 peticiones se redujeron entre 700 y 2.069 bytes cada una. En 27 coincidieron el orden, la ruta, las líneas y el texto concatenado de cada extracto. En ese subconjunto el total pasó de 146.760 a 108.206 bytes, también un 26,3 % menos. En I06 varió una nota secundaria y en E07 cambió el intervalo de una función secundaria. Por tanto, de los ocho pasajes de diferencia entre versiones, siete corresponden a bloques sin contenido alfanumérico. El octavo coincide con un cambio de intervalo en E07.

La [preparación de pasajes](../src-tauri/src/whisperbuddy/providers/code_answer.rs#L57) une las líneas de puntuación al bloque vecino y conserva el texto. El [ensayo del lector](../src-tauri/src/whisperbuddy/providers/tests.rs#L3077) verificó 176 claves utilizables en la reconstrucción de la 0.1.55 y 175 en la de la 0.1.56. En la primera se ofrecían además las siete claves inútiles. La cifra anterior de 175 publicada para la 0.1.55 corresponde a otra ejecución del índice. Las elecciones secundarias pueden variar.

La nueva petición prescinde de la guía posicional e incluye pistas de operación solo en los dos primeros extractos cuando corresponden. El número de pistas pasó de 41 a 20. Se eliminaron también nombres de encabezado ya presentes en el texto y marcas de archivo sin cambios. Las rutas relativas, los intervalos y las claves de pasaje siguen disponibles. En ambas ejecuciones, 27 de las 29 consultas incluían al menos un archivo ajeno a los mínimos. Es una aproximación al contexto adicional. La rúbrica no enumera necesariamente todos los archivos útiles.

## I10 en detalle

La pregunta pide contrastar una prueba de imprenta firmada y modificada después de la firma en modo digital y en papel. En el envío histórico de la 0.1.53 la respuesta ignoró una rama de la disyunción. Las dos reconstrucciones posteriores incluyen el mismo fragmento de `press/proof.ts`, líneas 3 a 5, y el acuerdo de `guides/proof.md`, líneas 1 a 3.

```ts
return p.signed && (p.mode === 'digital' || !p.revised);
```

| Parte de la petición, abreviada en español | Constructor 0.1.55 | Constructor 0.1.56 |
| --- | --- | --- |
| Comprobación de la función | Respetar la agrupación y recordar que un operando falso no resuelve toda la disyunción. | Sustituir los booleanos en cada caso. Comprobar primero los paréntesis. El ejemplo `true && (true \|\| false)` da verdadero. |
| Contexto adicional | La guía menciona también `leafCount` y su extracto incluye una pista de redondeo. | Se conserva el mismo extracto, sin la recomendación de redondeo ni la guía. |
| Evidencia | Cinco extractos, cinco pasajes. | Los mismos cinco extractos y pasajes. |
| Cuerpo completo | 4.780 bytes | 3.491 bytes |

La comprobación manual muestra por qué importa la rama digital. Con `signed` y `revised` verdaderos, `!revised` es falso. En digital la primera alternativa del paréntesis es verdadera y el código deja imprimir. En papel son falsas ambas alternativas y lo impide. El acuerdo exige firmar de nuevo en los dos modos. Solo el modo digital contradice el acuerdo. Esta es la solución de referencia explicada a partir de las fuentes, no una nueva respuesta observada.

## Ramas que conviene distinguir en el diagnóstico

**Recuperación.** En ambas reconstrucciones, el grupo histórico de la 0.1.53 reunió 38/40 pasajes mínimos y 12/14 preguntas completas. El de la 0.1.54 reunió 49/51 y 14/15. Faltaron `I03#3`, `I08#2`, `E03#3` y `E03#4`. El número después de la almohadilla indica la posición en `sources` de la [batería](../src-tauri/tests/fixtures/technical-qa/summit/rubrica.md), empezando por uno. Las otras 239 preguntas conservaron 29/29 completas en `field` y 192/210 en los controles.

**Intención y formato.** La [selección de instrucciones](../src-tauri/src/whisperbuddy/providers/flash_code.rs#L886) distingue explicación, contraste, cambio, medición y plan de pruebas. Los esquemas con `proposal` y `verification` pasan de 17 a 18. El único cambio de ruta es E03, que pedía el resultado actual y una implementación. La nueva versión reserva campos para ambos objetivos, aunque sigue faltando parte de la evidencia de esa pregunta. En la 0.1.56 hay 16 solicitudes de cambio y dos de medición. Las otras 11 son descriptivas o de contraste. Ninguna de estas preguntas aisló la rama dedicada solo a diseñar una prueba.

**Generación y lectura.** En la 0.1.56 los [contadores de petición](../src-tauri/src/whisperbuddy/providers/request_stats.rs) distinguen el tamaño del cuerpo preparado de `modelOutputBytes`, que mide texto del último intento antes de procesarlo y puede ser parcial. Una respuesta puede fallar por flujo incompleto, JSON o campos inválidos, referencias ausentes, tipo de fuente incorrecto, operación ajena o cálculo contradictorio. El [motivo de verificación](../src-tauri/src/whisperbuddy/providers/code_answer.rs#L221) permite localizar esa etapa. El estado `accepted` solo certifica que pasó los controles ejecutados. Para juzgar la solución se necesita comprobar los resultados y el respaldo de cada afirmación.

**Transporte.** La [regla de reintento](../src-tauri/src/whisperbuddy/providers.rs#L2182) permite en esta ruta un segundo intento tras un HTTP 503 sin texto inicial si, sumando la espera, aún caben 2.850 ms dentro de los cinco segundos. Para los demás errores transitorios elegibles reserva 4.092 ms. Un 429 no se reintenta en esta ruta. La reconstrucción no midió disponibilidad, tiempo de respuesta ni ahorro de cuota.

## Reproducción sin red

Usar una copia de la revisión `624cb20` con el [entorno de desarrollo](DEVELOPMENT.md) preparado y las dependencias de Cargo ya disponibles. La variable `WB_AUDIT_SYNTHETIC` habilita la salida de cuerpos solo en la prueba de datos ficticios. El siguiente comando, desde la raíz del proyecto, muestra totales y medianas sin escribir cuerpos en disco.

```sh
set -o pipefail
source scripts/macos-env.sh
cd src-tauri
WB_AUDIT_SYNTHETIC=1 cargo test --locked --offline --lib offline_technical_coverage \
  -- --ignored --nocapture 2>&1 | python3 -B -c '
import json, statistics, sys
rows = []
for line in sys.stdin.buffer:
    if not line.startswith(b"synthetic_body="):
        continue
    raw = line.rstrip(b"\r\n").split(b"=", 1)[1]
    body = json.loads(raw)
    parts = body["contents"][0]["parts"]
    context, question = (p["text"] for p in parts)
    sources = json.loads(context)["sources"]
    spans = [p["text"] for s in sources for p in s["passages"]]
    system = body["systemInstruction"]["parts"][0]["text"]
    schema = body["generationConfig"]["responseJsonSchema"]
    compact = json.dumps(schema, ensure_ascii=False, separators=(",", ":"))
    rows.append([len(raw), len(system.encode()), len(compact.encode()),
                 len(context.encode()), len(question.encode()), len(sources),
                 len(spans), sum(not any(c.isalnum() for c in t) for t in spans)])
assert len(rows) == 29
for key, values in zip("body system schema context question sources spans empty".split(), zip(*rows)):
    print(key, sum(values), statistics.median(values))
'
```

Para recuperar la línea base, usar una copia aparte de `5f9b09c`. En la función de prueba `verify_passage_contract` de `src-tauri/src/whisperbuddy/providers/tests.rs`, añadir únicamente `eprintln!("synthetic_body={body}");` después de construir `body` y repetir el comando. La 0.1.55 carece del interruptor de impresión. En las dos revisiones, ejecutar la prueba sin la variable ni la tubería muestra la cobertura y las claves comprobadas. La recuperación puede elegir otros extractos en caso de empate. Registrar cualquier diferencia antes de interpretar el cambio de tamaño.

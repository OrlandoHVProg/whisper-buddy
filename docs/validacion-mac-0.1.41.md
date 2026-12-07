# WhisperBuddy 0.1.41 en macOS Apple Silicon

[English](validacion-mac-0.1.41.en.md)

Seguimiento de la [validación de 0.1.40](validacion-mac-0.1.40.md). Los casos de navegador con puente simulado y los ensayos con servicios reales se registran por separado.

## Respuestas locales

Gemma 3 4B, servido por Ollama en este Mac, pasó las diez consultas con contenido y citas en cinco ejecuciones del corpus de 50 minutos. En 0.1.40 el último ensayo falló las diez. En 0.1.41 la respuesta al final conserva la decisión de 30 días y cita el turno donde se propusieron 90 días. La selección de fuentes toma entre 624 y 797 ms con el modelo cargado. Las pruebas dirigidas citaron una nota ficticia y un repositorio Git en 757–827 ms. El ensayo generativo sobre si conviene unificar nueve pipelines propuso comprobaciones paralelas, aislamiento donde haga falta y una forma de probar el fallo de una comprobación, en 2,66 s. [Resultados por pregunta y repetición](validacion-ollama-0.1.41.md).

La respuesta se compone con los pasajes originales después de validar los identificadores. Si se usa un resumen editado se muestra como revisión. Un acuerdo inferido de una frase que niega o pone en duda la aprobación se vuelve a evaluar al leer el historial. Las revisiones explícitas del usuario conservan su autoridad. Cuando Auto-Answer reúne una pregunta y una rectificación explícita, Ollama busca el dato de la pregunta rectificada y la interfaz conserva la intervención completa.

### Seguimiento técnico sobre inserciones concurrentes

Con el mecanismo explícito en una fuente recuperada, la guía local conserva `INSERT … ON CONFLICT … DO NOTHING RETURNING …` y la cita. En el aislamiento predeterminado `READ COMMITTED`, la inserción ganadora devuelve una fila y la que encuentra el conflicto devuelve cero. Con un aislamiento más estricto, se contempla reintentar toda la transacción si la base devuelve `40001`. La segunda pasada reprodujo el seguimiento «¿Y cómo lo implementaríamos?» y corrigió el reconocimiento de ese inicio al responder desde un turno. La guía recupera la versión actual del turno citado para dar seguimiento al caso de concurrencia. Una consulta sobre la versión del motor y una pregunta sobre iniciar sesión con SSO conservan su ruta habitual.

PostgreSQL 17.10 local confirmó 20 pares de inserciones concurrentes contra una clave única. Cada par dejó una fila y la operación con conflicto devolvió cero. El máximo fue 28,6 ms por par, incluida la lectura final. Al revertir la primera transacción, la segunda pudo insertar. Se observó `40001` al repetir la carrera bajo `REPEATABLE READ` y `SERIALIZABLE`. [Referencia de PostgreSQL](https://www.postgresql.org/docs/17/sql-insert.html).

## Prueba comparativa con Google Meet

En la primera pasada, con 0.1.40, dos cuentas de prueba participaron en una llamada privada de Meet en Chrome 157.0.8103.79 y macOS 26.6.2. Un WAV ficticio entró por el micrófono local. El otro se emitió con el micrófono virtual del segundo cliente, pasó por Meet y se capturó en la salida de audio del anfitrión. Las cámaras y el micrófono del anfitrión en Meet estuvieron silenciados. Las medidas se alinean con los WAV desde su inicio, descontando el tramo de preparación que precedió a la cinta.

La primera pasada confirmó los 34 turnos previstos y cero adicionales. El error estricto por palabra fue 5,21 % en español y 8,33 % en inglés. Del final de la voz a SQLite, la mediana fue 1,476 s y el p95, 1,621 s. Gemini Flash-Lite dio nueve respuestas útiles con cita, cinco en cinco segundos o menos de extremo a extremo. La respuesta final tardó 4,87 s y citó el acuerdo de 03:00, la confirmación de 03:13, la propuesta de 22:45 y su aplazamiento en 23:00.

| Caso comparativo | Resultado |
|---|---|
| Error del proveedor | Se seleccionó deliberadamente un modelo de Gemini inexistente en la sesión ficticia. La petición alcanzó Google y devolvió HTTP 404 en 195 ms. La app ofreció reintentar y las dos pistas siguieron guardando turnos. Una vez restaurado Flash-Lite, una consulta manual devolvió 27 incidencias con cita al turno remoto del intervalo en 784 ms. |
| Cambio de salida | En 30:28 se eligió una entrada virtual que entregaba silencio. El turno del micrófono en 30:32 siguió. La salida de Meet se restauró en 30:55 y volvió a capturarse el turno remoto en 31:00. El flujo PCM mantuvo continuidad y la base no registró un hueco. |
| Pregunta oral guardada como afirmación | La frase de 14:01 quedó como «Podemos activar la integración de Slack.» en el texto guardado. Auto-Answer la dejó pasar para evitar responder a una afirmación. Al pedir una respuesta sobre esa misma frase con la ruta de Ollama de 0.1.41, citó en 628 ms la condición registrada en 12:59, que exige la aprobación de Seguridad. |

La ruta de Ollama de 0.1.41 también pasó **10 de 10** en **628–779 ms** con los 34 turnos guardados por la primera Meet y el texto literal de cada consulta. La repetición con la pregunta compuesta que recibió Auto-Answer también acertó los diez casos. En esa repetición, la rectificación del formato recibió CSV con la cita de 01:34 en 770 ms. Esta medición empieza al buscar en la transcripción ya guardada y termina con el texto validado.

## Segunda llamada real de 50 minutos con 0.1.41

Se repitieron los mismos WAV a velocidad normal en el paquete instalado, con Gemma 3 4B y Auto-Answer. La tabla mide desde el fin de voz hasta la persistencia de una respuesta cuyo contenido y citas cumplen el caso. Las dos primeras mediciones corresponden a Meet y la última a dos entradas virtuales nativas.

Se confirmaron los 34 turnos previstos, 14 de micrófono y 20 remotos, sin turnos adicionales. El error estricto por palabra fue 5,21 % en español y 9,31 % en inglés. Del fin de voz a SQLite, el p50 fue 1,515 s y el p95, 1,669 s. La pausa dividió la grabación en dos partes por pista. Se conservaron los cuatro WAV mono a 16 kHz.

| Caso | Dato citado | 0.1.40, Meet con Flash-Lite | 0.1.41, Meet con Ollama | 0.1.41 definitiva, entradas virtuales con Ollama |
|---|---|---:|---:|---:|
| Factura | ABC74, 04:17 | 7,83 s | 5,30 s | 3,58 s |
| Responsable | Camilla, 06:48 | 7,96 s | 3,24 s | 3,24 s |
| Presupuesto | 58 euros, 10:02 | 3,14 s | 3,09 s | 3,09 s |
| Permiso de Slack | Visto bueno de Seguridad, 12:59 | Sin solicitud automática | Consulta manual en 666 ms | Consulta manual en 711 ms |
| Formato de exportación tras rectificar | CSV, 01:34 | 3,18 s | 3,27 s | 3,37 s |
| Envío de factura por correo | Se indica que no se debe reenviar, 04:17 | 3,28 s | 3,23 s | 3,27 s |
| Auditoría | 27 incidencias, 24:55 | 9,07 s | 3,20 s | 3,22 s |
| Reintentos | Seis, 25:20 | 8,76 s | 3,16 s | 3,58 s |
| Fecha de la lista | 4 de diciembre de 2026, 06:48 | 3,26 s | 5,28 s | 3,77 s |
| Retención | 30 días confirmados y propuesta de 90 días, 03:00 y 22:45 | 4,87 s | 3,42 s | 3,64 s |

La pasada de Ollama dio nueve respuestas automáticas útiles. Siete llegaron en cinco segundos o menos. La meta inicial era ocho. En Slack, la frase oral quedó como afirmación. Al consultarla manualmente con el texto exacto, la app abrió la cita a la restricción. Auto-Answer guardó una sola respuesta a la pregunta rectificada sobre exportación. Durante la llamada, el presupuesto pasó del texto provisional de 42 euros al turno final que deja 42 sin efecto y aprueba 58. Se guardó un solo turno.

La respuesta sobre la fecha abrió otro proceso de Ollama tras reanudar la captura. La aplicación preparaba el tamaño de contexto predeterminado del servidor y después pedía 8.192 tokens al hacer la consulta. En dos comparaciones controladas, la configuración anterior preparó 131.072 tokens y reemplazó el proceso en la primera pregunta. Al preparar 8.192 tokens, conservó el proceso en ambas repeticiones. La misma consulta completa pasó de 2,27 s a 0,57 s con la misma cita. La prueba A/B mide desde el envío de la consulta. Las columnas de Meet conservan las mediciones anteriores al ajuste.

En el paquete de cierre se repitieron los cuatro fragmentos de audio de la factura y la fecha durante 65 s por dos entradas virtuales nativas. La aplicación precargó Gemma con 8.192 tokens desde un estado sin modelo cargado y conservó el mismo proceso al pausar y reanudar. Las dos respuestas se guardaron con sus citas. La factura tardó 3,10 s de extremo a extremo y 897 ms desde el envío. La fecha tardó 3,16 s de extremo a extremo y 813 ms desde el envío. Se guardaron los cuatro turnos esperados y un hueco de pausa por pista. Esta repetición mide únicamente los dos casos que superaron cinco segundos en Meet.

## Piloto completo en el paquete definitivo

Los 50 minutos volvieron a reproducirse a 1× con el DMG de cierre y dos entradas virtuales nativas del Mac. **Nueve de diez** preguntas obtuvieron respuestas automáticas útiles, con cita y en cinco segundos o menos. La mediana fue 3,369 s y el p95, 3,768 s desde el fin de voz hasta guardar la respuesta. La consulta final citó el acuerdo de 30 días, su ratificación y la propuesta de 90 días en 3,635 s. La transcripción de la pregunta sobre Slack volvió a quedar como afirmación. Al consultar manualmente esa frase, la app citó la aprobación de Seguridad en 711 ms.

Se guardaron 34 de 34 turnos con IDs distintos, 14 de micrófono y 20 de audio remoto. No hubo turnos adicionales. Del fin de voz a SQLite, la mediana fue 1,485 s y el p95, 1,635 s. El error estricto por palabra fue 5,73 % en español y 9,80 % en inglés. Se reabrió la reunión en 601 ms con las mismas intervenciones, huecos y citas. SQLite devolvió `ok`.

El mismo proceso de Gemma conservó el contexto de 8.192 tokens tras el corte y la pausa. El fallo local devolvió HTTP 404 en 27 ms y dejó disponible Reintentar. Al restablecer el modelo, la consulta de recuperación citó 27 incidencias en 1,042 s. El cambio de fuente remota mantuvo la captura del micrófono. La pausa separada dejó dos huecos de 7,849 s y 7,851 s. Una frase sobre qué decisiones seguían abiertas quedó sin clasificar desde la captura.

El resumen de Ollama se guardó en 11,11 s con cuatro citas, pero omitió el acuerdo de 30 días y la propuesta de 90 días. La extracción local también omitió ambos puntos. Se conservó la misma sesión para la [validación de la corrección](validacion-mac-0.1.42.md).

| Controles de la segunda Meet | Resultado |
|---|---|
| Servicio de respuestas | Con un modelo local inexistente, Ollama devolvió HTTP 404 en 7 ms y apareció Reintentar. Se guardaron dos intervenciones durante el fallo. Ya restaurado el modelo, la pregunta oral sobre auditoría citó únicamente ese turno y su cifra correcta. |
| Fuentes y pausa | Se cambió la fuente remota durante 27,02 s sin pausar. El micrófono siguió transcribiendo y volvió el audio remoto. Una pausa separada, dentro de un silencio del guion, creó y cerró dos huecos, de 7,12 s y 7,13 s, en el reloj original. |
| Cita desde Asistencia | Al abrir la cita de los seis intentos, el foco llegó al turno exacto. «Volver a la sugerencia» devolvió el foco a la misma respuesta. |
| Reapertura y Markdown | Al reabrir el registro en 991 ms, se conservaron los 34 turnos y las mismas citas de retención. La app guardó Transcripción, Acta, Tickets y Brief en 715 ms desde la confirmación de destino. |

La primera exportación conservó los 34 anclajes y 49 referencias válidas. Marcó como acuerdo un comentario de 46:29 sobre separar lo decidido de lo que seguía abierto. La corrección deja sin clasificar esa mención a decisiones previas y respeta los acuerdos revisados por el usuario. Al abrir el historial en el paquete de cierre, el comentario conservó su turno en la transcripción y salió del Acta, los tickets y el brief. El Acta mantuvo los 30 días en Acuerdos y los 90 en Propuestas pendientes. Los cuatro archivos regenerados conservan 34 anclajes y 44 enlaces válidos.

## Privacidad y recepción de pantalla

El segundo cliente confirmó tres rutas distintas. En pantalla Retina completa la ventana flotante desapareció con la privacidad activa, apareció al desactivarla y volvió a desaparecer al reactivarla durante la misma presentación. En ventana y pestaña el receptor vio solo la superficie de prueba elegida, incluso en los controles con la privacidad desactivada. La captura nativa de 3456 × 2234 confirmó los dos estados. En la región fija del flotante, la diferencia RGB agregada respecto al mismo fondo descubierto fue de 0,00032 puntos con protección y 186,51 sin protección. [Rutas y alcance](screen-sharing.md).

## Ventana y preparación

| Caso | Comprobación |
|---|---|
| Dos pantallas | Ensayo nativo AppKit en la pantalla externa a 1× y la Retina integrada a 2×, en ambos sentidos. La prueba de interfaz recupera marco y posición al salir del flotante, también con un área menor y origen negativo. |
| Foco en preparación | Se reprodujo una devolución tardía del foco a Nombre que podía recibir lo escrito en Contexto. Se corrigió el momento de la selección de foco. Pasaron cinco repeticiones del flujo de edición y calendario tras la corrección. |
| Entregables | El árbol de accesibilidad de WKWebView expuso el diálogo, las pestañas y el contenido. Flecha derecha activó Acta y cerrar devolvió el foco a Entregables. |
| PDF | PDFKit extrajo texto y Vision procesó un PDF escaneado, conservando la página 1. Las pruebas de interfaz con puente simulado verificaron consultas y apertura de citas. |
| Ajustes después de consultar el historial | La segunda inspección vio el diálogo nativo y pudo guardar los entregables incluso cuando la herramienta de inspección devolvió un árbol vacío. WebKit repitió 25 veces la apertura y el cierre de Ajustes después de una respuesta en una reunión finalizada, con el diálogo visible, accesible y sin errores de página. |

## Batería automatizada de la compilación

| Entorno | Resultado |
|---|---|
| TypeScript y Vitest | Compilación correcta. 100 pruebas pasaron y 1 omitida. |
| Rust en Apple Silicon | 186 pruebas pasaron en 5,12 s. La suite base omite 17 casos de activación explícita. Los tres de Ollama se ejecutaron aparte con el modelo real. |
| Chromium con puente Tauri simulado | 89 casos pasaron entre las suites de interfaz, experiencia de usuario, resumen, fuentes y ciclo de sesión. El flujo de calendario pasó cinco repeticiones adicionales. |
| WebKit con puente simulado y AppKit nativo | Comprobación dirigida del cambio de escala, geometría, ventana flotante y foco. |
| Docker Desktop y Chromium | 11 casos pasaron, incluida autenticación, persistencia, copia en 202 ms y restauración en 2,70 s. |

## Instalación

Se verificaron el DMG arm64, su firma y los avisos dentro del paquete. El requisito de firma y el auxiliar que lee las credenciales coinciden con la instalación anterior. Tras guardar la 0.1.40 y una copia de SQLite, la actualización a `/Applications/WhisperBuddy.app` tardó 3,63 s. La 0.1.41 abrió con las mismas 15 reuniones, 2.292 intervenciones, 11 huecos, 36 respuestas y 4 borradores del momento del cambio. SQLite mantuvo el esquema 12 y devolvió `ok` en su comprobación de integridad. Estas cifras incluyen las sesiones ficticias que ya existían al instalar.

La compilación del piloto se instaló en 3,76 s. La instalación de cierre incorporó el ajuste de precarga y la corrección de etiquetas. Su SHA-256 es `659d5324c96973ca7ba7b12ca87c8d77cc2a99c9d813e70bb89e68c135aa4fd6`. Conservó las 18 reuniones, 2.330 intervenciones, 13 huecos, 49 respuestas y 4 borradores del momento de instalarla. SQLite mantuvo el esquema 12 y su verificación devolvió `ok`.

## Comprobaciones en el paquete instalado

| Caso | Resultado |
|---|---|
| Meet corta con dos voces | El paquete guardó el acuerdo en la pista de micrófono y la confirmación del segundo cliente en Audio remoto. Al elegir Chrome como aplicación de audio durante la llamada, también capturó un saludo nuevo emitido por el segundo cliente. |
| Clave guardada de Gemini | Flash-Lite usó la clave anterior sin mostrar un aviso tras la actualización. |
| Justificación de Flash-Lite | El primer ensayo contestó los 30 días en 2,28 s y añadió un motivo ausente en las fuentes. Para las preguntas explícitas sobre acuerdos y aprobaciones, Flash-Lite ahora selecciona identificadores y la app construye la respuesta con el texto citado. La consulta exacta después del cambio confirmó los 30 días con la cita original en 781 ms, sin la justificación añadida. |
| Eco con los altavoces del Mac | Los WAV confirmaron que el micrófono físico también oyó la voz que salió por los altavoces. La correlación de las dos señales fue 0,886 a +40 ms. La app descartó la repetición del micrófono y guardó exactamente una intervención en Audio remoto. |
| VoiceOver | Con VoiceOver activo, se navegó a Acta desde Transcripción con los controles de VoiceOver y se expuso Acuerdos. Al cerrar, el foco volvió a Entregables. La preferencia del Mac volvió a su estado previo. Se comprobó la navegación mediante accesibilidad y foco. |
| Citas en PDF de texto y escaneado | Se importaron dos PDF ficticios de una página, con 0 y 1 página OCR respectivamente. Ollama respondió 30 días en ambas consultas y ambas respuestas citaron solo los dos PDF. Cada cita abrió la página 1 de su archivo. La respuesta en inglés tardó 6,46 s y la respuesta en español, 1,94 s. Parte de la búsqueda en las notas habilitadas agotó los 400 ms presupuestados y la interfaz lo indicó. |
| Guía SQL desde una intervención | En el paquete de cierre, «¿Y cómo lo implementaríamos?» devolvió la guía local en 413 ms. Explicó las cero filas en caso de conflicto, `READ COMMITTED` y el reintento ante `40001` con un aislamiento más estricto. La cita de 00:06 abrió la intervención revisada donde constaba la sintaxis exacta. |

## Audio bilingüe con referencia humana

Se reprodujeron a 1× dos pistas de 39,7 s en el arnés del motor nativo compilado con el código de `d4af68d`. La muestra incluyó nueve turnos de conversaciones anotadas y un control sintético. Se usó detección de idioma automática y el mismo audio para ambos motores. Se anotaron por separado los errores sobre los turnos humanos. [Bangor Miami Corpus, Deuchar y Parafita Couto, 2011](https://talkbank.org/biling/access/Bangor/Miami.html).

| Motor | Turnos confirmados | Error de palabra total | Error en voz humana | P95 tras fin de voz |
|---|---:|---:|---:|---:|
| Parakeet Ultra | 10/10 | 17,8 % | 18,9 % | 1,82 s |
| Whisper Turbo | 10/10 | 19,2 % | 20,5 % | 10,61 s |

Ambos motores sustituyeron «can’t» por «can» en el mismo turno humano. Ninguno emitió texto en el silencio. La latencia corresponde a este arnés de depuración y a este fragmento. Queda la comprobación de campo en una conversación espontánea de Meet con dos participantes y cambios de idioma, con cotejo humano de cifras y negaciones. [Método de reproducción](../scripts/whisperbuddy-stt-headtohead.py).

## Vocabulario de proyectos en Whisper Turbo

El generador pronunciaba «vector» en las intervenciones que esperaban «Vektaro». Se corrigió la entrada para sintetizar el nombre como «Vectaro» y se conservó «vector» en los controles. Se compararon idénticos WAV de dos pistas en español fijo y en inglés fijo. Con el contexto aplicado al confirmar, la grafía correcta pasó de 0/6 a 6/6 y el error total bajó de 12,0 % a 4,3 %. Los dos casos conservaron los 12 turnos y el refuerzo no cambió los cuatro usos de «vector». El p95 de confirmación fue de 2,43 s sin contexto y 2,45 s con contexto. [Generador](../scripts/whisperbuddy-stt-vocabulary-fixture.py).

## Repetición

1. Ejecuta las suites de [validación reproducible](validation.md).
2. Usa la [batería de Ollama](validacion-ollama-0.1.41.md) con los dos WAV y la salida de Parakeet de la llamada de referencia.
3. Usa dos clientes de Meet y [la llamada ficticia de 50 minutos](call-fixture.md) para probar la ruta de audio. Verifica cada forma de [presentación](screen-sharing.md) en el cliente que recibe. Registra el desplazamiento del reloj de captura respecto al inicio de las pistas.
4. Para repetir la comparación de vocabulario, prepara Whisper Turbo y ONNX Runtime con las instrucciones de [desarrollo](DEVELOPMENT.md). Ejecuta desde la raíz:

```bash
fixture="$(mktemp -d /tmp/whisperbuddy-vocabulary.XXXXXX)"
python3 scripts/whisperbuddy-stt-vocabulary-fixture.py "$fixture" --rounds 3
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
export WB_COMPARE_ENGINE=whisper-turbo WB_COMPARE_LANGUAGES=es,en WB_COMPARE_SPEED=1
export WB_COMPARE_FIXTURES="$fixture"
export WB_COMPARE_MODEL="$HOME/Library/Application Support/com.orlandohurtado.whisperbuddy/models/whisper_cpp/ggml-large-v3-turbo-q5_0.bin"
unset WB_COMPARE_WHISPER_CONTEXT WB_COMPARE_WHISPER_CONTEXT_ES WB_COMPARE_WHISPER_CONTEXT_EN WB_COMPARE_WHISPER_CONTEXT_PREVIEWS
(cd src-tauri && cargo test --locked --lib compare_local_transcribers_in_real_time -- --ignored --nocapture)
export WB_COMPARE_WHISPER_CONTEXT_ES="$(cat "$fixture/context-es-verified.txt")"
export WB_COMPARE_WHISPER_CONTEXT_EN="$(cat "$fixture/context-en.txt")"
(cd src-tauri && cargo test --locked --lib compare_local_transcribers_in_real_time -- --ignored --nocapture)
python3 scripts/whisperbuddy-stt-headtohead.py "$fixture/schedule.json" \
  "$fixture/whisper-turbo.jsonl" "$fixture/whisper-turbo-context.jsonl" \
  --json "$fixture/resultados.json" --markdown "$fixture/resultado.md" --evidence "$fixture/medicion.json"
```

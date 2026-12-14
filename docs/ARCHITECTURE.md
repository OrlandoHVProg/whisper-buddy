# Arquitectura de WhisperBuddy

[English](ARCHITECTURE.en.md)

WhisperBuddy corre en Apple Silicon con un proceso Rust y una interfaz React en WKWebView. Tauri expone el IPC del producto. [Procedencia y licencia](provenance.md) · [Entorno de desarrollo](DEVELOPMENT.md).

## Entradas

| Capa | Punto de entrada | Responsabilidad |
| --- | --- | --- |
| Interfaz | `src/main.tsx` → `src/whisperbuddy/Workspace.tsx` | Biblioteca, preparación, directo, historial, revisión y resumen. Una sola ventana `launcher` cambia a modo flotante durante la captura. |
| IPC | `src/whisperbuddy/api.ts` y `src-tauri/src/lib.rs` | Tipos TypeScript, comandos registrados y eventos. Los comandos del producto tienen prefijo `wb_`. |
| Arranque macOS | `src-tauri/src/lib.rs`, `build.rs`, `tauri.conf.json` | Recuperación de capturas y borrados, índice local, configuración de la ventana y compilación de los puentes Objective-C. Registra `single-instance` y `dialog`. |
| Captura, modelos y credenciales reutilizados | `src-tauri/src/audio/`, `stt/`, `credentials/` | CPAL y Core Audio, Parakeet con ONNX Runtime, Whisper.cpp, instalación de modelos y acceso al Llavero. |

### Ventana de macOS

Desde la 0.1.57, `launcher` conserva la `NSWindow` con título para que AppKit gestione el zoom, el menú Ventana y los Spaces. `lib.rs` activa `__WB_MAC_TITLEBAR__` solo en macOS. `overlay_macos.m` oculta los botones nativos al arrancar y al salir de pantalla completa. `WindowControls.tsx` integra cerrar, minimizar y maximizar o restaurar en la barra principal y en directo. `capabilities/launcher-macos.json` limita estos permisos a esa ventana. ⌥ clic en maximizar abre la pantalla completa. En ella, el mismo botón permite salir y se desactivan el arrastre de la barra, minimizar y abrir el flotante.

El flotante reutiliza esa ventana sin bordes y sin activar la app. El puente de `overlay.rs` guarda el estilo y el comportamiento en Spaces, procura conservar el foco al cambiar de estilo y restaura la ventana al salir. Rechaza la transición desde pantalla completa o si AppKit carece de `_setPreventsActivation:`. Los estilos están en `src/whisperbuddy/workspace.css`, la exclusión de capturas en `privacy.rs` y los atajos globales en `answer_shortcut.rs`. [Diseño](../DESIGN.md).

## Captura y memoria

En Ajustes, `AudioProbe.tsx` llama a `capture/probe.rs` para comprobar durante diez segundos las dos fuentes elegidas. Comparte la exclusión mutua de la captura y usa los mismos dispositivos. Devuelve un estado por pista a partir del nivel y la llegada de muestras. Cierra los dispositivos al finalizar o cancelar. No inicializa el transcriptor, el grabador ni la memoria de audio para Live.

Con Whisper Turbo y un idioma fijo, `whisperbuddy/vocabulary.rs` elige en segundo plano un nombre de proyecto de las fuentes vigentes, con el título, la preparación y los adjuntos como señales de relevancia. Ambas pistas comparten la pista textual y verifican el permiso al confirmar. El detector de voz se ejecuta antes de aplicar el vocabulario. [Diseño y validación](local-context-design.md#graphify-y-comprobación-de-citas)

`transcript_context.rs` conserva grafías técnicas de hasta 16 intervenciones recientes de la misma reunión, compartidas entre micrófono y audio remoto con los dos motores. Solo aprende al guardar una intervención confirmada. Restituye mayúsculas y separaciones si coinciden letras y cifras. Una sustitución de una letra exige que el provisional del mismo turno también contenga el término y que el término técnico sea inequívoco. Las grafías restauradas no sirven como nueva evidencia. SQLite conserva el texto original para la revisión. Al reanudar, el contexto parte de los últimos turnos de esa reunión.

```mermaid
flowchart LR
    Mic[Micrófono CPAL] --> Cap[Captura por pista y VAD]
    Remote[Audio remoto de Core Audio o entrada virtual] --> Cap
    Cap --> STT[Parakeet Ultra o Whisper Turbo]
    STT -->|Provisional| UI[Workspace]
    STT -->|Confirmado| DB[(meetings.sqlite3)]
    DB -->|wb-caption y consulta del historial| UI
    DB --> Assist[Asistencia y resumen]
    LC[(local-context.sqlite3)] --> Assist
    Assist -->|Respuestas con citas| UI
```

1. `capture.rs` abre las fuentes y conserva el reloj de la sesión. Cada pista se remuestrea con fase continua y filtro antialias. Sonora delimita los turnos y Silero VAD comprueba que contengan voz antes de cada inferencia. El motor genera parciales sobre el audio acumulado y decodifica todo el turno al confirmarlo con el mismo identificador. Parakeet Ultra detecta el idioma en ambas pistas. Su pausa normal es de un segundo, con un límite de 20 s y una pausa de 450 ms a partir de los 14 s. Whisper Turbo puede fijar el idioma elegido en la reunión y usa Metal en Apple Silicon. Whisper verifica la evidencia del decodificador y retira el provisional si el final se descarta. Las fuentes se pueden cambiar durante la llamada. Si el formato o la frecuencia de la salida cambian, `macos_system_capture.rs` reabre el tap de Core Audio con el formato actual y marca el primer bloque recuperado. `capture_loop` mide el hueco entre bloques y el motor separa los turnos a ambos lados. Si el motor se detiene, `capture_loop` lo reinicia con identificadores nuevos. `echo.rs` descarta la voz del micrófono que repite la pista remota mientras se dice.
2. `memory.rs` guarda cada intervención confirmada con su ID, minuto, pista y hablante disponible. El evento de confirmación incluye la fila guardada y sustituye al provisional con el mismo ID. Los puntos de control permiten cerrar huecos tras una interrupción. El medidor y el WAV retenido siguen recibiendo muestras si se cae el transcriptor. Cada pista puede recuperar su transcriptor por separado.
3. `memory/exports.rs` genera una revisión de los cuatro Markdown con citas. La vista, el portapapeles, el guardado y la publicación usan ese mismo contenido hasta que se actualiza la revisión. `summary.rs` recorre la transcripción confirmada y restituye con su cita los acuerdos, requisitos y propuestas explícitos que falten en el borrador. Deja esos puntos por revisar y tiene en cuenta las correcciones y las revisiones guardadas. `summary_export.rs` guarda el borrador revisado en el destino que elija el usuario. El renderizador de PDF usa AppKit y Core Text.

El selector de transcripción usa el idioma para calcular la etiqueta de recomendación y resolver identificadores antiguos o desconocidos de las opciones guardadas. Conserva una elección válida al cambiar el idioma. Los pesos de motores retirados siguen en `models/` y las comparaciones de voz pueden cargarlos desde sus datos de prueba. [Selección de motor](interface.md).

## Asistencia y fuentes

`providers.rs` combina búsqueda FTS5 en toda la sesión, contexto reciente, páginas de PDF y texto pertinente de hasta tres capturas por consulta. Vision procesa cada PNG fuera de la ruta de audio. El permiso de Gemini pertenece al ID de la captura y se reinicia al reemplazarla.

La vista `accessible_documents` aplica el ámbito de los PDF y las exclusiones de cada sesión. La búsqueda para Gemini exige además un permiso por sesión y documento antes de ordenar y limitar las páginas. Las copias reciben un ID nuevo. Los permisos anteriores de PDF no se heredan. El proveedor comprueba los adjuntos de la consulta y de las propuestas que se vayan a ampliar, incluso al reintentar una consulta.

macOS identifica los sustantivos de la pregunta en el equipo. FTS5 y una segunda consulta a la misma vista de permisos reúnen hasta 20 páginas en total. El modelo E5 incluido en la app compara hasta 48 fragmentos sin conexión. La caché en memoria conserva hasta 512 vectores de pasajes por huella del contenido. No guarda identificadores de documento, texto ni preguntas. Cada uso exige volver a leer el mismo pasaje con los permisos vigentes. Si el modelo no carga, sigue disponible la búsqueda por palabras.

En Entrevista, `memory/pdf_search.rs` distingue una pregunta sobre un dato concreto de un cálculo que combina fuentes. Busca hasta tres pasajes principales según el tema, la cercanía de las palabras y la función de cada documento. Puede añadir dos extractos de apoyo. Para llegar a seis exige al menos tres archivos y un máximo de dos pasajes por archivo. Para llegar a siete u ocho exige cuatro archivos y señales de relevancia adicionales. Las consultas directas tienen un límite conjunto de 4.200 caracteres y las comparaciones que requieren síntesis admiten hasta 7.200. Se comprueba que la frase atribuya el dato y la unidad al sujeto correcto antes de ampliar el contexto. Una pregunta anclada conserva el turno como primera cita. El nombre del archivo orienta la búsqueda. La prueba de cada afirmación debe aparecer en el texto autorizado. [Recuperación de PDF en entrevistas](pdf-retrieval.md).

`local_context/` obtiene candidatos FTS5 por separado de las notas y repos autorizados. Conserva los resultados parciales si se agota el tiempo o falla una búsqueda. En repos con un grafo Graphify vigente, aprovecha sus relaciones para localizar el código. Verifica la cita contra el archivo actual y usa FTS5 si el grafo falta o está desactualizado. [Diseño del contexto local](local-context-design.md).

### Consultas técnicas de Gemini Flash

Las consultas manuales de longitud estándar con Gemini Flash-Lite usan una respuesta estructurada cuando las fuentes son fragmentos Git y, opcionalmente, notas Markdown. Quedan fuera las consultas con un turno seleccionado, preparación inicial, intercambio previo, otras fuentes o búsqueda factual. `providers/flash_code.rs` distingue ejecución, contraste, medición, pruebas y propuesta de cambios. Las instrucciones se separan de los extractos, que se tratan como datos sin autoridad para dar órdenes. La pregunta original cierra la petición.

Las preguntas completas que nombran un símbolo compuesto también pueden activar la búsqueda de funciones auxiliares. En archivos breves de JavaScript y TypeScript, la búsqueda local puede seguir una llamada directa si el símbolo se importa por nombre desde un módulo vecino. Al combinar fuentes, se puede conservar una definición inequívoca ya verificada sin desplazar notas. Si un fragmento local se amplía al cuerpo completo de la función, se conserva el nombre de esa función. `memory/technical/selection.rs` da prioridad a la implementación que usa el tipo identificado. Si el tema está claro, descarta archivos con poco respaldo y conserva las dependencias, los nombres explícitos y las coincidencias ambiguas. Cuando la pregunta nombra una función declarada y hay una nota vinculada, la 0.1.61 prioriza las notas de esa operación y sus auxiliares. Sin un vínculo claro, conserva la selección amplia. La búsqueda respeta los permisos y el plazo de la consulta. La petición solo conserva las pistas de llamadas que se pueden resolver en los fragmentos autorizados del mismo repositorio y señala los pasajes que solo contienen importaciones.

`providers/code_answer.rs` asigna a cada extracto de hasta 12 líneas una sola clave de cita. Los extractos mayores se agrupan en un máximo de cuatro pasajes literales. Se mantienen los primeros 1.600 caracteres por fuente. En la revisión 23 de la petición, cada hecho (`fact`) se vincula a sus pasajes (`refs`) en la ejecución de Git (`actual`) o las reglas documentadas (`decisions`). Al explicar una ejecución, cada regla citada exige los resultados por ejemplo (`outcomes`). En las mediciones se pide `missing` incluso cuando hay registros suficientes, en cuyo caso se deja vacío. En el resto de consultas es opcional. Sigue siendo obligatorio declarar la ausencia si no se acredita la implementación. Las propuestas llevan `proposal` y `verification`. En cambios de código y planes de medición, `goal` recoge las restricciones y `verification` aplica la propuesta a los ejemplos originales. El esquema solo ofrece `witness` cuando la petición combina un cambio y una prueba. En las cadenas se piden listas entre paréntesis para evitar grupos numéricos ambiguos. Las preguntas que solo piden una prueba mantienen sus propios campos. Cuando se solicitan un cambio y una prueba, la petición requiere ambos. Antes de contrastar una regla se calcula por separado el resultado del código. En esta ruta Gemini 3.5 Flash-Lite usa razonamiento bajo y 3.1 Flash-Lite usa razonamiento medio. El clasificador distingue una fórmula general con restricciones de un cálculo concreto y un cambio propuesto de uno ya aplicado. Pedir una prueba nueva conserva la búsqueda de código de producción. Al preguntar por una pauta se admiten notas aunque también se solicite el resultado del código. El campo `actual` recoge el cálculo original y `verification` se reserva para los resultados corregidos. Las reglas se contrastan por separado. Las respuestas detalladas conservan su propio presupuesto.

El evaluador local de JS y TS comprueba llamadas explícitas a funciones de uno a tres parámetros enteros y un único retorno compatible. Se abstiene en caso de ambigüedad, expresiones no admitidas o enteros fuera del intervalo seguro. El código de los repositorios nunca se ejecuta durante esta comprobación.

Rust espera el final `STOP`, vuelve a comprobar las fuentes y valida las referencias de cada tipo antes de mostrar la respuesta. Rechaza referencias incrustadas y distingue grupos numéricos ambiguos (`inline_numeric_group`). Estas comprobaciones no demuestran que cada afirmación sea correcta. `providers/request_stats.rs` mide bytes del cuerpo JSON, sus partes y la salida, además de contar fuentes y pasajes. Las métricas excluyen el contenido. Las partes decodificadas no suman necesariamente el tamaño del cuerpo serializado. El cliente descuenta de la pausa por 503 el tiempo transcurrido desde las cabeceras, también en errores dentro del flujo.

[Validación de Gemini 0.1.58](validacion-gemini-crosscheck-0.1.58.md) · [Atlas en la 0.1.59](validacion-gemini-atlas-0.1.59.md) · [Boreal en la 0.1.60](validacion-gemini-boreal-0.1.60.md) · [Delta en la 0.1.61](validacion-gemini-delta-0.1.61.md) · [Estela en la 0.1.62](validacion-gemini-estela-0.1.62.md) · [Faro en la 0.1.63](validacion-gemini-faro-0.1.63.md) · [Hiedra en la 0.1.64](validacion-gemini-hiedra-0.1.64.md) · [Iris en la 0.1.65](validacion-gemini-iris-0.1.65.md) · [Comparativa de ingeniería](validacion-ingenieria-gemini-2026-12-14.md).

### Proveedores y contexto

Ollama recibe las consultas por loopback. Gemini Flash usa HTTPS con SSE y reutiliza el cliente HTTP de preguntas durante el proceso. Las métricas guardan la preparación local, los instantes de envío, llegada de cabeceras y primer texto por intento, y los recuentos de fragmentos y citas por tipo. El intervalo hasta cabeceras incluye el transporte y la espera del endpoint. Gemini Live abre un WebSocket por consulta. El backend usa el proveedor y el modelo guardados en la reunión. Comprueba el permiso de audio antes de cada envío de Live y cancela el trabajo pendiente al revocarlo. Los extractos de fuentes locales y el resumen completo tienen sus propias autorizaciones. [Configuración y datos de cada proveedor](whisperbuddy.md#proveedores).

Para responder desde una línea, el contexto mantiene la intervención seleccionada como primera cita y toma hasta cuatro intervenciones previas de los últimos 40 segundos en ambas pistas. El texto combinado orienta la búsqueda en la reunión, los PDF y las fuentes autorizadas. La preferencia de longitud modifica la instrucción para cada proveedor y el límite de salida en las respuestas de texto de Flash y Ollama.

El asistente prepara intervenciones para la conversación. Una propuesta empieza con una posición que el usuario puede expresar y puede ampliar con un mecanismo técnico, sus riesgos y una comprobación. Las preguntas para los participantes se redactan cuando el usuario las pide. Las consultas generativas manuales, ancladas y automáticas comparten esta instrucción.

En consultas factuales con Ollama y preguntas explícitas sobre decisiones pasadas con Flash-Lite, `providers/factual.rs` pide una selección breve de identificadores. Rust valida los números contra las fuentes recuperadas y construye citas con su texto original. Si una pregunta abarca un acuerdo y una propuesta, puede incorporar el turno donde se hizo la propuesta cuando la relación es inequívoca. En propuestas sobre una inserción concurrente cuyo mecanismo PostgreSQL consta en la evidencia, `providers/technical.rs` explica el conflicto y la fila devuelta con una respuesta local verificada. Un seguimiento puede recuperar por ID el turno citado en la respuesta anterior dentro de la misma reunión.

`autoAnswer.ts` espera el turno remoto definitivo y descarta preguntas narradas cuyo desenlace aparece en el mismo turno. `providers.rs` guarda cada respuesta final visible con sus citas verificadas, incluidas las referencias agrupadas en un corchete. `wb_answers` recupera el historial y comprueba los permisos vigentes de las citas.

`summary.rs` extrae puntos con evidencia y cruza todos los bloques. La síntesis conserva la prueba literal del compromiso y puede completar el objeto de una acción con una segunda cita cuando la referencia es inequívoca. Las clasificaciones propuestas forman parte del borrador. La revisión de las intervenciones se conserva en SQLite.

### Reintentos y disponibilidad de Flash

El modelo de texto predeterminado es `gemini-3.5-flash-lite`. Desde la 0.1.57 se puede elegir `gemini-3.1-flash-lite` con la misma ruta estructurada. Un 503 sin pausa muestra «Gemini no está disponible temporalmente (503). Reintenta en unos segundos». `Workspace.tsx` reconoce `(503)` y ofrece cambiar de 3.5 a 3.1 o de otro Flash a 3.5 si sigue seleccionado el modelo que falló. El cambio guarda el modelo solo para esa reunión. **Reintentar** requiere otra acción. Si la pregunta usaba una selección de archivos, hay que volver a elegirlos.

- **Transporte.** `providers.rs` reintenta con el mismo modelo y vuelve a comprobar permisos. Para errores 500, 502, 503 o 504 por HTTP o SSE admite hasta dos reintentos, con esperas de 500 y 1.000 ms más 0–125 ms aleatorios. El 429 indica un límite de uso y requiere `Retry-After` para reintentar. Se respeta la espera mayor, se descartan esperas de más de 2 s y deben quedar más de 2 s del límite de 45 s tras la espera. Se borra cualquier borrador fallido.
- **Código estructurado en la 0.1.62.** Como máximo un reintento y ninguno por 429. El tiempo transcurrido más la espera debe ser inferior a 2.150 ms para un 503 por HTTP o SSE y a 908 ms para los demás errores admisibles. Se descarta el contenido parcial del intento anterior antes de mostrar la respuesta. Se comprueba de nuevo al terminar la espera. Los 5 s son un objetivo para decidir si reintentar. Una generación en curso puede tardar más.
- **Pausa desde la 0.1.57.** `providers/availability.rs` cuenta consultas manuales y automáticas de Flash por modelo en memoria, hasta 32 modelos por proceso. Dos consultas consecutivas que terminan en 503 activan una pausa de 30 s. El primer fallo caduca 5 min después de su espera. Un resultado distinto rompe la racha. Se respeta el tiempo restante de `Retry-After` incluso en el primer 503. Durante la pausa se bloquean nuevos envíos y reintentos con el aviso «Gemini no está disponible (503). Espera {n} s o cambia de modelo». El aviso indica los segundos restantes, redondeados hacia arriba. La pausa excluye resúmenes y Gemini Live.

## Persistencia e integraciones

`integrations_macos.m` obtiene un fotograma válido del contenido que se eligió en el selector de ScreenCaptureKit y detiene la captura. Solo convierte ese fotograma a PNG para la vista previa. El adjunto y el OCR se generan al confirmarla. [Recorrido de captura](integrations.md#adjuntar-una-captura).

Los datos locales están en `~/Library/Application Support/com.orlandohurtado.whisperbuddy/`.

- `meetings.sqlite3` (esquema 13) guarda reuniones, su grupo y la ocurrencia de calendario cuando se conoce, las opciones de preparación, turnos, huecos, PDF, permisos por sesión y capturas con su OCR. También guarda el borrador de resumen y su revisión anterior, respuestas con referencias de citas e índices `segment_fts` y `page_fts`.
- `local-context.sqlite3` (esquema 3) guarda los extractos, permisos de fuentes locales y exclusiones por sesión. La selección de permisos se realiza antes de consultar FTS5. Cada ruta se indexa una sola vez. Los permisos de reunión o perfil de la misma ruta comparten `root_id`. Tras la primera pasada de cada arranque, el refresco salta los archivos cuyo tamaño y fechas no cambiaron, y el estado de Git se reutiliza hasta que cambian `HEAD`, el índice o la rama. Una misma instancia coordina las escrituras de vinculación y actualización del índice. El escaneo permanece fuera de las transacciones.
- `models/` contiene los modelos descargados y `recordings/<id>/` las pistas WAV retenidas por elección del usuario.
- Las claves y los tokens pueden guardarse cifrados en el Llavero. Gemini también admite un archivo local protegido con Argon2id y XChaCha20-Poly1305 que se desbloquea con una contraseña durante la ejecución. En la entrega de firma local, un auxiliar firmado estable custodia la clave de Gemini. El proceso principal y el auxiliar comprueban sus firmas entre sí y se comunican por tuberías privadas. Ajustes migra de forma explícita el elemento anterior. El auxiliar conserva su huella entre actualizaciones de la app para que el permiso del Llavero siga siendo válido.

`integrations_macos.m` conecta PDFKit y Vision para PDFs y OCR, EventKit para la lectura del calendario y ScreenCaptureKit para el selector de pantalla. El archivo privado opcional de `deploy/` recibe únicamente reuniones que se publican desde la app. [Integraciones](integrations.md) · [Copia del Mac](whisperbuddy.md#datos-y-copia-del-mac) · [Archivo privado](self-hosted.md).

El borrado confirma primero la eliminación de la sesión y registra la limpieza pendiente. El índice local revoca los permisos de esa sesión y retira los fragmentos de las rutas que ya no tienen permisos. Las retiradas de al menos 5.000 fragmentos reconstruyen FTS5 en una transacción. La limpieza elimina después los archivos propios de la sesión y, si queda interrumpida, se reintenta al abrir la app. [Validación del borrado](validacion-mac-0.1.44.md).

## Actualizaciones de escritorio

`Updates.tsx` comprueba la última versión estable al montar la biblioteca y guarda la desactivación local en `whisperbuddy.updates.disabled`. Solo se comunica la etiqueta elegida al solicitar la instalación. `updates.rs` consulta de nuevo GitHub, comprueba los adjuntos de la versión y restringe los destinos a rutas fijas del repositorio. La edición privada y los paquetes con firma propia permanecen en la vía manual.

El actualizador nativo de Tauri exige la firma del archivo y la versión firmada. Una exclusión mutua evita instalaciones simultáneas. Se verifica el estado de captura antes de la descarga y se bloquea el inicio de una captura durante el intercambio del paquete y la petición de reinicio. [Distribución y ensayo](DEVELOPMENT.md#preparar-las-actualizaciones-comunitarias).

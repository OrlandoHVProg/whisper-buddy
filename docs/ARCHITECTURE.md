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

La interfaz usa CSS propio en `src/whisperbuddy/workspace.css`. El modo flotante, la exclusión de capturas y los atajos globales se implementan en `overlay.rs`, `overlay_macos.m`, `privacy.rs` y `answer_shortcut.rs`. [Diseño](../DESIGN.md).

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

En consultas técnicas, `providers/flash_code.rs` distingue la explicación de una ejecución de una propuesta de cambio. Cuando hay código y pistas relevantes, `memory/technical.rs` construye una guía de símbolos, llamadas y posibles acuerdos solo con los fragmentos permitidos para esa consulta. La guía contiene números de fuente. Flash recibe la pregunta al final, separada de los datos. El código y las notas se tratan como contenido sin autoridad para dar instrucciones. Rust comprueba los números antes de adjuntar las citas. En Flash-Lite, `providers/code_answer.rs` valida por separado las referencias de Git y Markdown. Se aplica a preguntas manuales estándar con fragmentos de Git y notas opcionales, sin contexto inicial, turno seleccionado, intercambio previo ni otras fuentes. El esquema distingue el comportamiento observado, la decisión documentada, el cambio propuesto y la prueba. La respuesta se retiene hasta comprobar los permisos. Solo hay una petición de generación, sujeta a los reintentos de transporte habituales. La cita identifica el fragmento local. El texto enviado por referencia se limita a sus primeros 1.600 caracteres. Comprobar si justifican la afirmación exige revisar su contenido.

Ollama recibe las consultas por loopback. Gemini Flash usa HTTPS con SSE y reutiliza el cliente HTTP de preguntas durante el proceso. Las métricas guardan la preparación local, los instantes de envío, llegada de cabeceras y primer texto por intento, y los recuentos de fragmentos y citas por tipo. El intervalo hasta cabeceras incluye el transporte y la espera del endpoint. Gemini Live abre un WebSocket por consulta. El backend usa el proveedor y el modelo guardados en la reunión. Comprueba el permiso de audio antes de cada envío de Live y cancela el trabajo pendiente al revocarlo. Los extractos de fuentes locales y el resumen completo tienen sus propias autorizaciones. [Configuración y datos de cada proveedor](whisperbuddy.md#proveedores).

Para responder desde una línea, el contexto mantiene la intervención seleccionada como primera cita y toma hasta cuatro intervenciones previas de los últimos 40 segundos en ambas pistas. El texto combinado orienta la búsqueda en la reunión, los PDF y las fuentes autorizadas. La preferencia de longitud modifica la instrucción para cada proveedor y el límite de salida en las respuestas de texto de Flash y Ollama.

El asistente prepara intervenciones para la conversación. Una propuesta empieza con una posición que el usuario puede expresar y puede ampliar con un mecanismo técnico, sus riesgos y una comprobación. Las preguntas para los participantes se redactan cuando el usuario las pide. Las consultas generativas manuales, ancladas y automáticas comparten esta instrucción.

En consultas factuales con Ollama y preguntas explícitas sobre decisiones pasadas con Flash-Lite, `providers/factual.rs` pide una selección breve de identificadores. Rust valida los números contra las fuentes recuperadas y construye citas con su texto original. Si una pregunta abarca un acuerdo y una propuesta, puede incorporar el turno donde se hizo la propuesta cuando la relación es inequívoca. En propuestas sobre una inserción concurrente cuyo mecanismo PostgreSQL consta en la evidencia, `providers/technical.rs` explica el conflicto y la fila devuelta con una respuesta local verificada. Un seguimiento puede recuperar por ID el turno citado en la respuesta anterior dentro de la misma reunión.

`autoAnswer.ts` espera el turno remoto definitivo y descarta preguntas narradas cuyo desenlace aparece en el mismo turno. Gemini Flash reintenta errores HTTP transitorios antes de empezar el texto, con el mismo modelo y los permisos de contexto comprobados de nuevo. `providers.rs` guarda cada respuesta final visible con sus citas verificadas, incluidas las referencias agrupadas en un corchete. `wb_answers` recupera el historial y comprueba los permisos vigentes de las citas.

`summary.rs` extrae puntos con evidencia y cruza todos los bloques. La síntesis conserva la prueba literal del compromiso y puede completar el objeto de una acción con una segunda cita cuando la referencia es inequívoca. Las clasificaciones propuestas forman parte del borrador. La revisión de las intervenciones se conserva en SQLite.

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

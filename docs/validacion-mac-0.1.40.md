# WhisperBuddy 0.1.40 en macOS Apple Silicon

[English](validacion-mac-0.1.40.en.md)

Validación del 2026-12-02. La versión aplica la [auditoría de 0.1.39](auditoria-mac-0.1.39.md). Los comandos para repetir los casos están en [Pruebas reproducibles](validation.md).

## Integración y segunda revisión

| Recorrido | Resultado y método |
|---|---|
| Configuración por reunión | Una reunión con Ollama y Whisper Turbo conserva su selección al abrir otra con Gemini y Parakeet. La migración obliga a confirmar el proveedor antes de usar la nube en las reuniones anteriores. Tras un cambio de proveedor, el resultado de la comprobación anterior se descarta. Pruebas de SQLite e interfaz simulada. |
| Consentimiento de Gemini Live | El cliente conserva el último ajuste guardado si falla el cambio. El backend comprueba el permiso efectivo durante la consulta. Un WebSocket local con configuración retrasada confirmó cero frames de contexto y audio tras revocar. La captura continúa. |
| Transcripción en directo | El provisional conserva su fila al confirmar y recibe la fila persistida por IPC. No solicita otra lectura de toda la reunión. Una prueba nativa de error de decodificación verificó ambos WAV byte a byte, un hueco en la pista afectada y su recuperación por separado. |
| Búsqueda y adjuntos | Los fallos del índice y los resultados parciales mantienen los extractos ya verificados. El OCR de una captura puede citar su minuto y abrir su imagen. El envío exige autorización por captura. Reemplazarla reinicia el permiso y retirar la imagen invalida sus citas. |
| Biblioteca y preparación | Escape conserva las ediciones hasta confirmar que se descartan. El calendario devuelve el foco al control de origen. Se mantiene el título del grupo con una sola coincidencia. El motor pendiente se descarga desde la propia reunión. |
| Calendario recurrente | Dos ocurrencias comparten un grupo. Dos eventos independientes con el mismo título mantienen su identidad. WebKit y Chromium probaron el flujo de preparación y EventKit verificó las claves con fechas sintéticas. |
| Exportación y resumen | Vista, guardado y publicación usan la misma revisión aunque llegue otra intervención. La revisión se actualiza al pulsar **Actualizar vista**. Las pestañas funcionan con flechas. El borrador anterior del resumen sobrevive a la reapertura y se puede restaurar. |
| Movimiento y ventana | Se conservó el movimiento breve en el chevrón, la preparación y la llegada de una respuesta. La segunda pasada detectó un desplazamiento breve en los controles de Entregables. La corrección los dejó fijos y WebKit verificó la misma geometría durante la apertura y al cambiar de pestaña o formato. |

### Mediciones de interfaz

Los tiempos son los de cada interacción automatizada con un puente IPC simulado. Incluyen esperas del navegador.

| Caso | Tiempo observado |
|---|---:|
| Provisional a definitivo en la misma fila | 11,7 ms |
| Fallo simulado y recuperación de una pista | 39,9 ms |
| Revisar una vista, guardar, publicar y refrescar con un turno nuevo | 411,0 ms |
| OCR adjunto, cita y autorización de texto | 684,8 ms |
| Reemplazo de captura y resolución de cita obsoleta | 235,6 ms |
| Configuración por reunión, preflight obsoleto y error al guardar consentimiento | 2,57 s |
| Edición de preparación, Escape, foco y movimiento reducido | 530 ms |
| Recurrencias y eventos independientes | 469 ms |
| Descarga de motor pendiente e inicio explícito de captura | 783 ms |
| Restaurar la revisión de resumen después de reabrir | 1,79 s |

La ventana de 650 × 540 px se plegó a 650 × 154 px y volvió a 650 × 540 px. Al 32 % de opacidad, la muestra de contraste más baja fue **5,28:1 sobre blanco**, **12,83:1 sobre negro** y **9,06:1 sobre una trama de alto contraste**. El p95 de intervalo entre cuadros se mantuvo entre 16,7 y 16,8 ms con 30, 1.200 y 1.800 turnos en Chromium, sin tareas de más de 50 ms en esas muestras de tres segundos.

## Comprobaciones nativas

| Caso | Resultado |
|---|---|
| DMG Apple Silicon | Verificación de imagen y firma arm64 correctas. El requisito de firma y el auxiliar de credenciales coinciden con 0.1.39. Actualización en el Mac en 3,47 s. Se conservó una copia de la app anterior y SQLite. |
| Apertura y migración | La biblioteca abrió en WKWebView. SQLite pasó de esquema 8 a 12 y la comprobación de integridad devolvió `ok`. Se conservaron las 13 reuniones, 2.250 intervenciones, 9 huecos, 22 respuestas y 3 borradores de la copia previa a los ensayos. |
| Calendario del Mac | EventKit devolvió 17 opciones de evento visibles. Se pudo elegir una y abrir la preparación sin guardar cambios. El arnés de eventos ficticios serializó y comprobó las claves y los estados de permisos. |
| PDF y captura con texto | PDFKit extrajo el PDF con capa de texto en 40,2 ms. Vision extrajo el PDF escaneado en 336,4 ms y el texto de un PNG ficticio en 81,0 ms. Se mantuvo la cita de página. |
| Captura de ventana nativa | ScreenCaptureKit generó un PNG de su propia ventana de ensayo en 126,1 ms, con dimensiones de 500 × 312 px y el color esperado. |
| Foco y esquinas flotantes | La prueba AppKit conservó la app en primer plano al interactuar con la ventana de prueba. Pasaron cinco comprobaciones de geometría, incluidas las esquinas izquierdas y el ajuste al área de pantalla. Arnés de 1,66 s. |
| TypeScript | Compilación correcta. Vitest registró 100 casos correctos y 1 omitido. |
| Rust | 175 casos correctos en 5,07 s, con 18 casos optativos que requieren fixtures, servicios o ensayos manuales. |
| Chromium con IPC simulado | Las cinco suites registraron 87 casos, incluidos 52 del recorrido principal. Este reprodujo la cronología de 50 minutos en 55,1 s. La aceptación distingue el requisito confirmado de la propuesta posterior y vuelve a abrir sus citas en el historial. |
| WebKit 26.5 con IPC simulado | 34 casos del recorrido principal en 27,3 s. Pasaron también los ensayos de biblioteca, resumen y flotante a 510 × 330 px. El provisional confirmado mantuvo el punto de lectura con una cronología larga. |
| Archivo privado | 11 casos correctos en Docker. Publicación de los cuatro Markdown en 9,5 ms, copia en 198 ms y restauración en 2,56 s. También verificó autenticación, permisos de lectura, persistencia al recrear y rechazo de una copia dañada. |

### Comparación de transcripción

Parakeet Ultra procesó los mismos 34 segundos a velocidad normal en 0.1.39 y 0.1.40, en dos pistas. Las seis intervenciones en inglés y español acabaron con el mismo texto final. Hubo 11 diferencias en 88 palabras con comparación estricta, entre ellas grafías de siglas e identificadores. No se emitieron intervenciones duplicadas ni durante el silencio. La mediana del primer provisional fue 979 ms antes y 969 ms después. La mediana desde fin de voz a confirmación fue 1.396 ms antes y 1.409 ms después. Una sola ejecución por versión permite comprobar continuidad y equivalencia en este fragmento. El pico de memoria pasó de 2,13 a 2,16 GiB.

El motor nativo de 0.1.40 también procesó los dos WAV completos de 50 minutos con entrega de PCM a 8×. Confirmó las **34 intervenciones**, 14 de micrófono y 20 remotas, con **4,88 % de error de palabra** (3,65 % en español y 6,09 % en inglés). El acuerdo de 30 días del 03:00, la propuesta de 90 días del 22:45 y la pregunta del 47:40 conservaron su sentido. No se emitieron intervenciones en los intervalos silenciosos ni se dividieron intervenciones en esta muestra. El ensayo duró 387,49 s y usó hasta 2,34 GiB de memoria residente. Las métricas aceleradas miden estrés del motor. El tramo a 1× aporta las cifras de latencia de voz. El puente de interfaz simula la caída del proveedor y el cambio de fuente de la llamada larga.

Un fragmento adicional de 18 s a velocidad normal combinó voces en ambos idiomas, el sonido de captura de macOS, tecleo sintético y ruido de fondo. El motor acertó 27 de 27 palabras en las dos frases y no emitió parciales ni finales en los intervalos de ruido o silencio. El provisional llegó en 0,97–1,25 s y el final en 1,44–1,53 s tras acabar cada frase. Pico de memoria residente de 2,22 GiB.

### Proveedores reales con entradas ficticias

| Proveedor | Caso | Primer texto | Total |
|---|---|---:|---:|
| Gemini Flash-Lite | Identificó la restricción única por evento en PostgreSQL y propuso comprobar los duplicados. Citó las dos intervenciones pertinentes, una por pista. | 0,96 s | 4,09 s |
| Gemini Live | Recuperó del audio el código «Faro Azul, número 74» mientras su provisional todavía decía 70. La consola no tenía todavía una cita confirmada para ese dato. | 4,88 s | 10,08 s |
| Gemini Flash-Lite tras reiniciar | Reabrió el ensayo, usó la clave guardada y citó el turno 00:17. No apareció un aviso nuevo del Llavero en el recorrido. | 0,94 s | 1,29 s |
| Ollama con Gemma 3 4B | Recuperó los 37 días de la nota y los tres reintentos del código local. Ambas citas abrieron su fuente verificada. | 0,99 s | 1,57 s |

El paquete instalado abrió dos entradas virtuales independientes y retuvo 136,907 s a 16 kHz en cada WAV. Registró las intervenciones en inglés y español. Las consultas de Gemini se hicieron con la clave ya autorizada y únicamente con la entrevista ficticia. Al terminar el ensayo se revocó el permiso de audio de esa reunión y se restauraron las fuentes originales.

El resumen local se generó en el Mac en 476 ms de extremo a extremo desde el control hasta su vista, con cita a la intervención remota. La verificación en WKWebView también reprodujo el cambio de Transcripción a Acta con la flecha derecha.

### Límite de calidad observado en Ollama

Gemma 3 4B devolvió texto para las diez preguntas de la llamada acelerada en 1,24–2,84 s. Ninguna pasó a la vez la comprobación estricta de contenido y citas en la última ejecución. En la pregunta final reconoció los 30 días aprobados y los 90 pendientes. Citó el acuerdo y la intervención posterior que mantuvo abierto el cambio. Faltó la cita del 22:45, donde se propusieron los 90 días. El reconocimiento de marcadores `[cite N]` dejó accesibles las referencias válidas. Las citas de código y las referencias fuera de rango siguen excluidas.

En un seguimiento técnico sobre dos peticiones concurrentes, Gemma 3 4B propuso una lectura previa que no conserva la garantía del mecanismo atómico. Qwen3 4B alcanzó el límite de salida en una prueba equivalente. El proveedor local permanece configurable. La verificación de este caso de calidad sigue abierta.

### Alcance pendiente en Meet

Queda el piloto de 45–60 minutos con una persona en un segundo cliente de Meet. Ese recorrido permite comprobar el cambio de salida de la videollamada, el eco con altavoces y qué recibe el otro cliente al presentar pestaña, ventana o pantalla completa. El ensayo acelerado, la llamada corta con entradas virtuales y las pruebas de AppKit cubren motor, captura y foco en condiciones controladas. La comprobación de accesibilidad en voz requiere un recorrido con VoiceOver y la de escala requiere un segundo monitor con otra densidad.

## Repetición

1. Genera las dos pistas ficticias y su manifiesto según [Llamada de 50 minutos](call-fixture.md).
2. Ejecuta las suites de interfaz, Rust y despliegue. Los artefactos de interfaz guardan una fila por caso y el tiempo de ejecución.
3. Monta el DMG en solo lectura, verifica firma y arquitectura, guarda el historial, instala y comprueba la biblioteca y los permisos.
4. Comprueba los escenarios de [presentación desde un receptor](screen-sharing.md) en una segunda cuenta o equipo para medir qué contenido recibe Meet.

Para repetir el ensayo de estrés, copia o enlaza los dos WAV como `auto-mic.wav` y `auto-remote.wav` en la carpeta de la prueba. Desde `src-tauri/`, con el entorno de compilación cargado, ejecuta:

```sh
WB_COMPARE_ENGINE=parakeet-ultra-int8 \
WB_COMPARE_MODEL=/ruta/modelo \
WB_COMPARE_FIXTURES=/ruta/dos-pistas \
WB_COMPARE_LANGUAGES=auto \
WB_COMPARE_SPEED=8 \
cargo test --locked --lib compare_local_transcribers_in_real_time -- --ignored --nocapture
```

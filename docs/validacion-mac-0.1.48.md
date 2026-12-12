# WhisperBuddy 0.1.48 · Validación para Apple Silicon

[English](validacion-mac-0.1.48.en.md) · 12 de diciembre de 2026 · Base 357b1de · macOS 14.2 o posterior

[**Versión 0.1.48**](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.48) · La revisión del acta distingue un acuerdo confirmado de una propuesta. La autorización del ticket es independiente. Las comprobaciones de voz, tiempo de respuesta y permisos se detallan por separado.

## Cambios que afectan al actualizar

- Se conserva el proveedor guardado. **Ajustes → Asistencia → Predeterminado para nuevas reuniones** elige la opción inicial. **Configurar proveedor** permite editar modelos y credenciales sin cambiar la ruta de una reunión abierta. Gemini Flash, Live y Ollama mantienen modelos independientes. La generación de resúmenes con Gemini requiere autorización de la transcripción para cada intento.
- La primera apertura migra el historial a la versión 13 del esquema y el índice de fuentes a la 3. Conserva una [copia completa previa](whisperbuddy.md#datos-y-copia-del-mac) con la aplicación cerrada. Una versión anterior necesita restaurar sus bases anteriores. Se ensayó la migración en copias antes de actualizar.
- Los PDF de perfil continúan disponibles localmente salvo exclusión. Las autorizaciones de PDF para Gemini se dan por archivo y sesión. Las fuentes de notas y código de perfil conservan su propio permiso de perfil. Una captura nueva necesita su propio permiso para enviar el texto.
- Las ediciones previas se conservan. Como un cambio de nombre antes podía aprobar la clasificación, las revisiones heredadas requieren confirmación explícita para generar trabajo. En **Revisar y entregar**, selecciona las decisiones que pasan al ticket y al brief. Los documentos que ya guardaste fuera de la app siguen siendo copias independientes.
- Una frase con varias afirmaciones conserva la evidencia y una clasificación confirmada por turno. Se pueden agrupar varias intervenciones por asunto. Las citas de versiones que no guardaban una huella solo permiten detectar los cambios que siguen siendo observables. En pistas WAV antiguas el tiempo puede ser aproximado.

## Verificación de la auditoría

| Prioridad de la [auditoría](auditoria-producto-0.1.47.md) | Comprobación y límites |
| --- | --- |
| 01 · Fuentes | Preparación muestra las fuentes heredadas. Se puede excluir una fuente y autorizar PDF por archivo. Cambiar de perfil restablece los permisos del borrador. El proveedor comprueba los permisos antes de enviar, reintentar y guardar. Los permisos de perfil existentes para notas y código siguen aplicándose al perfil. |
| 02 · Audio | La prueba de diez segundos en Ajustes no crea sesión. Pausa, cambio de proveedor, fin y retirada de permiso invalidan el audio de Live. Las pruebas de transporte inspeccionan tramas ficticias, cancelación y reconexión. |
| 03 · Clasificación | Cambiar hablante o texto no confirma una decisión. El ticket exige selección expresa. Una negativa no se aprueba con un resumen contradictorio. En turnos mixtos se puede seleccionar la frase respaldada. Una intervención conserva una clasificación confirmada. |
| 04–05 · Directo | Responder espera la misma intervención remota. Auto explica cuándo falta permiso. Se validan modelo, idioma efectivo y fuentes de audio. Los modelos se recuerdan por proveedor y los cambios de sesión se guardan por separado. |
| 06–07 · Revisión | Una respuesta incierta mantiene la pregunta abierta. El historial avisa de citas cambiadas. Las sustituciones se pueden deshacer. El resumen admite prosa propia y avisa si cambia la revisión. Los tickets usan solo decisiones elegidas. |
| 08–09 · Uso | La biblioteca vacía permite abrir las citas ficticias de Aster. Se probaron la preparación rápida y avanzada, la vista dividida, Aclarar, Contrastar y el flotante. Las opciones de ventana están en Vista. |
| 10 · Continuidad | Se probaron reproducción por cita, borrado exclusivo de audio, capturas independientes, pendientes por serie y revisión de entrevistas. Una respuesta cercana a una pregunta es una sugerencia que debe revisarse. |

## Resultados de la versión

El código de aplicación corresponde a `ce6eb16`. Las [pruebas reproducibles](validation.md) separan los casos de Chrome con puente Tauri simulado de la app firmada y los proveedores reales.

| Área | Resultado observado |
| --- | --- |
| Interfaz | TypeScript y Vite correctos. Vitest aprobó 136 casos y omitió uno que necesita frases privadas etiquetadas. Chrome aprobó 96 casos únicos en cinco guiones (58 de interfaz, 9 de experiencia de uso, 7 de resumen, 16 del ciclo de reuniones y 6 de fuentes). Se revisaron 760 × 580, 1280 × 900 y flotantes de 510, 650 y 690 px. |
| Rust | 252 pruebas aprobadas en paralelo y en serie. De las 17 opcionales se ejecutaron 16 por separado a lo largo de la validación, incluida la prueba con un manifiesto local de Graphify. Se dejó fuera la regeneración de un resumen privado. Cargo check pasó. Clippy terminó con 34 avisos. La comprobación de formato global sigue mostrando diferencias en ficheros nuevos y anteriores a esta versión. |
| Integraciones | Pasaron los nueve casos de red local antes bloqueados y las pruebas de WebSocket. El paquete local superó los ocho controles nativos y el permiso firmado de Calendario. Vision reconoció el PDF escaneado en 1.230,9 ms y la captura sintética en 91,6 ms. El auxiliar del Llavero superó la actualización con una clave ficticia. Docker y Chromium aprobaron once controles de autenticación, persistencia, copia y restauración. |
| Voz | En un conjunto independiente, Whisper Turbo recuperó 24/24 turnos y 40/40 datos críticos en dos pistas por idioma fijo. Mediana de confirmación de 2,31 s. Ninguna transcripción en los 12 ruidos. En otros clips, Base alteró un saludo y Parakeet v3 confundió «sí» con «See». |
| Fuentes | El piloto sintético devolvió 8/8 citas en primer lugar y respetó 9/9 exclusiones. Una segunda ejecución sobre el mismo índice rechazó el alta duplicada. Con índice limpio, la consulta real a Ollama con nota y Git citó ambos orígenes en 1,20 s. |
| Dependencias | Tras actualizar el bloqueo de Cargo y los avisos de licencia, npm y Cargo informaron de cero vulnerabilidades. Cargo informó aparte de seis avisos de mantenimiento y uno de solidez de tipos en glib, ausente del árbol Apple Silicon. No se detectaron credenciales en los nuevos commits. El análisis del árbol completo señaló cuatro cadenas preexistentes usadas en pruebas de ocultación de secretos y exclusión de archivos. |

### Indexación y búsqueda

En el primer ensayo de 10.000 notas y 100 consultas, el índice tardó 11,66, 13,60 y 18,58 s. Las medianas de búsqueda fueron 4,89, 6,00 y 6,50 ms y los p95 fueron 8,75, 65,27 y 21,16 ms. Había carga variable en el equipo.

Se repitió el mismo ensayo alternando los binarios de prueba de 0.1.47 y 0.1.48 con el mismo compilador, perfil de depuración y opciones. Se descartó un calentamiento por versión y se midió en orden A, B, B, A. Las cifras son las medianas de dos pasadas por versión, previas al ajuste de recuperación por símbolos y líneas largas.

| Versión | Crear el índice | Búsqueda p50 | Búsqueda p95 |
| --- | ---: | ---: | ---: |
| 0.1.47 | 4,438 s | 3,108 ms | 3,899 ms |
| 0.1.48 | 5,740 s | 3,161 ms | 3,914 ms |

La búsqueda se mantuvo cerca de la referencia. Indexar costó un 29 % más en esta muestra. La carga subió en la segunda pasada de 0.1.48 y los calentamientos dieron el orden inverso. Dos pasadas no permiten atribuir el aumento a la versión.

Se alternaron de nuevo los dos binarios, ya con el código final, durante la llamada de prueba. Tras el calentamiento A, B se usó A, B, B, A, B, A, A, B. Con cuatro pasadas por versión la mediana de indexación pasó de 5,308 a 5,675 s. Las medianas de los p50 pasaron de 3,468 a 4,085 ms y las de los p95 de 5,860 a 9,622 ms. Pasaron las diez ejecuciones. Los dos ensayos controlados muestran variación en el coste de crear el índice y en la cola de latencia.

### Notas Markdown y repositorios

Con los [datos sintéticos reproducibles](validation.md#recuperación-nativa-con-markdown-y-git), la cita esperada apareció en primera posición en 40 de 43 búsquedas y entre las cinco primeras en 43 de 43. Pasaron 11 de 11 controles de exclusión, aislamiento y ausencia de evidencia. Se comprobaron alias, encabezados, enlaces de Obsidian, permisos por perfil, archivos modificados sin confirmar y consultas en ambos idiomas.

- En una consulta real a Ollama con dos fuentes ficticias, la respuesta citó los 37 días de la nota y los tres intentos de la copia local de Git, que difería de los dos del último commit. Se abrieron las dos citas. La misma búsqueda para nube sin permiso devolvió cero pasajes.
- Las pruebas de preparación de mensajes conservaron tanto la nota que pedía cinco intentos como la implementación con tres, incluso con cinco intervenciones y contexto de la reunión anterior. Se comprobó el contenido preparado para los tres proveedores. La coincidencia entre una cita y un archivo no garantiza que el modelo interprete bien la contradicción.
- En el repositorio de la propia aplicación y tres notas de proyecto, se encontraron 11 de 12 pasajes exactos entre los cinco primeros. En el caso restante se pidió el atajo de respuesta. El primer resultado fue la [guía de interfaz](interface.en.md#reply-during-a-call), que contiene el atajo correcto, aunque el objetivo anotado era el README. Las cuatro búsquedas sin permiso quedaron vacías. Se usó un índice temporal local sin enviar esas notas a ningún proveedor. Una ejecución simultánea con la compilación superó el límite de 100 ms del ensayo, con p95 de 132 ms. La repetición final dio 76 ms.

Se repitieron 18 consultas sobre el código de esta aplicación con FTS5 y con el grafo Graphify vigente en `3bcabf8`. Se buscó la línea que implementa el comportamiento. También se revisaron las cinco primeras citas de cada búsqueda para comprobar si bastaban para contestar, incluida evidencia alternativa en guías o pruebas. La cobertura fue la misma en ambas rutas.

| Pregunta | Línea exacta | Archivo esperado | Evidencia suficiente |
| --- | ---: | ---: | ---: |
| Quién llama a una función identificada por nombre | 5/5 | 5/5 | 5/5 |
| La misma tarea descrita sin el símbolo | 2/5 | 4/5 | 3/5 |
| Otras preguntas de uso reservadas para el final | 1/8 | 2/8 | 3/8 |

En los cinco ejemplos con nombre, la búsqueda léxica inicial encontraba una llamada de cinco. Tras ajustar el orden de las coincidencias y la lectura de llamadas en código, recuperó las cinco. Los casos de reserva no se usaron para definir el vocabulario inicial. Todas las citas devueltas estaban vigentes. Sin permiso de nube no apareció ningún resultado. Son pruebas de recuperación. Para comprobar un comportamiento concreto, incluye la función, la ruta o el título de la nota y contrasta el pasaje original. Una búsqueda vacía no demuestra que falte una implementación.

### Ajustes y flotante

Las cinco secciones de preferencias caben por separado a 760 × 580 en los casos base. Con una sesión abierta, **Esta reunión** distingue las fuentes de audio aplicadas de una selección pendiente. En la prueba de Live en pausa, el resumen indicó solo texto y conservó el permiso de audio. Mostró 1 de 2 PDF, 0 de 1 capturas y 1 de 2 fuentes autorizadas. Una edición del modelo pendiente de aplicar dejó intacto el nombre del modelo de la reunión. A 510 px, el panel usa desplazamiento vertical.

En Chrome, los paneles de transcripción y respuesta midieron 247, 317 y 337 px cada uno en ventanas de 510, 650 y 690 px. Los dos usan Instrument Sans a 15 px, peso 450 e interlineado de 21,3 px. El estado de revisión tiene una línea propia para dejar espacio al hablante y los controles. En la app nativa de 510 px, «Audio remoto» puede ocupar dos líneas y la franja superior abrevia las preguntas largas. El texto íntegro sigue en la transcripción.

## Calidad de las respuestas

El detector dio 98,7 % de precisión y 100 % de cobertura sobre 158 frases. En el control histórico de 76 frases pasó de 86,0 % a 88,1 % de precisión, con cobertura de 92,5 %. La recuperación encontró el turno esperado en 27/27 y 12/13 casos. La clasificación local acertó 12/14 y 5/6, con una detección extra en el primer conjunto. Son regresiones sobre ejemplos conocidos.

Se procesó el [guion bilingüe de 50 minutos](call-fixture.md) en modo acelerado con Parakeet Ultra. La primera pasada perdió tres turnos bajo carga. La segunda conservó 34/34 con 30 diferencias sobre 396 palabras. Gemma 3 4B caliente dio 9/10 sobre la transcripción incompleta y 10/10 sobre la completa. En la última repetición, la mediana fue 1.139 ms y el intervalo 943–1.349 ms. Estos tiempos empiezan con la pregunta ya transcrita.

### Desde el final de la voz

Tres pasadas en la app firmada conservaron la velocidad del habla y acortaron los silencios a un guion de 335 s. Las dos primeras usaron entradas virtuales y la tercera usó micrófono virtual y salida del sistema por Core Audio. El tiempo aproximado va desde el final de voz programado hasta observar la respuesta completa guardada, con muestreo cada 100 ms. La meta era 8/10 con evidencia en menos de cinco segundos.

| Pasada | Útiles dentro de plazo | Observaciones |
| --- | --- | --- |
| Primera | 1/10 | Una respuesta permitió reenviar una factura pese a una prohibición. Retención y fecha recuperaron un límite de reintentos. |
| Segunda | 8/10 | Mejoró la selección de evidencia anterior a la pregunta. La aclaración sobre el formato aún citó un presupuesto. |
| Tercera | 9/10 | Se dejó de usar la propia aclaración como evidencia. Se conservaron 34/34 turnos sin huecos. La mediana de persistencia del texto fue 1,54 s y el p95 de 1,88 s. |

| Pregunta | Respuesta citada en la tercera pasada | Tiempo |
| --- | --- | ---: |
| Identificador | ABC 74 | 3,40 s |
| Responsable | Camila, transcrita «Camilla» | 3,36 s |
| Presupuesto | 58 frente a los 42 anteriores. La transcripción perdió la unidad en la segunda cifra | 3,35 s |
| Slack | La transcripción sin interrogación quedó en «Sin atender» para revisión manual | Sin envío |
| Formato corregido | CSV | 3,39 s |
| Envío por correo | Prohibido | 3,23 s |
| Incidencias | 27, con la negación de 17 | 3,56 s |
| Reintentos | Seis | 3,19 s |
| Fecha | 4 de diciembre de 2026 | 3,21 s |
| Retención | 30 días acordados y 90 como propuesta | 3,73 s |

El criterio de utilidad admite una respuesta que identifica a la persona o la cifra aunque el reconocimiento haya alterado su escritura o haya que comprobar la unidad. La revisión mantuvo los 90 días fuera del ticket y enlazó únicamente el acuerdo seleccionado de 30. En la primera pasada, los cuatro Markdown exportados compartían revisión y se resolvieron los 46 enlaces a las 37 intervenciones, incluidas tres de comprobación de dispositivos.

### Llamada de 50 minutos en tiempo real

Dos clientes de Google Meet reprodujeron el guion bilingüe a velocidad normal, con voces sintéticas y sin invitados externos. La app instalada usó un micrófono virtual y la salida del sistema con Core Audio, Parakeet Ultra y Ollama con Gemma 3 4B. Esta pasada precedió a los cambios finales del índice local, los contadores de Live y el empaquetado. El guion medía respuestas sobre la conversación, sin documentos adjuntos.

Se alinearon 34/34 intervenciones, 14 de micrófono y 20 del sistema. Hubo 29 diferencias en 396 palabras, sin turnos adicionales ni huecos registrados. Desde el final de voz programado hasta observar el texto guardado, la mediana fue 1,88 s, el p95 fue 2,05 s y el máximo fue 2,57 s. La resolución de observación fue de 100 ms. Al cerrar y reabrir la aplicación se recuperaron los 34 turnos y las diez respuestas, incluida una manual.

**9 de 10** preguntas recibieron una respuesta útil con citas en menos de cinco segundos. La mediana de las nueve fue 3,84 s. La pregunta de Slack volvió a quedar pendiente de revisión al perder la puntuación. Persistieron los errores de escritura del nombre y de unidad del presupuesto. El límite de seis intentos se reconoció con un término impreciso. A los 47 min 40 s, el asistente recuperó la intervención inicial de 30 días y la propuesta posterior de 90 días con dos citas distintas en 4,27 s. La primera quedó marcada para revisión y la segunda como propuesta.

- **Proveedor.** Se detuvo el proceso de prueba de Ollama durante 100 s. Una consulta manual mostró el fallo y ambas pistas continuaron. Tras reiniciar, Reintentar recuperó en 2,85 s las 27 incidencias mencionadas durante la interrupción. Esta consulta queda fuera de las diez preguntas automáticas.
- **Dispositivo.** Se cambió la fuente remota a otra salida durante 11 s y se restauró la inicial. Se conservaron la voz local durante el cambio y las intervenciones remotas anterior y posterior. El guion no tenía habla remota mientras estaba seleccionada la otra salida.

### Gemini y comprobación de la instalación

Después de la tercera pasada se probó Gemini en la app instalada con una entrevista ficticia sin fuentes, documentos ni contexto previo. La prueba precedió a los últimos cambios visuales de Ajustes y el flotante. Flash distinguió los dos plazos con tres citas en 530 ms por escrito y 680 ms con ⌘↩ sobre el turno remoto, manteniendo el foco en Finder. Una entrada inicial que la automatización escribió sin espacios produjo una respuesta incompleta y se repitió comprobando el texto exacto.

Live con permiso y voz de prueba respondió con una cita correcta sobre la prohibición de reenviar la factura. Primer fragmento a los 4,50 s y final a los 9,99 s. En pausa, la misma pregunta tardó 6,20 s. La entrada contabilizada por el cliente bajó de 388.864 a 5.056 bytes. Gemini devolvió 520 y 222 tokens de modalidad de audio respectivamente. El contador remoto por sí solo no permite verificar la ausencia de audio en pausa. Las pruebas de tramas WebSocket locales y la rama del cliente sin PCM cubren esa condición.

### Contraste, privacidad e instalación final

En otra sesión aislada, se añadieron una nota Markdown y una copia de trabajo Git de un proyecto ficticio. Se dejó desactivado el permiso de nube. Ollama devolvió en 1,14 s dos citas que se abrieron en la app. La nota exigía cinco intentos y la función local hacía tres. En la misma sesión, **Contrastar** tardó 4,42 s desde la consulta ya transcrita. Distinguió el acuerdo de 30 días de los 90 aún pendientes y señaló la diferencia entre los 45 de la nota y los 21 del código. Enlazó los dos archivos, pero dejó sin cita directa las dos afirmaciones de la conversación. Esta prueba se hizo antes del último ajuste de los diálogos de revisión.

En la prueba con los contadores de Live se usó una entrevista ficticia con entradas virtuales, sin contexto previo, adjuntos ni fuentes de perfil. Se comprobó que la sesión no tenía acceso a los archivos del perfil habitual. La pregunta era si se había aprobado el cambio de plazo. Las tres respuestas mantuvieron los 30 días y dejaron pendiente la ampliación. Se midió el tiempo de consulta del proveedor, sin incluir la transcripción.

| Proveedor | Primer fragmento | Fin | Tramas de audio escritas | Bytes PCM |
| --- | ---: | ---: | ---: | ---: |
| Flash | 597 ms | 729 ms | No aplica | No aplica |
| Live con permiso | 4.589 ms | 15.494 ms | 60 | 383.840 |
| Live en pausa con el permiso guardado | 1.328 ms | 10.764 ms | 0 | 0 |

El servidor atribuyó 520 y 222 tokens de audio respectivamente. El contador local mide las escrituras completadas por el cliente y no conserva las muestras. Live incumplió el objetivo de cinco segundos. Estas cifras proceden de una consulta por estado en la compilación anterior al último cambio de interfaz.

Al reabrir reuniones terminadas, WebKit llegó a mostrar una ventana vacía al solicitar la revisión o los ajustes. Tras separar los diálogos del contenido de la reunión, se probaron en la aplicación instalada dos sesiones guardadas de cinco y 34 intervenciones. Se abrieron las citas de la nota y del código local. En la sesión larga funcionaron Ajustes, la revisión de intervención y la entrega. Los cuatro Markdown compartían revisión y se resolvieron los 30 enlaces a 16 de las 34 intervenciones. El ticket citó únicamente los 30 días seleccionados. Los 90 quedaron pendientes en el acta y fuera del alcance confirmado del brief. En Chrome se repitieron los 96 casos y se verificó la restauración del foco en los tres diálogos con 500 turnos simulados.

Los dos DMG contienen la misma compilación arm64 con firmas distintas. Se comprobaron la integridad de ambas imágenes, la firma y los permisos del paquete y la reapertura de la biblioteca. El DMG público tiene firma ad hoc, sin notarización ni auxiliar privado del Llavero. SHA-256 del DMG publicado `94c18810e4457d2d800eb42c63c8350a491c695e65f0310d3bf2549ca983d00a`.

Quedan fuera de esta prueba una conversación espontánea con otras personas, la desconexión física de un dispositivo Bluetooth, un recorrido completo con VoiceOver y el selector de captura de pantalla con permisos nuevos. Las tasas de acierto y las latencias dependen del equipo, el modelo y los archivos autorizados.

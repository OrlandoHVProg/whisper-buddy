# WhisperBuddy 0.1.48 · Validación para Apple Silicon

[English](validacion-mac-0.1.48.en.md) · 12 de diciembre de 2026 · Base 357b1de · macOS 14.2 o posterior

**Candidata local, sin publicar.** La revisión del acta distingue un acuerdo confirmado de una propuesta. La autorización del ticket es independiente. Las comprobaciones de voz, tiempo de respuesta y permisos se detallan por separado.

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

## Resultados de la candidata

El código de aplicación corresponde a `f235de3`. Las [pruebas reproducibles](validation.md) separan los casos de Chromium con puente Tauri simulado de la app firmada y los proveedores reales.

| Área | Resultado observado |
| --- | --- |
| Interfaz | TypeScript y Vite correctos. Vitest aprobó 136 casos y omitió uno que necesita frases privadas etiquetadas. Chromium aprobó 96 casos únicos en cinco guiones (58 de interfaz, 9 de experiencia de uso, 7 de resumen, 16 del ciclo de reuniones y 6 de fuentes). Se revisaron 760 × 580, 1280 × 900 y flotantes de 510, 650 y 690 px. |
| Rust | 243 pruebas aprobadas en paralelo y en serie. De las 17 opcionales se ejecutaron 15 por separado a lo largo de la validación. Quedaron fuera el manifiesto privado de Graphify y la regeneración de un resumen privado. Cargo check pasó. Clippy terminó con 34 avisos. La comprobación de formato global sigue mostrando diferencias en ficheros nuevos y anteriores a esta versión. |
| Integraciones | Pasaron los nueve casos de red local antes bloqueados y las pruebas de WebSocket. El paquete local superó los ocho controles nativos y el permiso firmado de Calendario. Vision reconoció el PDF escaneado en 304,7 ms y la captura sintética en 74,4 ms. El auxiliar del Llavero superó la actualización con una clave ficticia. Docker y Chromium aprobaron once controles de autenticación, persistencia, copia y restauración. |
| Voz | En un conjunto independiente, Whisper Turbo recuperó 24/24 turnos y 40/40 datos críticos en dos pistas por idioma fijo. Mediana de confirmación de 2,31 s. Ninguna transcripción en los 12 ruidos. En otros clips, Base alteró un saludo y Parakeet v3 confundió «sí» con «See». |
| Fuentes | El piloto sintético devolvió 8/8 citas en primer lugar y respetó 9/9 exclusiones. Una segunda ejecución sobre el mismo índice rechazó el alta duplicada. Con índice limpio, la consulta real a Ollama con nota y Git citó ambos orígenes en 1,20 s. |
| Dependencias | Tras actualizar el bloqueo de Cargo y los avisos de licencia, npm y Cargo informaron de cero vulnerabilidades. Cargo informó aparte de seis avisos de mantenimiento y uno de solidez de tipos en glib, ausente del árbol Apple Silicon. El análisis local de secretos no detectó coincidencias. |

La prueba de 10.000 notas y 100 consultas pasó tres veces. El índice tardó 11,66, 13,60 y 18,58 s. Las medianas de búsqueda fueron 4,89, 6,00 y 6,50 ms y los p95 fueron 8,75, 65,27 y 21,16 ms. La referencia anterior era 4,02 s, 3,09 ms y 3,37 ms. Las tres ejecuciones fueron más lentas, con carga variable en el equipo. Falta comparar ambas versiones en condiciones equivalentes para atribuir la diferencia.

### Ajustes y flotante

Las cinco secciones de preferencias caben por separado a 760 × 580 en los casos base. Con una sesión abierta, **Esta reunión** distingue las fuentes de audio aplicadas de una selección pendiente. En la prueba de Live en pausa, el resumen indicó solo texto y conservó el permiso de audio. Mostró 1 de 2 PDF, 0 de 1 capturas y 1 de 2 fuentes autorizadas. Una edición del modelo pendiente de aplicar dejó intacto el nombre del modelo de la reunión. A 510 px, el panel usa desplazamiento vertical.

En Chromium, los paneles de transcripción y respuesta midieron 247, 317 y 337 px cada uno en ventanas de 510, 650 y 690 px. Los dos usan Instrument Sans a 15 px, peso 450 e interlineado de 21,3 px. El estado de revisión tiene una línea propia para dejar espacio al hablante y los controles. En la app nativa de 510 px, «Audio remoto» puede ocupar dos líneas y la franja superior abrevia las preguntas largas. El texto íntegro sigue en la transcripción.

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

### Gemini y comprobación de la instalación

Después de la tercera pasada se probó Gemini en la app instalada con una entrevista ficticia sin fuentes, documentos ni contexto previo. La prueba precedió a los últimos cambios visuales de Ajustes y el flotante. Flash distinguió los dos plazos con tres citas en 530 ms por escrito y 680 ms con ⌘↩ sobre el turno remoto, manteniendo el foco en Finder. Una entrada inicial que la automatización escribió sin espacios produjo una respuesta incompleta y se repitió comprobando el texto exacto.

Live con permiso y voz de prueba respondió con una cita correcta sobre la prohibición de reenviar la factura. Primer fragmento a los 4,50 s y final a los 9,99 s. En pausa, la misma pregunta tardó 6,20 s. La entrada contabilizada por el cliente bajó de 388.864 a 5.056 bytes. Gemini devolvió 520 y 222 tokens de modalidad de audio respectivamente. El contador remoto por sí solo no permite verificar la ausencia de audio en pausa. Las pruebas de tramas WebSocket locales y la rama del cliente sin PCM cubren esa condición.

En el último paquete firmado se reprodujeron cuatro intervenciones bilingües por las dos pistas virtuales con Ollama local y Finder en primer plano. El atajo ⌘↩ recuperó la frase de 30 días pendiente de revisión y marcó los 90 como propuesta. Se revisó el flotante nativo en los tres anchos y se comprobó la configuración guardada de Gemini al abrir la biblioteca habitual.

Ambos DMG pasaron la verificación de integridad. Las aplicaciones tienen el mismo UUID de compilación arm64 y superaron la comprobación estricta de firma. La instalada coincide con la copia de firma local y conserva el auxiliar de credenciales anterior. Tras reabrir, se contrastaron el historial, los documentos y los permisos de fuentes con las copias previas, sin pérdidas. La entrada de audio, la salida, el proveedor y los modelos se conservaron. Se retiró la sesión ficticia.

**SHA-256 del DMG para distribución con firma ad hoc, sin notarizar**
`15a536a552ab2c1915f08032dd05b6fb70f88e65f9fad83c5361535f690abd46`

**Recomendación.** Candidata para uso local. Antes de una publicación estable conviene medir una llamada completa de 45–60 minutos con otra persona y comparar el índice en reposo. Esta ronda no cubrió una Meet externa, una sesión completa con VoiceOver, un dispositivo Bluetooth físico ni la confirmación de una ventana ajena con el selector de captura de macOS. El objetivo de latencia se alcanzó con Ollama en el guion abreviado. Sigue pendiente con Live.

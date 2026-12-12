# WhisperBuddy · Auditoría de producto, interacción y fiabilidad

**12 de diciembre de 2026** · macOS Apple Silicon · 0.1.47 · [código revisado](https://github.com/OrlandoHVProg/whisper-buddy/tree/357b1deea351b0dc5ebd2671e81145fe7d789432) · [Comparador interactivo de seis pantallas](whisperbuddy-redesign.html)

[Diagnóstico](#diagnostico) · [Pruebas](#pruebas) · [Recorrido](#recorrido) · [Diseño](#diseno) · [Entregables](#entregables) · [Prioridades](#prioridades) · [Método](#metodo)

<a id="diagnostico"></a>

## 1. Qué debería resolver

En una reunión de requisitos, alguien pregunta en inglés si ya se aprobaron 90 días de retención. Quien responde necesita recordar en segundos que se acordaron 30, que los 90 siguen pendientes y de dónde sale cada cifra. Después necesita que la misma distinción sobreviva al acta, al ticket, al encargo para Claude y a la reunión siguiente.

**El mayor valor de WhisperBuddy es conservar el significado de una decisión cuando cambia de idioma, de interlocutor y de formato.** Hoy la app hace un trabajo especialmente bueno al volver al minuto, la página o la línea de código. Su punto más débil llega al decidir qué significa esa evidencia y qué queda autorizado para usarla. Se puede abrir una cita perfectamente válida que ya contradice la respuesta.

Mi apuesta para la siguiente versión sería **revisar las decisiones por asunto**. En directo, una frase para responder y una pregunta útil para aclarar lo que falta. Al terminar, una lista corta de discrepancias con sus citas. Al volver, qué sigue vigente y qué queda por resolver. La transcripción íntegra sigue a un clic.

### Las decisiones que tomaría ahora

| Orden | Cambio | Por qué va aquí |
|---|---|---|
| 1 | Cerrar las discrepancias en permisos de PDF, cambios de perfil y ciclo del audio de Live. | El usuario debe poder anticipar qué sale del Mac antes de una pregunta, incluso con la ventana plegada. |
| 2 | Separar corregir texto, validar una decisión y autorizar su uso en un ticket. | Hoy una negativa puede entrar en el brief y cambiar un nombre puede eliminar el aviso que la cuestiona. |
| 3 | Hacer que Responder, Auto y el idioma enseñen lo que realmente harán. | En medio de una frase, una sugerencia sobre el turno equivocado cuesta más atención que una espera breve. |
| 4 | Sustituir los dos cierres paralelos por una revisión con varias salidas. | Corregir una cifra una vez debe bastar para detectar qué se ha quedado antiguo. |
| 5 | Dar continuidad a la serie y diferenciar entrevistas. | Así se evita volver a explicar el proyecto y se deja de pedir implementar requisitos al cerrar una entrevista. |

### Qué conservaría

- Dos pistas independientes, confirmación incremental, huecos, texto original, recuperación ante fallos y capacidad de seguir capturando si el asistente falla. El usuario puede seguir escuchando aunque un modelo tarde.
- Procesamiento local, elección explícita de nube, acceso bajo demanda al calendario y posibilidad de no conservar WAV. El primer destino sigue siendo un Mac individual.
- Citas navegables con regreso al punto anterior, contexto de notas y Git, permiso separado para la conversación previa y búsqueda local aun sin asistente. Una nota y una línea de código pueden cambiar la calidad de una respuesta técnica.
- La barra nativa que conserva el foco de Meet, los atajos, la confirmación de fin y la identidad carbón y lavanda. El problema visual principal es la jerarquía.
- El paquete de cuatro Markdown con anclas estables y una misma revisión para vista, copia, guardado y publicación. La divergencia detectada está entre ese paquete y el resumen editable, no entre las copias del paquete.

La base es la ficha vigente de WhisperBuddy y las notas **Producto, Arquitectura, Diseño y Validación final** del vault, actualizadas el 7 de diciembre de 2026. El plan inicial y la guía **Formato de tickets y PRs** sirven para contrastar la intención. Traté la revisión de noviembre y la auditoría de 0.1.39 como antecedentes. La publicación MIT amplía la importancia del primer uso, pero el vault aún no acredita validación con usuarios externos.

<a id="pruebas"></a>

## 2. Qué falló y cómo comprobarlo

**P0** indica que lo corregiría antes de confiar en el resultado para compartir o implementar trabajo. **P1** afecta al uso frecuente. **P2** añade valor una vez resuelto lo anterior. Son prioridades de producto. Las pruebas siguientes usan material inventado. Ninguna petición llegó a Gemini.

### P0 · Un perfil puede mezclar fuentes de proyectos distintos

**PDF. Reproducción en React y prueba independiente en Rust.** En A añadí un PDF para el perfil Reunión y otro solo para A. Al preparar B, del mismo perfil, la interfaz podía decir «Sin fuentes locales» y omitir el PDF heredado. Después de crear B ya aparecía en Fuentes y adjuntos. Con una pregunta coincidente construí el cuerpo de la petición de Gemini Flash en memoria usando la recuperación y el serializador del proyecto.

| Marcador en el cuerpo construido | A · Reunión | B · Reunión | C · Entrevista |
|---|---|---|---|
| PDF del perfil Reunión | Sí | **Sí** | No |
| PDF exclusivo de A | Sí | No | No |

El alcance de perfil está documentado. El problema es que el perfil equivale a todas las reuniones o todas las entrevistas, la preparación cuenta notas y repos por separado y falta la autorización remota individual que promete el [README](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/README.md?plain=1#L44). La [guía de PDF](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/docs/integrations.md?plain=1#L7) sí avisa de que los pasajes van al proveedor elegido. La prueba muestra texto pertinente dentro de una petición preparada, sin transferencia del archivo completo ni constatación de una exposición real.

**Otro recorrido.** En la preparación de una Reunión añadí un repositorio para todas las sesiones del perfil, permití nube y cambié a Entrevista. El puente simulado recibió el perfil nuevo con `allowGemini=true`. Cambiar el alcance de una fuente sí restablece el permiso. Cambiar el tipo de reunión conserva el del borrador.

**Decisión.** Separar propósito (reunión o entrevista) de ámbito (esta sesión, esta serie o perfil explícito). Por defecto, esta sesión. Mostrar lo heredado antes de crear, permitir excluirlo de esta sesión sin borrarlo y pedir autorización de texto por PDF. Si cambia el destino, retirar el permiso en el borrador y revisar el cambio. Tratar permisos antiguos de PDF como locales hasta una elección explícita. Filtrar antes de recuperar y volver a comprobar antes de enviar o reintentar. Hasta entonces, usar Ollama para material sensible y revisar los PDF ya asociados al perfil. Limitar un PDF nuevo a la sesión evita heredarlo en otra, aunque Gemini puede recibir extractos en la sesión que lo contiene.

**Aceptación.** Repetir la tabla con nube desactivada, activada solo para A y revocada durante el reintento. Comparar los cuerpos de texto y Live con marcadores ficticios. El contador visible debe describir exactamente las fuentes habilitadas. Cambiar de perfil nunca traslada una autorización de nube en silencio.

Evidencia · [SessionSetup.tsx · 289](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SessionSetup.tsx#L289) · [SessionSetup.tsx · 378](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SessionSetup.tsx#L378) · [LocalSources.tsx · 25](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/LocalSources.tsx#L25) · [LocalSources.tsx · 226](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/LocalSources.tsx#L226) · [Workspace.tsx · 964](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L964) · [Workspace.tsx · 1776](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1776) · [memory.rs · 77](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L77) · [memory.rs · 1663](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L1663) · [providers.rs · 936](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L936) · [providers.rs · 1265](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L1265) · [providers.rs · 1888](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L1888) · [providers.rs · 1942](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L1942).

### P0 · Una negativa entra en trabajo para implementar

Ejecuté el clasificador real, la persistencia SQLite, la reapertura y la generación de documentos. Estos ejemplos aíslan las reglas y no dependen de errores de voz o del razonamiento de un modelo.

| Entrada literal | Resultado observado | Tratamiento propuesto |
|---|---|---|
| «No me parece bien guardar los datos 90 días.» | Acuerdo inferido. Aparece en Acta, Tickets y como criterio en el brief. | Objeción. Pedir aclaración si se desconoce la regla vigente. |
| «Todavía no queda aprobado el presupuesto.» | Acuerdo. | Pendiente de aprobación. |
| «No vamos con la opción B.» | Acuerdo. | Posible descarte de B. Nunca pedir implementar B. |
| «This never works for us.» | Acuerdo. | Problema reportado, sin decisión. |
| «Acordamos mantener 30 días. No hemos acordado pasar a 90.» | Una única propuesta para todo el turno. Sucede también con el equivalente en inglés. | Dos afirmaciones con estados distintos y la misma cita de origen. |
| «Acordamos no enviar la factura por correo.» | Acuerdo. Control positivo correcto. | Conservar la prohibición como restricción aprobada. |

En la primera fila el texto negativo sigue visible. El fallo consiste en darle categoría de acuerdo, convertirlo en tarea y pedir demostrarlo. Una excepción para cada frase se quedaría corta. El turno es una unidad de audio y puede contener varias decisiones. Un mismo acuerdo puede también necesitar una propuesta y la confirmación del siguiente hablante.

**Segunda reproducción.** Cambié únicamente el hablante de Alex a Lucía conservando el estado que el formulario envía por defecto. El campo `reviewed` pasó de falso a verdadero. El estado siguió siendo acuerdo, desapareció «revisar clasificación» del acta y el ticket perdió su advertencia. La clasificación resumida se ve bajo «Detalles del acta», pero guardar no exige decidir sobre ella.

**Decisión.** Guardar una corrección de texto o hablante sin confirmar el sentido. Mantener separado el estado de negocio de la validación humana. Una clasificación automática puede aparecer en «Por revisar» con su evidencia. Solo una decisión vigente, validada y seleccionada debe producir instrucciones de implementación. Los acuerdos negativos se redactan como restricciones. Los desacuerdos se conservan como tales. Al migrar un registro antiguo, preservar el trabajo hecho y mostrar «Revisión previa» si se desconoce qué confirmó la persona.

**Aceptación.** Las seis filas anteriores, sus variantes EN/ES y un cambio de nombre deben pasar por captura simulada, reapertura, acta, tickets y brief. Cero criterios de implementación procedentes de una objeción o una inferencia pendiente. La prohibición confirmada debe seguir visible.

Evidencia · [memory.rs · 912](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L912) · [memory.rs · 945](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L945) · [memory.rs · 1009](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L1009) · [memory.rs · 1127](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L1127) · [Workspace.tsx · 187](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L187) · [Workspace.tsx · 236](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L236) · [memory.rs · 1216](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L1216) · [exports.rs · 73](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/exports.rs#L73) · [exports.rs · 205](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/exports.rs#L205) · [exports.rs · 229](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/exports.rs#L229) · [exports.rs · 279](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/exports.rs#L279).

### P0 · El final de la llamada debería cerrar también el audio de Live

**Interfaz reproducida y riesgo inferido en Rust.** Tras pausar o terminar, una pregunta escrita en esa misma sesión con Live previamente autorizado seguía pidiendo asistencia con permiso de audio. El búfer conserva hasta 12 s medidos desde el último bloque. El camino de parada no lo vacía. La consulta libre puede leerlo por ID de reunión sin exigir captura activa. El permiso guardado sí se valida y el búfer está limitado a la misma reunión. No comprobé una transmisión real, ni grabación nueva durante la pausa.

**Decisión.** Vaciar e invalidar el búfer en pausa, fin, revocación y cambio de destino. Exigir captura activa y audio posterior al consentimiento. Detener envíos pendientes al cambiar la política. Al consultar el historial ofrecer solo texto con confirmación si se cambia de proveedor. Mostrar en la barra qué puede salir del Mac. «Guardar WAV» controla la copia en disco, «Ocultar al compartir» la ventana y «Audio para Gemini» las consultas remotas. Son tres decisiones distintas.

**Aceptación.** Audio ficticio reconocible antes y después de cada límite, consulta libre y consulta automática, conexión retrasada y reintento. Cero bytes de audio durante pausa y después del cierre. Al reanudar, solo audio nuevo. Conservar la consulta de texto y la pista local si falla el proveedor.

Evidencia · [capture.rs · 347](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/capture.rs#L347) · [capture.rs · 1380](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/capture.rs#L1380) · [capture.rs · 1540](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/capture.rs#L1540) · [providers.rs · 358](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L358) · [providers.rs · 1717](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L1717) · [providers.rs · 1801](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L1801) · [providers.rs · 1993](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L1993) · [Workspace.tsx · 1716](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1716).

### P1 alta · El historial puede sostener dos versiones incompatibles

| Prueba sobre SQLite y documentos | Resultado | Cambio mínimo |
|---|---|---|
| Preguntar «¿Cuándo vence el plazo?» y recibir «No sé» o «Se corta» de la otra pista. | La pregunta desaparece del acta y del brief. «El lunes» da el mismo resultado. Con otra pregunta permanece. | Marcar «Posible respuesta» y vincular el turno. Mantener abierta cuando falte una respuesta pertinente. |
| Cambiar el resumen editable de 30 a 15 días y guardarlo. | El resumen conserva 15. Acta, tickets y brief conservan 30 porque salen de los turnos. | Avisar «Editas solo el resumen» y ofrecer «Corregir la decisión» con cita. Conservar la redacción libre. |
| Guardar una respuesta ficticia de 30 días, rectificar la intervención a 15 y reabrir. | La respuesta conserva 30, su referencia devuelve 15 y la respuesta sigue figurando con cita. | Marcar «Fuente modificada» y permitir volver a consultar. Mantener el histórico sin hacer pasar su contenido por vigente. |
| Guardar que B sustituye a A y luego enviar la revisión de B sin vínculo. | A sigue sustituida y B conserva el vínculo. Tampoco se ofrece quitarlo tras guardar. | «Deshacer sustitución» con vista del efecto en ambas decisiones y posibilidad de elegir el vínculo correcto. |

La regla de preguntas acepta dos palabras de otro hablante en los tres turnos siguientes y hasta 45 s después para preguntas sin revisar. Las demás pruebas muestran el límite de usar solo un identificador estable. También hace falta conocer la revisión a la que apuntaba la respuesta.

Evidencia · [memory.rs · 2317](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L2317) · [exports.rs · 106](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/exports.rs#L106) · [SummaryReview.tsx · 97](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SummaryReview.tsx#L97) · [memory.rs · 2612](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L2612) · [exports.rs · 310](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/exports.rs#L310) · [answers.rs · 75](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/answers.rs#L75) · [answers.rs · 178](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/answers.rs#L178) · [Workspace.tsx · 258](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L258) · [memory.rs · 1180](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L1180).

### P1 alta · La ayuda puede llegar a destiempo o para otra frase

Reproducciones con React y el puente de escritorio simulado. Los resultados describen estados de la interfaz y solicitudes al puente.

| Acción | Hoy | Conducta propuesta |
|---|---|---|
| Ver B provisional después de A confirmada y pulsar Responder. | La solicitud apunta a A. Si solo existe un turno confirmado del micrófono, puede apuntar al propio usuario. | Fijar ID y pista de B. Mostrar «Esperando fin de frase». Si se descarta, ofrecer A por su minuto. Nunca saltar de voz sin indicarlo. |
| Activar Auto en Live sin autorizar audio. | «Auto-Answer activo», cero consultas para una pregunta que con Ollama produce una. | «Auto en espera · falta permiso» y acceso a cambiar a local o autorizar. Mantener el bloqueo. |
| Recibir B mientras la sugerencia automática A sigue pendiente. | Se cancela A y se retira su tarjeta. Con una petición manual en curso B se omite. Los turnos permanecen. | Cancelar rectificaciones del mismo asunto. Para otra pregunta, dejar «Sin atender» en una lista discreta, con respuesta manual y sin nuevas llamadas automáticas. |
| Cambiar de Ollama a Flash dentro de la espera de Auto. | La pregunta anterior al cambio llega al puente con el nuevo proveedor. | Cancelar la espera al cambiar proveedor, sesión o permisos. Nunca enviar retroactivamente por defecto. |

**Preguntas que realmente haría un equipo.** Probé directamente `isQuestion` con 15 frases nuevas, sin turnos anteriores. Son ejemplos dirigidos, separados del control de 76 frases. El punto en una versión o decimal puede cortar la oración y el filtro de conversación confunde una acción del producto con una orden de videollamada.

| El detector la deja pasar sin activar la sugerencia | Esta variante sí la detecta |
|---|---|
| ¿Quién valida? | ¿Quién valida esto? |
| ¿Puedes activar las alertas? | ¿Puedes habilitar las alertas? |
| ¿El SLA es 99.95% o 99.99%? | ¿El SLA es 99% o 98%? |
| ¿Podemos lanzar v1.2 hoy? | ¿Podemos lanzar mañana? |
| Podemos activar la integración de Slack. | ¿Podemos activar la integración de Slack? |

Proteger decimales y versiones antes de separar frases. Tratar «activar» según su objeto. Una pregunta muy corta con contexto reciente podría aparecer como sugerencia manual. Mantener el rechazo a «¿Puedes activar el micrófono?» y evitar enviar cada frase dudosa al proveedor. Medir cobertura e interrupciones juntas. Evidencia · [autoAnswer.ts · 23](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/autoAnswer.ts#L23) · [autoAnswer.ts · 46](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/autoAnswer.ts#L46) · [autoAnswer.ts · 90](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/autoAnswer.ts#L90) · [autoAnswer.ts · 168](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/autoAnswer.ts#L168).

El contrato actual habla de la «última intervención remota confirmada». La franja puede mostrar otra distinta y el botón carece de minuto o destinatario. Una corrección pequeña sería «Responder a 12:59» mientras se desarrolla el anclaje al provisional.

Evidencia · [Workspace.tsx · 445](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L445) · [Workspace.tsx · 568](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L568) · [Workspace.tsx · 619](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L619) · [Workspace.tsx · 1158](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1158) · [Workspace.tsx · 1501](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1501) · [Workspace.tsx · 1520](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1520) · [Workspace.tsx · 1545](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1545) · [LiveSession.tsx · 138](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/LiveSession.tsx#L138) · [LiveSession.tsx · 218](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/LiveSession.tsx#L218) · [autoAnswer.ts · 238](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/autoAnswer.ts#L238).

<a id="recorrido"></a>

## 3. Recorrido completo y decisiones por superficie

Cada fila resume lo que existe y qué haría con ello. Las mejoras y metas son propuestas. Las etiquetas **DOM** indican comprobación con interfaz React y puente simulado. Los demás juicios de uso proceden de código, documentación y capturas de la entrega.

### Antes de entrar

| Superficie y acciones actuales | Fricción | Decisión |
|---|---|---|
| Instalación pública MIT, DMG con firma ad hoc, descarga de modelos, Ollama por separado. [Guía](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/docs/whisperbuddy.md?plain=1#L5) | Abrir la app, conseguir voz y conseguir respuestas son tres hitos. Un fallo de uno parece un fallo de todo. | **P1.** Separar «Transcripción lista» de «Asistencia disponible». Mostrar el siguiente paso y el espacio necesario antes de descargar. Para distribución, priorizar notarización y probar la primera sesión en otro Mac. |
| Biblioteca vacía, calendario, nueva reunión, ajustes, buscador y contador. [Workspace.tsx · 1585](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1585) | Se repiten la marca y el cero. Se puede buscar en un historial vacío. Para descubrir el producto hay que preparar una sesión. | **P1.** Retirar búsqueda y contador mientras esté vacía. Ofrecer «Preparar mi primera reunión» y «Probar con una conversación de ejemplo». La demostración abre una cita y enseña una rectificación, sin dispositivos ni credenciales. |
| Biblioteca poblada, agrupación por serie, plegado persistente, reutilizar, borrar. [Workspace.tsx · 1479](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1479) | «Finalizada» informa de la captura. No indica si queda una decisión abierta. Se filtra por título, serie y descripción. La papelera ocupa más atención de la necesaria. | **P1.** Próxima acción en cada fila, p. ej. «Revisar 2 cambios» o «Continuar serie». Borrar en menú con la confirmación existente. Búsqueda local de acuerdos y citas por serie, separada del permiso de usar contenido en otra sesión. |
| Calendario bajo demanda, días agrupados, recurrencias, retorno manual y ajustes de permiso. [CalendarPicker.tsx · 20](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/CalendarPicker.tsx#L20) | Es una buena vía de entrada. Una sesión creada desde un evento aún exige comprobar fuentes y motor. | Mantener acceso bajo demanda. Ofrecer el evento cercano dentro de la preparación abierta por el usuario, con fecha, serie y «Abrir sesión de hoy» si ya existe. Evitar duplicados y conservar «Sin evento». |
| Paso Información, perfil Reunión o Entrevista, nombre, contexto, PDF, notas, Git. Paso Configuración, idioma, motor, proveedor, modelo, Auto, Live y WAV. [SessionSetup.tsx · 285](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SessionSetup.tsx#L285) · [SessionSetup.tsx · 362](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SessionSetup.tsx#L362) | Un campo libre mezcla objetivos, nombres y reglas. Se vuelve al primer paso para revisar fuentes. Prepararse, crear y empezar requieren varias decisiones incluso al repetir. | **P1.** Mantener preparación completa. Añadir ruta rápida para una sesión conocida con el objetivo «¿Qué hay que aclarar hoy?», resumen de entradas y botón explícito «Iniciar captura». Conservar «Preparar para después» y el borrador. Nunca empezar al elegir un evento. |
| Interfaz en sistema, ES o EN. Transcripción en ambos, solo ES o solo EN. Parakeet Ultra y Whisper Turbo. [SessionSetup.tsx · 61](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SessionSetup.tsx#L61) · [capture.rs · 492](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/capture.rs#L492) | **DOM.** «Solo español» puede quedar junto a Ultra, que detecta el idioma. La etiqueta recomendada no cambia la selección. La preferencia manual es intencionada. | **P1.** Automático sigue el idioma mientras no haya elección manual. Si se eligió Ultra, explicar «Detección automática. Para fijar español usa Turbo». Ofrecer cambio o descarga. Mostrar el idioma efectivo al iniciar. |
| Ollama, Flash, Live, simulador. Modelos configurables. Llavero y alternativa cifrada para Gemini. [Workspace.tsx · 1894](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1894) · [SessionSetup.tsx · 378](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SessionSetup.tsx#L378) | **DOM.** Explorar Gemini en Ajustes desde la biblioteca cambia el proveedor predeterminado. Dentro de una sesión el mismo selector configura modelos. En preparación, Ollama → Gemini → Ollama descartó el modelo propio del borrador. | **P1.** Separar «Predeterminado para nuevas reuniones», «Asistente de esta sesión» y «Configurar proveedores». Recordar el modelo por proveedor. «Clave guardada» y «Responde» deben ser estados diferentes. Sacar Simulador al ejemplo. |
| Micrófono, salida, entrada virtual, proceso, refrescar, restablecer, aplicar en vivo y reconectar. [Workspace.tsx · 974](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L974) · [Workspace.tsx · 1348](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1348) · [Workspace.tsx · 1870](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1870) · [capture.rs · 172](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/capture.rs#L172) | **DOM.** Una entrada virtual vacía permite intentar iniciar, aunque Rust la rechaza. Una app elegida en A se pasó también a B mientras WhisperBuddy siguió abierto. El proceso apareció tras refrescar. | **P1.** Conservar la última selección válida. Revalidar y nombrar la aplicación antes de iniciar. Indicar que un navegador puede incluir varias pestañas. Ensayo local voluntario de 10 s sin conservar audio. Mostrar «Solo transcribir» si falta Ollama. |

### Durante la conversación

| Superficie y acciones actuales | Qué conservar y qué cambiar |
|---|---|
| Dos pistas, VAD, recuperación del motor, eco, provisional y definitivo, huecos, pausa y fin. [Captura](../src-tauri/src/whisperbuddy/capture.rs) | Separar «recibe audio», «detecta voz» y «genera texto». Una fuente conectada puede estar en silencio. Si la pista falla, mantener la sana y mostrar causa y reintento en esa pista. Mantener el doble toque de fin. En pausa nombrar qué se detuvo y qué sigue disponible. |
| Transcripción desplazable, buscador, Ir al final, respuesta y lápiz por línea, hablante, estado y original. [Workspace.tsx · 1665](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1665) · [memory.rs · 2494](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L2494) | No convertir cada frase en una ficha administrativa. Mantener ambas acciones accesibles por teclado y puntero. Dar peso a cifras, cambios y dudas marcadas. Añadir «Marcar para revisar» con un gesto que no requiera clasificar ni escribir. Mantener la lectura al llegar texto. Un hablante remoto desconocido permanece sin atribuir. |
| Pregunta libre, Responder ⌘↩, sugerencia por línea, longitud breve/estándar/detallada, Auto y silencio. [Workspace.tsx · 1701](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1701) · [providers.rs · 922](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L922) | **P1.** Empezar con una réplica que se pueda leer en voz alta. Alternar «Responder» y «Aclarar». Ejemplo de aclaración ante los 90 días sin aprobar, «¿Seguimos con 30 hasta que se apruebe el cambio?». La opción de recuperar acuerdos puede vivir en el buscador. Mostrar razonamiento técnico, condiciones y prueba bajo «Ampliar». |
| Sin respuesta, reintento, propuestas, avisos de cita o búsqueda, detalles de modelo, duración y extractos. [Workspace.tsx · 1732](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1732) | Mantener la distinción entre dato y propuesta. «Sin respuesta» no dice qué hacer. Ofrecer el mejor paso según la causa, p. ej. «Falta aprobación · preguntar al equipo», «Índice incompleto · repetir» o «Ollama no responde · reintentar». Los diagnósticos siguen accesibles. |
| Ventana completa, flotante, franja, dos paneles, chincheta, arrastre, redimensionado, opacidad, ocultación. [LiveSession.tsx · 131](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/LiveSession.tsx#L131) · [Pantalla compartida](screen-sharing.md) | **P1.** Mantener el foco externo, el estado de pistas, Responder, Pausa, Fin y acceso a Auto. Conmutar el resto desde «Vista» y recordar la última disposición. Separar visualmente envío a proveedor y exclusión de capturas. Con ambos paneles cerrados el proveedor debe seguir identificado. |
| Captura a demanda ⌘⇧↩, selección nativa, vista previa, reemplazo de un adjunto, OCR con permiso de texto y cita al minuto. [Integraciones](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/docs/integrations.md?plain=1#L19) | **P2.** Una captura sustituye a otra y se pueden perder citas útiles. Guardar solo las imágenes confirmadas en una cronología corta con nombre, minuto y permiso por imagen. Permitir retirar una sin afectar las demás. Si falla OCR, mostrar el adjunto como imagen sin texto utilizable. |
| Notas Markdown, carpeta, Obsidian, Git, Graphify vigente, reindexación, alcance y permisos. [LocalSources.tsx · 273](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/LocalSources.tsx#L273) · [memory.rs · 2040](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L2040) · [Contexto](local-context-design.md) | Ya hay mucho valor aquí. Separar «enlazada», «lista», «autorizada para este proveedor», «incluida en esta petición» y «citada». Mostrar solo la excepción y la cita por defecto. Si código y acta difieren, presentar «El equipo pidió 30 días. El código aún usa 90» con dos fuentes, sin convertir el código en requisito. |
| Selector de idioma en vivo, atajos globales y locales, movimiento y transparencia reducidos. [Interfaz](interface.md) | Mantener el cambio ES/EN sin alterar citas. Revisar VoiceOver, etiquetas de estado y orden de foco en ambos idiomas. ⌘⇧J alterna la asistencia con foco en la app. Abrir la vista completa para escribir debe seguir siendo explícito. |

### Después y en la siguiente sesión

| Superficie y acciones actuales | Qué haría |
|---|---|
| Historial, revisión de intervención, original, clasificación, resumen de acta, responsable, fecha y sustituciones. [Workspace.tsx · 236](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L236) | **P0.** Una cola de excepciones por tema. Priorizar objeciones, cifras incompatibles, nombres dudosos y preguntas sin cierre. Dejar autoría y fecha vacías si faltan. La sesión debe poder cerrarse con asuntos abiertos. |
| Ajustes de una reunión terminada, WAV opcional y motor. [Workspace.tsx · 1880](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1880) · [memory.rs · 2361](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory.rs#L2361) · [Archivos](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/docs/whisperbuddy.md?plain=1#L104) | El interruptor sigue editable al terminar. Modificarlo no borra ni recupera audio. Mostrar el estado real y el motor usado. Si hay WAV, escuchar unos segundos alrededor de la cita y borrar solo audio con confirmación. Resolver tramo, canal y pausas, sin asumir un WAV continuo. Si no hay audio, mostrar original y contexto. |
| Resumen por extracción local, Ollama o Flash. Generar, cancelar, revisar, editar, regenerar, restaurar, guardar PDF, Markdown o nota. [SummaryReview.tsx · 116](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SummaryReview.tsx#L116) · [SummaryReview.tsx · 175](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SummaryReview.tsx#L175) | Preservar el permiso para enviar la transcripción completa cada vez y el respaldo local por bloques. Presentar los cambios antes de regenerar. Diferenciar redacción propia de decisiones validadas. Mantener la nota fechada en carpetas, incluido el vault. |
| Entregables, pestañas con flechas, vista o Markdown, copiar, guardar cuatro, abrir carpeta y publicar. [Workspace.tsx · 1941](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1941) | **P1.** Un solo destino de revisión con varias vistas. Copiar solo lo necesario, guardar una selección con sus referencias o el paquete completo. Si se copia un ticket suelto, incluir una cita autocontenida. Un enlace relativo a un archivo ausente no basta. Mantener el corte temporal de las vistas en directo. |
| Continuar preparación, copiar PDF, reautorizar fuentes, conversación anterior opcional y eliminación individual. [SessionSetup.tsx · 326](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/SessionSetup.tsx#L326) · [lifecycle.rs · 211](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/lifecycle.rs#L211) | El acceso al antecedente directo ya existe. El respaldo busca por estado y puede traer inferencias sin verificar `reviewed`. Mostrar «Desde la sesión anterior» con decisiones confirmadas y preguntas aún abiertas, seleccionables y con procedencia. No heredar en cascada ni enviar a la nube por pertenecer a la serie. |
| Entrevista con contexto y documentos propios. [providers.rs · 928](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers.rs#L928) · [exports.rs · 265](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/exports.rs#L265) | **P2.** Cambiar el resultado final según el trabajo. En entrevista mostrar preguntas, respuestas propias, ejemplos que faltaron y seguimiento. En directo, un ejemplo verificable del material autorizado o una petición de aclaración. Evitar historias personales inventadas. Ocultar por defecto tickets y el mandato de implementar. |
| Archivo privado opcional, lectura, navegación, anclas, descarga Markdown, API, copias y restauración. [Workspace.tsx · 1979](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Workspace.tsx#L1979) · [Servidor](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/deploy/server.py#L203) · [Operación](self-hosted.md) | La publicación actual comprende cuatro documentos. El acceso lector abarca todo el archivo. Mostrar qué revisión se publicó y dónde, así como qué queda al borrar en el Mac. Para compartir una sola reunión con terceros, preferir una salida revisada independiente. Si se amplía el archivo, añadir permisos por reunión, retirar copia y localizar su interfaz, que hoy fija español. |

<a id="diseno"></a>

## 4. Rediseño de la interacción

[Abrir el comparador de seis pantallas](whisperbuddy-redesign.html). La vista actual usa capturas de pruebas ficticias de la entrega. La propuesta permite cambiar el proveedor, revisar fuentes, alternar entre respuesta y aclaración, abrir citas, resolver una objeción y ver qué llega al brief. Los datos no salen del navegador.

### El uso diario en tres momentos

**Preparar.** Para la primera sesión basta con demostrar qué puede hacer sin permisos. Al repetir, una sola vista muestra la pregunta que hay que resolver, idiomas efectivos, dos entradas y qué puede consultar el asistente. Los detalles de modelos y credenciales se abren cuando hacen falta. Si la llamada ya empezó, se puede iniciar la transcripción y añadir contexto después.

**Conversar.** A 1210 × 800 conservaría la vista dividida. El panel izquierdo mantiene el hilo y el derecho dedica el primer espacio a una sola respuesta actual con sus citas. El resto se conserva bajo «Anteriores». Si se está leyendo una respuesta anterior, llega un aviso discreto y el contenido permanece quieto. A 760 × 580 priorizaría un panel con cambio directo al otro y retorno al punto anterior.

**Revisar.** Al terminar, abrir «Por revisar» si hay discrepancias. A la izquierda, asuntos ordenados por riesgo. A la derecha, evidencia y una decisión reversible. Si no hay dudas, abrir el resumen. Una sola acción lleva a preparar las salidas. El historial conserva el acceso directo a la transcripción.

### Qué sobra y por qué

| Hoy | Recorte o cambio |
|---|---|
| El flotante tiene diez acciones en el grupo principal a las que se suman Auto, arrastre y controles de panel. En la prueba a 510 px la barra se reparte en varias filas. | Dejar Responder, Vista, Pausa y Terminar en el grupo principal. Auto y destino junto a las pistas. Acceso directo a Transcripción desde la franja. Captura, chincheta, opacidad y preferencias dentro de Vista, conservando el atajo de captura. Probar si capturar merece volver a la barra según uso. |
| La última frase aparece en la franja y puede repetirse en la cronología y en la cabecera de la sugerencia. | Si la selección está visible, usar su minuto y una versión breve en el panel. Conservar el texto íntegro cuando se consulta una respuesta anterior. |
| «Propuesta» designa tanto una sugerencia técnica del asistente como una alternativa debatida en la reunión. | Reservar «Propuesta del equipo» para lo que dijo una persona y «Idea para responder» para lo generado. Solo lo primero es evidencia de la reunión. |
| «Modo privacidad», «Captura», «Auto» y «Guardar pistas WAV» obligan a deducir consecuencias. | Usar «Ocultar al compartir pantalla», «Adjuntar pantalla», «Sugerencias automáticas» y «Conservar audio en este Mac». Si se abrevia en el flotante, mantener nombres accesibles completos y estado efectivo. |
| Plantillas con frases intercambiables, secciones vacías, proveedor editable junto a cada conversación y detalles técnicos siempre disponibles. | Omitir secciones vacías en la lectura, conservar estructura en exportaciones compatibles y mover ajustes de baja frecuencia a un solo lugar. La falta de un dato importante se convierte en pregunta concreta. |
| «Finalizada», «Resumen» y «Entregables» compiten por explicar qué queda por hacer. | «Faltan 2 decisiones por revisar» abre directamente el trabajo pendiente. «Preparar entrega» reúne formato, destino y vista previa. |

### Qué no rediseñaría

Conservaría Instrument Sans, la tipografía monoespaciada para minutos, la marca Dos voces, el coral para grabación y fin y el ámbar para excepciones. En el CSS actual los estados del turno están a 10 px, las horas a 11 y el cuerpo a 15. Subiría la información necesaria para decidir a 12–13 px y probaría cuerpo de 16–18 para la respuesta actual. Reduciría primero los metadatos visibles. Mantendría las dos acciones de cada turno accesibles al teclado y evitaría que dependieran de pasar el puntero.

El movimiento útil es el que deja seguir una cita, una corrección o una respuesta nueva. Mantendría el realce breve y los controles nativos inmediatos. Evitaría animar el texto letra a letra, ondas decorativas y animaciones que muevan el botón de fin. Validaría opacidad al 32 % y 100 %, reducción de movimiento y transparencia, nombres largos, foco de vuelta, monitor 1×/2× y VoiceOver. Evidencia · [Tipografía](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/workspace.css#L273) · [Flotante](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/workspace.css#L914) · [Diálogos](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/Dialog.tsx#L13) · [Diseño](../DESIGN.md).

<a id="entregables"></a>

## 5. Qué debería salir de una reunión

### La diferencia entre una cita y un requisito

Hoy se genera un borrador por cada turno etiquetado como requisito o acuerdo. El título puede ser «Implement meeting requirement from 03:00». La historia repite «user affected by this requirement» y «the cited behavior to be implemented». Los criterios reutilizan el texto, prefijan pruebas e2e y manuales y piden conservar lo que queda fuera de alcance. Cuando no hay resumen del turno, el comportamiento también cae en una frase genérica. Todo esto se construye mediante una plantilla fija. Cambiar de modelo no mejora esa salida. [Generación actual](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/exports.rs#L229).

El resultado tiene la forma de la guía de tickets del vault pero obliga a rehacer el trabajo central. A veces el resultado más útil es explicar por qué falta información para crear la historia. Haría que WhisperBuddy devolviera lo siguiente para el ejemplo de referencia.

| Destino | Resultado propuesto |
|---|---|
| Réplica | «Seguimos con 30 días. Los 90 se plantearon pero quedaron pendientes». Citas 03:00, 22:45 y 23:00. |
| Aclaración | «¿Desde qué evento empiezan los 30 días y quién aprueba una excepción?» Es una pregunta sugerida. |
| Acta | Retención de datos de clientes, 30 días vigentes tras validación. Ampliación a 90 pendiente. Responsable y fecha sin asignar. |
| Ticket | Candidato agrupado por obligación. Falta precisar inicio del plazo, comportamiento al vencer y a quién afecta. Queda fuera de la entrega hasta validarlo. |
| Brief para Claude | «Respeta el plazo de 30 días. No implementes la propuesta de 90. Localiza dónde se configura el plazo, devuelve las referencias y pregunta cómo se calcula el vencimiento antes de cambiarlo». |
| Próxima sesión | «Resolver desde cuándo cuenta el plazo y si se estudia la ampliación». Abrir las citas originales antes de llevarlas a otra reunión. |

**Ejemplo de borrador de ticket en inglés** según la guía del vault. Aquí el hecho disponible permite proponer una comprobación de política. No consta una regla de borrado, un rol de usuario ni el motivo de negocio.

> **Keep the customer data retention period at 30 days**\
> **Status** · Needs clarification. Do not file yet.\
> **Business rule** · The team confirmed 30 days at 03:00 and 03:13. The proposed 90-day period remains pending at 22:45 and 23:00.\
> **Technical value** · Prevent an unapproved proposal from changing the effective retention policy.\
> **Proposed AC1** · For the agreed customer data scope, the effective period is 30 days. Verify the policy against an approved example.\
> **Missing** · Confirm the affected role, intended outcome, start event, expiry behavior and where the policy is enforced.

No añadiría un segundo criterio solo por completar la plantilla. Falta, por ejemplo, decidir qué debería ocurrir al vencer el plazo. Esa respuesta permitiría escribir una prueba de límite con un resultado esperado. Tras resolver los huecos, generar tareas ligadas a criterios verificables y proponer una prueba adecuada al sistema real. Una cita del repositorio puede justificar un módulo concreto y una prueba existente. No inventaría frontend, backend, fecha ni dueño.

### Cómo sostenerlo sin reescribir la aplicación

1. **Intervención.** Conservar ID, pista, tiempo, original, texto corregido y revisión. Una corrección de nombre no aprueba contenido.
2. **Asunto.** Guardar una o más afirmaciones por asunto con tipo, estado de negocio, origen de la clasificación, verificación humana y citas con revisión. Una afirmación puede tener varias citas y un turno puede contener varias afirmaciones.
3. **Cambio.** Registrar sustituciones reversibles. Si cambia una cifra, negación o alcance, marcar los elementos afectados. Conservar la respuesta histórica con fecha y una advertencia, sin replicar extractos de fuentes revocadas.
4. **Salida.** Cada versión apunta a las decisiones y revisiones que usó. Mantener prosa manual aparte y mostrar diferencias antes de regenerar. El usuario decide qué candidatos se convierten en trabajo. No sobrescribir archivos externos ni actualizar el servidor en silencio.
5. **Permisos.** Calcular un mismo conjunto de fuentes permitidas para preparación, búsqueda y envío, según sesión, propósito, origen y destino. Al cambiar una autorización, invalidar cualquier petición pendiente que la utilice. Mostrar cantidades y procedencia sin añadir contenido privado a las métricas.

Empezaría por separar los indicadores de edición y aprobación, y por excluir inferencias de los criterios. El modelo por asunto puede crecer después sin sustituir el registro de turnos. Extraería de [Workspace](../src/whisperbuddy/Workspace.tsx) las decisiones de proveedor efectivo, destino de una respuesta y permisos. Hoy el componente combina esas políticas con diálogos, búsqueda, historial y dispositivos. Es más útil probar esas decisiones por separado que dividir archivos únicamente por tamaño.

<a id="prioridades"></a>

## 6. Orden de entrega y criterios para avanzar

El esfuerzo es relativo. **S** se limita a un control o una regla con pruebas. **M** cruza interfaz y lógica de sesión. **L** modifica persistencia, permisos o varios documentos. No son estimaciones de calendario.

| Orden | Cambio | Esfuerzo | Criterio de aceptación |
|---|---|---|---|
| 01 · P0 | Alinear el aviso de PDF con la realidad y excluir de nube los no autorizados. Mostrar el inventario al preparar y restablecer permisos al cambiar de perfil. | L | A, B y C solo incluyen marcadores autorizados. El permiso de una fuente no viaja al cambiar de perfil. |
| 02 · P0 | Vaciar audio en límites de captura y cortar consultas anteriores al cambio de proveedor. | M | Cero audio residual tras pausa, fin o revocación. Ninguna pregunta retenida cambia de proveedor. |
| 03 · P0 | Corrección textual independiente, tratamiento de negaciones y prohibición de generar trabajo desde inferencias. | M | Ninguna objeción llega como requisito validado. Cambiar solo el hablante no retira una alerta. |
| 04 · P1 | Hacer visibles el turno objetivo, el estado real de Auto y la ruta local o remota. | M | El ID solicitado coincide con el mostrado. Sin turno, se explica. Sin permiso, Auto no dice activo. |
| 05 · P1 | Corregir modelo por proveedor e idioma efectivo. Validar entradas antes de iniciar. | M | Cambiar de proveedor y volver conserva el modelo. Entrada inválida tiene solución antes del inicio. |
| 06 · P1 | Mantener preguntas sin resolver y detectar citas modificadas. Deshacer sustituciones. | M | «No sé» queda abierto. Una respuesta antigua avisa al cambiar su cita. Una sustitución errónea se revierte. |
| 07 · P1 | Revisión única y candidatos de ticket por asunto. | L | Cada salida indica su revisión. Una cifra corregida identifica documentos afectados sin perder redacción manual. |
| 08 · P1 | Barra compacta, asistencia actual y «Aclarar». | M | Con Meet enfocado se puede contestar, consultar una cita y volver. Sin saltos de controles a 510, 650 y 690 px. |
| 09 · P1 | Biblioteca útil desde cero, ejemplo ficticio y sesión rápida. | M | Un usuario nuevo prueba una cita sin configurar servicios. Un recurrente identifica motor, fuentes y destino antes de iniciar. |
| 10 · P2 | Audio por cita, varios adjuntos, pendientes por serie y cierre de entrevista. | L por conjunto | Probar por separado la demanda de cada mejora. Mantener aislamiento y borrado verificables. |

**Si solo hubiera margen para una iteración**, entregaría 01–03 y el aviso de Auto bloqueado. Probaría el prototipo del cierre mientras se hacen esas correcciones. Los cambios de presentación pueden esperar a que el dato que muestran sea fiable.

### Tres oportunidades que sí merecen un ensayo

- **Preguntar antes de que termine la llamada.** A petición, mostrar una única duda decisiva por un dato incompatible, un plazo sin fecha de inicio o una obligación sin responsable. Después de una respuesta explícita, retirar la sugerencia y conservar ambas citas. Medir cuántas aclaraciones cambian el acta.
- **Contrastar lo pedido con lo implementado.** Al activar notas o Git, mostrar «Se pidió», «El proyecto hoy» y «Falta decidir» con su procedencia. Dar una frase para la llamada y dejar el detalle técnico bajo demanda. Medirlo con una consulta técnica con y sin fuente, como pide el vault.
- **Recordar solo lo que sigue abierto.** Preparar la siguiente reunión con una lista seleccionable de cambios y dudas de la serie. Mantener evidente el origen y revalidar permisos. Medir cuánto tarda la persona en identificar qué cambió desde la sesión anterior.

**Aplazaría** traducción permanente, más proveedores y motores, embeddings en producción, un tablero de métricas para el usuario y publicación automática en herramientas de trabajo. Una traducción puntual de una cita podría ensayarse si se observan malentendidos. Tampoco extendería respuestas codificadas para cada tecnología. Ya hay una [guía local específica de PostgreSQL](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers/technical.rs#L64) que exige evidencia. Es útil dentro de ese caso. Para evaluar la capacidad general hay que incluir problemas técnicos que esa vía no cubra.

<a id="metodo"></a>

## 7. Qué sabemos y qué falta medir

| Evidencia | Resultado | Interpretación |
|---|---|---|
| Detector de preguntas ejecutado ahora. [Corpus de control](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src/whisperbuddy/autoAnswer.eval.test.ts#L36) | 76 frases. 37 aciertos positivos, 6 falsas alarmas, 3 omitidas. **86,0 % precisión y 92,5 % cobertura**. | Se escapó «Are there any compliance requirements we should know about?» y se activó «¿Se corta mi audio?». Mide detección, no solicitudes finales ni utilidad. |
| Recuperación y clasificación ejecutadas ahora. [Evaluación](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/memory/eval.rs#L68) | Recupera el turno esperado en **11/13** preguntas de reserva. Las reglas sin modelo aciertan **3/6** etiquetas de decisión, acción o propuesta y no añaden extras en esa muestra. | Recuperar el turno y entender su estado son tareas distintas. El umbral actual de clasificación es 50 %. El dato de 4/6 del vault incorpora un modelo y no es una comparación equivalente. |
| [Pilotos de 0.1.41](validacion-mac-0.1.41.md) con audio ficticio | Meet con Ollama antes del ajuste de precarga, **7/10** en ≤5 s. Paquete definitivo con entradas virtuales, **9/10**, 34/34 turnos y p95 de respuesta de 3,768 s. | La segunda prueba supera la meta de 8/10 en ese escenario. El piloto completo de Meet y el de entradas virtuales tienen condiciones distintas. Una pregunta sobre Slack se convirtió en afirmación. |
| [Consulta sobre texto ya reconocido](validacion-ollama-0.1.41.md) | 10/10 en cinco pasadas con modelo caliente, 624–797 ms. | Excluye la espera del fin de voz y la detección. Es una medición de otro tramo. |
| [Muestra bilingüe humana](validacion-mac-0.1.41.md) | En 39,7 s de material mixto, ambos motores sustituyeron «can’t» por «can» en el mismo turno humano. | Una negación perdida puede invertir un requisito. Priorizar escucha y revisión. Muestra pequeña, sin extrapolar tasas a reuniones reales. |
| [Corrección del resumen en 0.1.42](validacion-mac-0.1.42.md) | La extracción y Ollama recuperaron 30 y 90 por separado en la sesión de referencia. | La omisión de la 0.1.41 ya se corrigió. Los casos nuevos prueban negaciones y consistencia después de editar, problemas distintos. |

### Prueba de campo que decidiría la siguiente inversión

1. Preparar una conversación bilingüe consentida con dos participantes. Alternar idiomas, incluir nombre técnico, cifra decimal, negación, cambio de criterio, pregunta breve y otra sin contestar. Registrar el momento final de diez preguntas con referencia humana. Si se usa Bluetooth, cambiar salida y anotar qué se perdió por pista.
2. Comparar una pregunta técnica con y sin una fuente autorizada en dos ejecuciones aisladas. Pedir a quien escucha que juzgue si la diría, si aporta algo específico, si la cita lo demuestra y si llegó a tiempo. Evitar que la primera respuesta alimente la segunda.
3. Cerrar y contar qué hubo que corregir. Cambiar un nombre, una cifra y una sustitución. Reabrir las citas desde historial, acta y brief. Pasar una decisión al siguiente encuentro y comprobar su origen.
4. Repetir con personas ajenas al proyecto antes de generalizar. Para primer uso, observar si distinguen guardar WAV, enviar audio y compartir pantalla sin consultar la guía.

**Meta del vault** · Al menos 8 de 10 preguntas útiles con cita en cinco segundos desde el final de voz para Auto y desde el envío para una pregunta escrita. Contar también las omisiones. Separar automático de manual y medir una respuesta utilizable, no el primer token.

**Metas nuevas propuestas** · Cero decisiones rechazadas presentadas como aprobadas y cero extractos fuera del alcance autorizado en la batería de control. Medir tiempo hasta primera captura con dos pistas, falsas interrupciones por 30 minutos, preguntas abiertas conservadas, minutos de edición hasta un acta enviable y proporción de tickets aceptados sin reescribir sus criterios. Tomar línea base antes de fijar umbrales de velocidad. Mantener la medición local y sin contenido de conversaciones.

### Trazabilidad y límites de esta auditoría

- **Proyecto.** La etiqueta v0.1.47 apunta a `0ac013b`. Revisé `357b1de`. El diff en `src`, `src-tauri` y `deploy` entre ambas revisiones está vacío. El [informe de la entrega](validacion-mac-0.1.47.md) aporta capturas y validaciones anteriores. La matriz del vault y la [guía de uso](whisperbuddy.md) describen las funciones esperadas.
- **Ejecutado ahora.** Compilación TypeScript y Vite correcta. Vitest, 100 aprobadas y una omitida. Rust, 180 aprobadas, 17 ignoradas y 11 bloqueadas por la denegación de apertura de un puerto local para el servidor de pruebas en [fixture_listener](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/providers/tests.rs#L923). Al excluir esas 11 pasaron las 180 restantes. No se verificó el transporte de esos casos.
- **Casos dirigidos.** Seis ensayos adicionales sobre una copia temporal del código Rust con datos ficticios en SQLite. Cubren clasificación y cambio de hablante, inclusión de PDF en el cuerpo construido sin ejecutar la petición, preguntas, resumen, sustituciones e historial tras reabrir. Los resultados problemáticos descritos son observaciones de comportamiento. La ejecución correcta de un ensayo no significa que el producto cumpla el criterio propuesto.
- **Interfaz.** React con jsdom y el puente Tauri de pruebas para comprobar estados y argumentos. Inspección visual de capturas sintéticas de la 0.1.47, incluyendo 760 × 580, 1280 × 900 y flotante. La ejecución automatizada de Chromium y WebKit y el servidor local quedaron bloqueados. No se repitió la batería visual ni una llamada nativa. Probé las seis vistas del comparador, el cambio de permisos, las citas y la revisión en el DOM. El navegador integrado no admite abrir esta ruta local. Falta verificar el aspecto final del prototipo en un navegador.
- **Integraciones nativas.** El ensayo original se detuvo en el PDF escaneado. Al aislar casos pasaron seis comprobaciones de idioma, PDF textual, PNG y calendario. El OCR de PDF y captura falló en este entorno. Se comprobó que la imagen PDF sí llegó renderizada al reconocedor aunque el mensaje diga que la página no pudo renderizarse. Conviene distinguir fallo de render y fallo de reconocimiento en [integrations_macos.m](https://github.com/OrlandoHVProg/whisper-buddy/blob/357b1deea351b0dc5ebd2671e81145fe7d789432/src-tauri/src/whisperbuddy/integrations_macos.m#L76). La entrega anterior registra ocho casos aprobados. No atribuyo este resultado a una regresión sin repetirlo en el paquete nativo.
- **Alcance.** Sin uso de reuniones personales, credenciales reales, nuevas llamadas, envío a proveedores, publicación, modificación de la app ni cambios en el vault. El archivo autoalojado se inspeccionó por código y documentación. No se desplegó. Las recomendaciones de diseño requieren validación de uso.

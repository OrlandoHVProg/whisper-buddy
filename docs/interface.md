# Interfaz de WhisperBuddy

[English](interface.en.md)

En **Ajustes → Ventana e idioma → Idioma de la interfaz**, puedes seguir el idioma de macOS o elegir español o inglés. La preferencia se guarda y el cambio se aplica también durante una captura. Cada reunión conserva su idioma de transcripción.

Ajustes reúne audio, transcripción, asistencia, ventana e idioma y publicación en una barra lateral. Usa las flechas para cambiar de sección, Inicio o Fin para saltar a un extremo, Tab para entrar en los controles y Escape para volver. Desde la biblioteca, la barra lateral muestra el proveedor predeterminado para nuevas reuniones.

Al abrir **Actualizaciones** desde Ajustes, al volver sigues en la misma sección. Si abriste el aviso de la biblioteca, al cerrar vuelves al aviso o al título de la biblioteca cuando la actualización deja de estar disponible.

**Revisar los PDF antes de empezar**

Puedes añadir archivos tanto en **Información** como en **Configuración**. En el segundo paso, despliega **Adjuntar documentos PDF** o **Revisar PDF**. Al añadir un archivo, la lista muestra su fila. Si hay dos archivos con el mismo nombre, fíjate en el orden de la lista y en si proceden del perfil, de una copia o de esta sesión.

Los PDF y las fuentes del perfil aparecen sin marcar en una reunión nueva. **Incluir en la sesión** deja que la búsqueda local consulte ese PDF del perfil. **Compartir con Gemini** autoriza a enviar el texto de ese archivo con su nombre y número de página durante esta sesión. El contador indica cuántos PDF tienen permiso. Quitar el PDF o excluirlo revoca el permiso. Si lo vuelves a incluir, tendrás que concederlo de nuevo.

**Elegir lo que no se cuenta en una entrevista**

En una entrevista con Gemini Flash, abre **Fuentes y adjuntos → Lo que no se va a contar**. Verás tus notas por frases, con lo que Gemini ha marcado como privado. Pulsa una frase para ocultarla o volver a contarla. Para ocultar solo una parte, selecciónala con el ratón y pulsa **No contar esto**. **Cambiado por ti** deshace tu cambio. **Solo lo oculto** deja a la vista lo que no se va a contar. Con el teclado, muévete con las flechas y pulsa Intro o Espacio.

Al abrir la pantalla, Gemini lee las notas autorizadas que falten. Puedes marcar frases mientras tanto. Si no puede leerlas, un aviso ofrece **Reintentar ahora**. Tus cambios se guardan en este Mac, solo para esa entrevista, y se aplican desde la siguiente respuesta. Si ocultas algo mientras se prepara una respuesta, esa consulta se cancela y puedes repetirla. Si después cambias en Obsidian una frase que ocultaste, la pantalla te avisa para que la ocultes otra vez. De la sesión anterior y de las notas de Obsidian, Gemini solo recibe extractos si no activas **Leer las notas antes de empezar**. Revísalas tú en esta pantalla.

Con una sesión abierta, **Esta reunión** muestra el proveedor, los modelos y los permisos de Gemini. Las cifras indican cuántos elementos autorizaste, aunque todavía no se haya enviado ninguna consulta. Antes de finalizar la sesión también ves los dispositivos de audio. Si hay un cambio pendiente o una pista necesita reconexión, Ajustes abre **Audio**. Puedes volver a **Esta reunión** para ver la selección que sigue aplicada. **Asistencia** distingue el modelo de la sesión, las ediciones pendientes y el valor para reuniones nuevas.

En el flotante, la transcripción y la respuesta empiezan a partes iguales. El texto de ambas columnas usa el mismo tamaño, peso e interlineado. La barra mantiene a mano Responder, capturar, pausar y terminar. Con Asistencia abierta, el selector indica el proveedor y la barra muestra el canal o un permiso pendiente. Al cerrar Asistencia, el nombre del proveedor vuelve a la barra.

La biblioteca, la preparación y la llamada son tres superficies con densidades distintas. La biblioteca cuenta las reuniones que coinciden con la búsqueda y muestra cuántas sesiones contiene cada grupo. Agrupa las sesiones con la misma preparación y conserva el acceso al calendario. Cada fila tiene botones de preparación y borrado con tooltip. Ajustes está junto a Nueva reunión. Dentro de una sesión guardada, Reuniones lleva de vuelta a la biblioteca. Preparar una sesión abre un asistente con dos pasos. En **Información** eliges perfil, nombre, contexto y PDFs. En **Configuración** eliges idioma, motor local y proveedor, y decides si activas Auto-Answer o guardas las pistas WAV. El selector ofrece Parakeet Ultra y Whisper Turbo. Marca **Recomendado** junto a Ultra para **Español e inglés** y junto a Turbo para **Solo español** o **Solo inglés**. Al cambiar de idioma, la aplicación selecciona el motor recomendado salvo si elegiste otro manualmente. **Ajustes → Transcripción** muestra la recomendación para el idioma de la sesión abierta. Ultra detecta el idioma en las dos pistas. Turbo puede fijar el idioma con **Solo español** o **Solo inglés**.

Durante la llamada, **Flotante** convierte la ventana en una barra translúcida sin marco. En macOS puedes pulsar sus controles mientras la app de la llamada conserva el foco del teclado. Arrástrala desde cualquier parte libre de la barra superior o mueve el tirador con las flechas. Las esquinas izquierdas ajustan ancho y alto con un panel abierto. Con solo la barra, ajustan el ancho y la altura se adapta a los controles visibles. **Vista** reúne la chincheta **Fijar**, la franja con la última intervención, la opacidad del fondo y **Ajustes**. Abre **Asistencia** con la bombilla y **Transcripción** con el icono de subtítulos. La primera vez se abren ambos paneles. Durante la sesión, la ventana recuerda qué paneles dejaste abiertos, su ancho y la última altura con paneles, y ajusta el tamaño al monitor. **Buscar** y **Escribir en vista completa** amplían la ventana y llevan el foco al campo correspondiente.

**Ajustes → Ventana e idioma → Ocultar al compartir pantalla** activa o desactiva la exclusión de capturas también en **Flotante**. Viene activado y conserva la última elección al reabrir. La aplicación que presenta controla el alcance de su captura. [Comprobaciones de pantalla compartida](screen-sharing.md).

Cada pista tiene su propio icono. El punto relleno indica que está conectada. Las barras se iluminan con el nivel de audio. Los estados **Conectando** y **Sin señal** se leen junto al indicador. En **Ajustes → Audio → Aplicar cambios de audio** se cambian el micrófono y la fuente remota dentro de la misma reunión. Si cierras Ajustes, la selección pendiente queda disponible hasta aplicarla, descartarla o terminar la captura. **Usar dispositivos predeterminados** restaura la selección del sistema. Si falla el transcriptor de una pista, **Reintentar** recupera esa pista mientras el audio y el WAV autorizado siguen activos.

Los botones de **Transcripción** y **Asistencia** siguen el orden de los paneles. Una marca indica qué paneles están abiertos. En **Vista**, usa Tab y Mayús+Tab para recorrer los controles y Escape para volver al botón. Si falla la transcripción, usa la flecha de reintento de la pista afectada.

## Responder durante la llamada

**Responder ⌘↩** apunta al minuto de la intervención remota que muestra la barra. Si aún es provisional, espera hasta 15 segundos a que se confirme esa misma frase. Pulsa **Cancelar** o repite el atajo para cancelar la espera. Si la frase se descarta, puedes elegir otra desde la transcripción. Cuando solo ha hablado el micrófono, la acción global espera audio remoto.

Cada intervención confirmada de la llamada tiene dos botones. **Sugerir respuesta** (bocadillo con flecha) usa esa línea y las intervenciones previas cercanas para buscar fuentes pertinentes y proponer una réplica. **Editar intervención** (lápiz) abre el formulario para corregir el texto, el hablante o la clasificación para el acta. Los números de la respuesta abren su fuente. **Volver a la sugerencia** recupera la consulta y la búsqueda que tenías abiertas. **Ajustes → Ventana e idioma → Opacidad del fondo flotante** cambia el fondo de la barra y de los paneles entre 32 % y 100 %.

**Aclarar** pide una pregunta breve para resolver una duda en ese turno. **Contrastar** aparece cuando hay notas o código indexados y autorizados para el proveedor elegido. Pide distinguir qué se solicitó, qué respalda el proyecto y qué sigue pendiente. Los números de cada respuesta permiten comprobar las fuentes. Si se corrige una cita de la transcripción, la sugerencia muestra un aviso.

Durante la llamada, abre **Anteriores** para consultar respuestas anteriores sin que las nuevas desplacen la lectura. **Guardar para el cierre** marca una sugerencia en el historial local y permite consultarla en **Revisar y entregar → Asuntos** o **Entrevista**. Las sugerencias marcadas quedan fuera del acta, de los tickets y del brief. Para quitar una marca, vuelve a pulsarla en Asistencia.

Si falla tu última consulta manual, **Reintentar** vuelve a pedir una respuesta para la misma pregunta o intervención. Puedes cambiar de proveedor antes de reintentar. Una respuesta interrumpida solo se guarda si llega completa.

Si llega otra pregunta mientras el asistente sigue ocupado, **Sin atender** la conserva en la sesión abierta para que decidas si la consultas o descartas. La aplicación evita enviarla en segundo plano. Las rectificaciones y retiradas explícitas pueden cancelar la sugerencia correspondiente.

Cuando Auto-Answer detecta una pregunta válida y el contexto disponible no da una respuesta verificable, **Asistencia** conserva la pregunta con **Sin respuesta**. **Reintentar** vuelve a consultar esa misma pregunta y puede usar aclaraciones cercanas confirmadas después. La tarjeta queda disponible al abrir la reunión desde el historial.

Cuando el reintento produce una respuesta respaldada, **Respondida en reintento** enlaza la nueva tarjeta. **Detalles** muestra cuántos extractos de transcripción, PDF, captura, notas y repos se enviaron al proveedor. También distingue un índice que falló de una búsqueda parcial por tiempo. Los números junto al texto abren las fuentes que citó la respuesta.

En **Ajustes → Asistencia → Longitud de las respuestas**, elige **Breve**, **Estándar** o **Detallada**. **Estándar** es la opción inicial. El cambio se guarda y se aplica a la siguiente consulta, también durante una llamada. En arquitectura, código o diagnóstico, **Idea para responder** identifica la solución sugerida. **Detallada** da espacio para explicar el planteamiento técnico, sus riesgos y cómo evaluarlo con el equipo.

**Fuentes y adjuntos** distingue las fuentes locales enlazadas de las disponibles para el proveedor actual. El recuento se actualiza al cambiar de proveedor o terminar la indexación. En la preparación de otra sesión, **Aplicar permisos de la sesión anterior** recupera los permisos de nube aprobados para las fuentes copiadas y permite revisarlos antes de crear la sesión.

**Terminar** pide una segunda pulsación. El texto **Confirmar fin** ocupa el mismo espacio y permanece visible durante 5 s, también a 510 px. La barra permite activar, silenciar y reactivar Auto-Answer aunque se oculte la franja. La barra indica el destino incluso con los paneles cerrados. Pulsa el nombre del proveedor para revisar los permisos. **Auto en espera** indica un bloqueo. Para usar Gemini Live, autoriza el audio en **Opciones de asistencia**. También puedes elegir Gemini Flash para trabajar con texto. Live puede incluir hasta 12 s de audio reciente con las preguntas escritas o automáticas durante la captura. Las consultas manuales sobre una intervención usan texto. Cambiar de proveedor o modelo cancela las solicitudes pendientes sin reenviarlas. Cuando la privacidad está desactivada, la barra lo indica. Una respuesta sin cita verificable, cortada por el proveedor o con una búsqueda incompleta lleva un aviso en ámbar bajo el texto.

## Volver a una reunión

Pulsa el encabezado de una reunión para plegar o desplegar sus sesiones. El grupo empieza plegado, muestra el número de sesiones y la fecha de la última y recuerda tu elección al reabrir la app. La búsqueda por nombre y descripción abre los grupos con sesiones coincidentes. Al limpiar la búsqueda vuelves a la vista que tenías. Usa los iconos de cada fila para preparar otra sesión o borrarla. Durante una búsqueda, cada grupo conserva su título y muestra las sesiones coincidentes sobre el total. El calendario agrupa los eventos por día y permite preparar sin elegir uno. Una serie recurrente usa el mismo grupo para fechas distintas y permite abrir la sesión que ya existe para esa ocurrencia. El modelo de respuestas se puede cambiar en **Editar modelo** y el motor de voz se puede descargar desde la preparación.

En **Revisar intervención**, el texto y el hablante quedan a mano. Los campos del acta empiezan plegados. **Guardar corrección** permite corregir el texto o el hablante sin aprobar la clasificación. Para aprobarla, pulsa **Confirmar clasificación**. **Revisar y entregar** reúne los asuntos y el resumen. **Resumen** permite restaurar el borrador anterior y ofrece **Guardar PDF**, **Guardar Markdown** y **Guardar nota en carpeta** en **Exportar**. Pulsa **Preparar entrega** para abrir **Entregables de la reunión**. Durante la captura, usa **Entregables**. El diálogo mantiene el tamaño al cambiar de documento o alternar la vista Markdown. El contenido se desplaza dentro del diálogo. Las flechas cambian de pestaña. **Copiar Markdown**, **Guardar los cuatro** y la publicación usan la misma revisión. En directo, **Actualizar vista** incorpora las intervenciones confirmadas después. Tras guardar, puedes abrir la carpeta en Finder. Si publicas en el servidor privado, la confirmación indica los archivos y el alcance de la credencial de lectura. [Guía de revisión y guardado](whisperbuddy.md#revisar-y-guardar-el-resumen).

| Atajo | Acción |
| --- | --- |
| ⌘↩ | Pide una réplica al turno remoto indicado. Si es provisional, espera su confirmación. Funciona durante la captura, incluso con Meet en primer plano y Auto-Answer silenciado. macOS libera la combinación al pausar o terminar. |
| ↩ | Envía la pregunta que escribiste en Asistencia. |
| ⌘⇧↩ | Abre el selector de macOS durante la captura, también con otra app en primer plano. La captura se adjunta tras confirmar en la vista previa. El OCR se ejecuta en el Mac. Para enviarlo a un proveedor remoto, autoriza el texto desde la captura adjunta. |
| ⌘⇧J | Alterna entre Asistencia y vista dividida cuando WhisperBuddy tiene el foco. |

Al pausar o terminar se libera el atajo global de **Captura**. Si otra app usa esa combinación, puedes pulsar el botón o usar el atajo con WhisperBuddy en primer plano. El selector de macOS puede traer WhisperBuddy al primer plano mientras eliges qué capturar.

La identidad usa superficies carbón, texto cálido y un acento lavanda para selección y acciones principales. Ámbar identifica problemas de captura y coral señala grabación o finalización. Instrument Sans se incluye en el paquete bajo SIL Open Font License. La interfaz mantiene foco visible, etiquetas accesibles y reduce las transiciones con la preferencia de movimiento reducido. [Licencia de la fuente](licenses/instrument-sans-OFL.txt).

Genera capturas actualizadas con la [prueba de interfaz](validation.md#interfaz-con-datos-ficticios).

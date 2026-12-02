# Interfaz de WhisperBuddy

La biblioteca, la preparación y la llamada son tres superficies con densidades distintas. La biblioteca cuenta las reuniones que coinciden con la búsqueda y muestra cuántas sesiones contiene cada grupo. Agrupa las sesiones con la misma preparación y conserva el acceso al calendario. Cada fila tiene botones de preparación y borrado con tooltip. Ajustes está junto a Nueva reunión. Dentro de una sesión guardada, Reuniones lleva de vuelta a la biblioteca. Preparar una sesión abre un asistente con dos pasos. En **Información** eliges perfil, nombre, contexto y PDFs. En **Configuración** eliges idioma, motor local y proveedor, y decides si activas Auto-Answer o guardas las pistas WAV. El selector ofrece Parakeet Ultra y Whisper Turbo. Marca **Recomendado** junto a Ultra para **Español e inglés** y junto a Turbo para **Solo español** o **Solo inglés**. Cambiar de idioma conserva el modelo elegido. **Ajustes → Transcripción local** muestra la recomendación para el idioma de la sesión abierta. Ultra detecta el idioma en las dos pistas. Turbo puede fijar el idioma con **Solo español** o **Solo inglés**.

Durante la llamada, **Flotante** convierte la ventana en una barra translúcida sin marco. En macOS puedes pulsar sus controles mientras la app de la llamada conserva el foco del teclado. Arrástrala desde cualquier parte libre de la barra superior o mueve el tirador con las flechas. Las esquinas izquierdas ajustan ancho y alto con un panel abierto. Con solo la barra, ajustan el ancho y la altura se adapta a los controles visibles. La chincheta cambia **Mantener encima**. Puedes ocultar la franja con la última intervención y abrir **Asistencia** y **Transcripción** por separado. Ambos paneles se muestran al entrar en modo flotante. **Buscar** y **Escribir en vista completa** amplían la ventana y llevan el foco al campo correspondiente.

**Ajustes → Modo privacidad** activa o desactiva la exclusión de capturas también en **Flotante**. Viene activado y conserva la última elección al reabrir. La aplicación que presenta controla el alcance de su captura. [Comprobaciones de pantalla compartida](screen-sharing.md).

Cada pista tiene su propio icono. El punto relleno indica que está conectada. Las barras se iluminan con el nivel de audio. Los estados **Conectando** y **Sin señal** se leen junto al indicador. En **Ajustes → Aplicar fuentes** se cambian el micrófono y la fuente remota dentro de la misma reunión. Si cierras Ajustes, la selección pendiente queda disponible hasta aplicarla, descartarla o terminar la captura. **Usar audio del Mac** recupera los dispositivos predeterminados.

Pulsa **Responder ⌘↩** para obtener una réplica a la última intervención remota confirmada. Para elegir otra línea, abre sus acciones y pulsa **Responder**. El asistente toma esa línea y las intervenciones previas cercanas para recuperar el tema y buscar fuentes pertinentes. Los números de la respuesta abren su fuente. **Volver a la sugerencia** recupera la consulta y la búsqueda que tenías abiertas. **Ajustes → Opacidad de la ventana** cambia el fondo de la barra y de los paneles entre 32 % y 100 %.

Si falla tu última consulta manual, **Reintentar** vuelve a pedir una respuesta para la misma pregunta o intervención. Puedes cambiar de proveedor antes de reintentar. Una respuesta interrumpida solo se guarda si llega completa.

Cuando Auto-Answer detecta una pregunta válida y el contexto disponible no da una respuesta verificable, **Asistencia** conserva la pregunta con **Sin respuesta**. **Reintentar** vuelve a consultar esa misma pregunta y puede usar aclaraciones cercanas confirmadas después. La tarjeta queda disponible al abrir la reunión desde el historial.

Cuando el reintento produce una respuesta respaldada, **Respondida en reintento** enlaza la nueva tarjeta. **Detalles** muestra cuántos extractos de transcripción, PDF, notas y repos se enviaron al proveedor. Los números junto al texto abren las fuentes que citó la respuesta.

En **Ajustes → Asistencia → Longitud de las respuestas**, elige **Breve**, **Estándar** o **Detallada**. **Estándar** es la opción inicial. El cambio se guarda y se aplica a la siguiente consulta, también durante una llamada. En arquitectura, código o diagnóstico, **Propuesta** identifica la solución sugerida. **Detallada** da espacio para explicar el planteamiento técnico, sus riesgos y cómo evaluarlo con el equipo.

**Fuentes y adjuntos** distingue las fuentes locales enlazadas de las disponibles para el proveedor actual. El recuento se actualiza al cambiar de proveedor o terminar la indexación. En la preparación de otra sesión, **Aplicar permisos de la sesión anterior** recupera los permisos de nube aprobados para las fuentes copiadas y permite revisarlos antes de crear la sesión.

**Terminar** pide una segunda pulsación. El texto **Confirmar fin** ocupa el mismo espacio y permanece visible durante 5 s, también a 510 px. La barra permite activar, silenciar y reactivar Auto-Answer aunque se oculte la franja. El envío de audio a Gemini Live sigue en **Opciones de asistencia**. Cuando la privacidad está desactivada, la barra lo indica. Una respuesta sin cita verificable, cortada por el proveedor o con una búsqueda incompleta lleva un aviso en ámbar bajo el texto.

Pulsa el encabezado de una reunión para plegar o desplegar sus sesiones. El grupo empieza plegado, conserva el número de sesiones a la vista y recuerda tu elección al reabrir la app. La búsqueda por nombre y descripción abre los grupos con sesiones coincidentes. Al limpiar la búsqueda vuelves a la vista que tenías. Usa los iconos de cada fila para preparar otra sesión o borrarla. El calendario agrupa los eventos por día y permite preparar sin elegir uno. El modelo de respuestas se puede cambiar en **Editar modelo** y el motor de voz se puede descargar desde la preparación.

En **Revisar intervención**, el texto y el hablante quedan a mano. Los campos del acta están plegados y el botón de guardado siempre se ve. **Resumen** mantiene la vista al abrir una cita y reúne PDF, Markdown y Obsidian en **Exportar**. **Entregables** mantiene el tamaño al cambiar de documento o alternar la vista Markdown. El contenido se desplaza dentro del diálogo. Si publicas en el servidor privado, la confirmación indica los archivos y el alcance de la credencial de lectura. [Guía de revisión y guardado](whisperbuddy.md#revisar-y-guardar-el-resumen).

| Atajo | Acción |
| --- | --- |
| ⌘↩ | Pide una réplica a la última intervención remota confirmada durante la captura, incluso con Meet en primer plano y Auto-Answer silenciado. macOS libera la combinación al pausar o terminar. |
| ↩ | Envía la pregunta que escribiste en Asistencia. |
| ⌘⇧↩ | Abre el selector de macOS durante la captura, también con otra app en primer plano. La imagen entra en el contexto al pulsar **Adjuntar a esta reunión** en la vista previa. |
| ⌘⇧J | Alterna entre Asistencia y vista dividida cuando WhisperBuddy tiene el foco. |

Al pausar o terminar se libera el atajo global de **Captura**. Si otra app usa esa combinación, puedes pulsar el botón o usar el atajo con WhisperBuddy en primer plano. El selector de macOS puede traer WhisperBuddy al primer plano mientras eliges qué capturar.

La identidad usa superficies carbón, texto cálido y un acento lavanda para selección y acciones principales. Ámbar identifica problemas de captura y coral señala grabación o finalización. Instrument Sans se incluye en el paquete bajo SIL Open Font License. La interfaz mantiene foco visible, etiquetas accesibles y reduce las transiciones con la preferencia de movimiento reducido. [Licencia de la fuente](licenses/instrument-sans-OFL.txt).

Genera capturas actualizadas con la [prueba de interfaz](validation.md#interfaz-con-datos-ficticios).

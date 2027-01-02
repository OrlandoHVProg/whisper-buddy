# Instalar y usar WhisperBuddy

[English](whisperbuddy.en.md)

## Abrir en Apple Silicon

WhisperBuddy requiere un Mac con Apple Silicon y macOS 14.2 o posterior. Descarga el DMG de [GitHub Releases](https://github.com/OrlandoHVProg/whisper-buddy/releases/latest), ábrelo y arrastra **WhisperBuddy** a **Aplicaciones**. Puedes [compilar y abrir tu propia copia](DEVELOPMENT.md#compilar-desde-una-clonación-limpia).

La descarga tiene firma ad hoc y está sin notarizar. Si macOS la bloquea, verifica primero la suma SHA-256 de la versión descargada. Tras intentar abrirla, puedes autorizar esa copia con **Ajustes del Sistema → Privacidad y seguridad → Abrir igualmente**, si tu Mac ofrece esa opción. En equipos que la restrinjan, usa la compilación local o la distribución aprobada por tu organización. [Cómo abrir una app en macOS](https://support.apple.com/es-es/102445).

Para verificar la descarga, guarda `SHA256SUMS.txt` de la misma versión junto al DMG. En Terminal, desde esa carpeta, ejecuta `shasum -a 256 -c SHA256SUMS.txt`. El resultado debe indicar `OK`.

## Actualizar WhisperBuddy

Si tienes la 0.1.48 o una versión anterior, termina la captura, guarda una copia de los datos, cierra la app e instala el nuevo DMG una vez. Estas versiones aún no pueden avisarte de entregas nuevas.

Desde la 0.1.49, al abrir la app se consulta la última versión estable del repositorio público de GitHub. Si hay una nueva, la biblioteca muestra **Ver actualización**. **Ahora no** oculta el aviso hasta el próximo inicio. Puedes consultar la versión instalada, desactivar **Buscar al abrir WhisperBuddy** o buscar manualmente en **Ajustes → Actualizaciones**. El enlace a [WhisperDev](https://whisperdev.es/) está en la biblioteca y al pie de Ajustes.

- En la edición comunitaria instalada en el Mac, elige **Instalar y reiniciar** desde la biblioteca. La app vuelve a comprobar la versión, descarga el paquete y verifica su firma antes de reemplazarse. El historial y los modelos se guardan fuera del paquete. macOS puede pedir permisos de nuevo.
- Si la descarga está incompleta, la firma no coincide o la versión cambia, vuelve a buscar. Si solo ves **Ver en GitHub**, conserva el método de instalación original. Las copias con firma propia, las entregas privadas y las versiones sin paquete de actualización requieren instalación manual.
- La consulta de inicio usa una petición HTTPS sin cuenta ni token. GitHub recibe la dirección IP y las cabeceras de red habituales. La petición no contiene audio, reuniones, fuentes locales, credenciales ni la versión instalada. Si falla la red, puedes seguir trabajando y reintentar después.

## Primera reunión

La interfaz sigue el idioma preferido de macOS. Elige **Sistema**, **Español** o **English** en **Ajustes → Ventana e idioma → Idioma de la interfaz**. WhisperBuddy guarda esta preferencia para el próximo inicio. Cada reunión tiene su propia selección de idioma de transcripción.

1. Elige **Parakeet Ultra** o **Whisper Turbo** en **Ajustes → Transcripción**. Ultra detecta español e inglés automáticamente. Turbo usa Metal en Apple Silicon y permite fijar un idioma. Descarga el modelo una vez para usarlo sin red.
2. Por defecto la captura usa el micrófono y la salida de macOS. Comprueba que la videollamada usa la misma salida, sobre todo con auriculares. **Usar dispositivos predeterminados** recupera esas fuentes. Para aislar una aplicación, empieza a reproducir audio en ella, pulsa **Actualizar fuentes de audio** y elige el proceso que genera ese audio. En navegadores, el proceso que reproduce puede ser un auxiliar y abarcar varias pestañas. También se admite una entrada virtual separada.
3. Crea la reunión o elige un evento de calendario. En **Configuración**, elige **Español e inglés**, **Solo español** o **Solo inglés**. El selector marca **Recomendado** junto a Parakeet Ultra para una reunión bilingüe y junto a Whisper Turbo para cualquiera de los idiomas por separado. El motor recomendado sigue el idioma hasta que elijas un motor manualmente. Ultra siempre detecta el idioma de forma automática. Si la preferencia guardada apunta a un modelo retirado, el selector muestra el recomendado para el idioma de la reunión. Pulsa **Crear e iniciar captura** o deja la sesión preparada con **Crear reunión** y usa **Iniciar captura** cuando quieras grabar. Concede los permisos de micrófono o grabación de audio que solicite macOS. Core Audio puede tardar en abrir una fuente. Para cambiar de entrada o salida durante la llamada, selecciónala en **Ajustes → Audio** y pulsa **Aplicar cambios de audio**.
4. Usa la búsqueda o el asistente durante la llamada. **Flotante** abre una barra translúcida con Asistencia y Transcripción abiertas. Puedes plegar cada panel. La chincheta controla si permanece encima de otras ventanas. **Auto-Answer** espera una pregunta completa del audio remoto. Puede mostrar una respuesta con cita o una propuesta para un problema técnico. **Silenciar** cancela la consulta automática en curso. Los subtítulos provisionales se distinguen de las intervenciones guardadas. Al pausar o terminar se confirma el audio de voz que queda pendiente. [Controles y atajos](interface.md).
5. Al terminar, abre **Revisar y entregar** y comprueba cifras, nombres y el estado de cada intervención. En las acciones, añade el responsable y la fecha que se hayan dicho explícitamente. Un acuerdo sustituido conserva la cita al anterior. Desde **Preparar entrega**, previsualiza, copia o guarda los cuatro Markdown. Los borradores de tickets tienen la plantilla en inglés. Añade un resumen en inglés durante la revisión si quieres el texto de negocio en ese idioma. Al volver a exportar se crea una carpeta nueva con los cuatro archivos y sus enlaces relativos.
6. Para publicar la reunión elegida en tu servidor, configura el token en **Ajustes → Publicación**. En la reunión terminada, abre **Revisar y entregar → Preparar entrega → Publicar en servidor privado**. La credencial de lectura del servidor permite abrir la reunión y el resto del archivo. [Despliegue y restauración](self-hosted.md).

**Responder ⌘↩** propone qué podrías decir en la Meet. Si pides una alternativa técnica, desarrolla la idea con argumentos y una forma de comprobarla. Si quieres formular una pregunta a los participantes, pídela en Asistencia. Las afirmaciones sobre lo hablado o sobre el proyecto llevan sus citas.

**Auto-Answer** separa la cláusula interrogativa cuando está claramente delimitada y conserva la intervención completa para contextualizarla. Una pregunta válida queda en **Asistencia** con **Sin respuesta** si el proveedor termina sin una respuesta respaldada. Un reintento manual puede incorporar hasta dos intervenciones confirmadas de los siguientes 30 segundos, además del contexto anterior.

En Gemini Flash y Gemini Live, Auto-Answer puede descontar el silencio que ya observó tras una pregunta directa y completa. Mantiene al menos 220 ms de margen para corregir y espera el intervalo completo si falta una lectura reciente. Parakeet puede empezar a calcular la transcripción localmente durante la pausa y descarta ese resultado si la persona sigue hablando.

En preguntas breves sobre datos, el modelo predeterminado de Flash puede seleccionar pasajes. WhisperBuddy muestra el texto original, la cita y el estado de revisión. La pregunta no puede usarse como fuente de su propia respuesta. Live puede limitar el audio autorizado a la pregunta con un pequeño margen previo y mantener la evidencia anterior en texto. Las recomendaciones y explicaciones detalladas conservan su formato habitual.

Ambas pistas aprovechan grafías técnicas de los últimos turnos de esa reunión en español, inglés o ambos idiomas. Por ejemplo, un `OpenTelemetry` anterior puede recuperar la grafía de `open telemetry` al confirmar la intervención. **Revisar → Texto original** muestra lo que reconoció el motor antes de aplicar el contexto.

Antes de entrar, elige **Ajustes → Audio → Probar audio durante 10 s**. Habla y reproduce un sonido en la fuente remota. Cada pista indica si hay sonido, si el nivel es bajo o si dejó de recibir datos. Puedes detener la prueba cuando quieras. Se ejecuta en el Mac, sin guardar pistas, crear una reunión ni llamar a un proveedor.

Si un auricular se desconecta, vuelve a conectarlo y pulsa **Ajustes → Audio → Reconectar audio**. También puedes elegir otro micrófono y mantener el auricular como salida. La otra pista continúa y el historial marca el intervalo en el que faltó audio.

Con auriculares Bluetooth puedes elegir **MacBook Pro Microphone** como entrada tanto en Meet como en WhisperBuddy y dejar el auricular como salida. Así el micrófono del auricular queda libre y macOS puede mantener su modo de escucha de mayor calidad. [Modos de audio Bluetooth, Apple](https://support.apple.com/es-es/102217)

Sin auriculares, el micrófono oye a los demás participantes. WhisperBuddy descarta la intervención del micrófono que repite, mientras se dice, al menos el 70 % de las palabras de la pista remota, en el mismo orden. Las respuestas cortas de tres palabras o menos se conservan siempre, y también lo que repites después de que el otro termine. Si el motor local de una pista se detiene, la app lo reinicia a los 2, 10 y 30 s y marca el intervalo perdido como hueco. Si sigue fallando, pausa y reanuda la captura.

**Ajustes → Ventana e idioma → Ocultar al compartir pantalla** viene activado. Puedes cambiarlo durante la captura, incluso desde la ventana flotante. La app guarda tu elección para el próximo inicio. Desactívalo cuando quieras mostrar la ventana en una captura o al presentar el monitor. [Comportamiento y comprobaciones de pantalla compartida](screen-sharing.md).

## Guardar la clave de Gemini

1. Crea una clave en tu propio proyecto de [Google AI Studio](https://aistudio.google.com/apikey). El proyecto define el acceso a los modelos, la cuota y la facturación. [Guía de claves de Gemini](https://ai.google.dev/gemini-api/docs/api-key).
2. En **Ajustes → Asistencia → Configurar proveedor**, selecciona **Gemini Flash · texto**. Pega la clave en **Clave de Gemini** y pulsa **Guardar**. También puedes seleccionar **Activar almacenamiento local cifrado** al introducirla. Los puntos en el campo indican que ya hay una clave guardada.
3. Abre una reunión de prueba y usa **Responder** o escribe una consulta en Asistencia. Si tu proyecto no ofrece el modelo por defecto, elige en **Modelo de respuestas** uno de los modelos compatibles habilitados en tu proyecto. Para usar **Gemini Live · audio**, selecciona ese proveedor y activa el permiso de audio de la reunión.

Puedes seguir usando el Llavero de macOS o elegir **Activar almacenamiento local cifrado**. Define y confirma una contraseña local. Si ya hay una clave en el Llavero, marca **Copiar clave del Llavero** para reutilizarla. macOS puede pedir permiso durante esa copia. El almacén usa Argon2id y XChaCha20-Poly1305 y guarda el archivo en la carpeta de datos de WhisperBuddy.

Cuando abras de nuevo la app, usa **Desbloquear clave** en Ajustes una vez. Todas las consultas de esa ejecución usan la clave desbloqueada. Puedes volver a bloquearla desde Ajustes. Conserva la contraseña aparte de la copia de datos. Para recuperar un archivo cifrado en otro Mac, necesitas esa contraseña.

## Trabajar con las citas

La biblioteca vacía incluye un ejemplo sin conexión. Pulsa **03:13** y **23:00** para comparar el acuerdo con la propuesta. Con reuniones guardadas puedes elegir **Acuerdos confirmados** o **Todas las citas** y filtrar por serie. La búsqueda se hace en el Mac. Cada coincidencia abre su intervención original.

Durante la llamada, el marcador junto al minuto envía una intervención a **Por revisar**. **Guardar para el cierre** conserva una sugerencia del asistente como material de consulta. Ninguna de las dos acciones confirma un acuerdo.

Al terminar, usa **Revisar y entregar → Asuntos**. Para cambiar el texto o el hablante sin aprobar la clasificación, pulsa **Guardar corrección**. Asigna el mismo asunto a las intervenciones relacionadas. Para pasar un acuerdo o requisito a desarrollo, marca su inclusión en tickets y pulsa **Confirmar clasificación**. Las revisiones antiguas y las inferencias requieren confirmación explícita. Si hay varias afirmaciones en un turno, selecciona qué se confirmó y comprueba el resumen de ese turno. El acta conserva el resto como contexto.

**Preparar entrega** funciona sin generar un resumen. Permite copiar un ticket individual con las citas o guardar los cuatro documentos. Al corregir un dato, vuelve a revisar las respuestas y los borradores señalados. Un documento ya guardado fuera de la app conserva su versión anterior. Para una entrevista, consulta las preguntas y los fragmentos de tus respuestas en **Entrevista** y en el brief.

## Revisar y guardar el resumen

1. En una reunión terminada, abre **Revisar y entregar → Resumen** y elige cómo procesar toda la transcripción confirmada, desde el primer turno hasta el último. **Local · sin modelo** extrae los puntos tratados en el Mac. **Ollama local** y **Gemini Flash · texto** sintetizan el texto por bloques con el modelo configurado en Ajustes. Cada vez que uses Gemini, marca **Enviar toda la transcripción a Gemini para este resumen**. El resumen usa las intervenciones de la reunión seleccionada.
2. Pulsa **Generar borrador**. Revisa los acuerdos, acciones y propuestas en secciones separadas. Pulsa un minuto citado para volver a la intervención. Usa **Editar** para corregir nombres, cifras o redacción. WhisperBuddy conserva el borrador al salir de la revisión y al guardar un archivo. **Regenerar** permite sustituirlo por una versión basada en la transcripción actual.

   Con **Ollama local** o **Gemini Flash**, el borrador cruza los temas y las rectificaciones de toda la reunión. Los acuerdos, acciones y propuestas sugeridos aparecen como «por revisar» en el borrador. Las intervenciones conservan su texto y revisión. Un responsable o una fecha se incluye cuando consta en la cita. Si falla el modelo, el borrador indica dónde se usaron extractos como respaldo. **Cancelar resumen** detiene la generación en curso.
3. Abre **Exportar** y elige **Guardar PDF**, **Guardar Markdown** o **Guardar nota en carpeta**. Con esta última opción, la app crea una nota Markdown fechada con el identificador de la reunión en la carpeta que elijas, incluido un vault de Obsidian. Si guardas allí una versión distinta, se crea una revisión con otro nombre.

[Pruebas del resumen](validation.md#interfaz-con-datos-ficticios).

## Reutilizar o borrar una reunión

En **Preparar otra sesión**, selecciona los **Pendientes de la serie** que quieras ver durante la llamada. Son enlaces locales al texto vigente. No se copian al contexto escrito ni se autorizan para Gemini. El botón **Pendientes** de la transcripción permite resolver o reabrir recordatorios. Resolver uno lo retira de futuras preparaciones sin cambiar el acta. Al borrar la reunión de origen se eliminan sus enlaces.

En la fila de una sesión, pulsa el icono **Preparar otra sesión**. El formulario recupera el título, la descripción, el perfil, el idioma y los archivos del perfil que usó esa sesión. Revisa los PDF y las fuentes de la sesión. Las copias de PDF necesitan una autorización nueva para Gemini. La nueva sesión aparece agrupada con las demás de esa preparación.

Activa **Usar la conversación anterior como contexto** si quieres hacer seguimiento. El asistente recupera extractos de la sesión de origen y muestra su nombre, minuto y hablante disponible en la cita. Para incluir esos extractos en consultas remotas, activa **Permitir el envío a la nube** para la conversación anterior. En una entrevista con Gemini Flash, la app te pregunta al prepararla si Gemini puede leer tus notas antes de empezar. Si eliges **Sí, enteras**, Gemini recibe completas esa conversación y las carpetas de notas autorizadas de hasta 40 archivos, aparta lo que es solo para ti antes de la primera pregunta y las tiene en cuenta en cada respuesta. Con **No, solo extractos** recibe lo relacionado con cada pregunta. Puedes cambiarlo después en **Leer las notas antes de empezar**, dentro de las opciones de asistencia. En **Modelo que lee las notas** eliges quién hace esa lectura, aparte del modelo de respuestas. [Lo que no se va a contar](interface.md). Las intervenciones nuevas quedan en una transcripción propia.

**Borrar la sesión** pide confirmación y retira la transcripción, sus adjuntos y su audio guardado. Si reutilizaste esa preparación, la sesión nueva conserva sus datos y sus PDF copiados y deja de recuperar la conversación borrada. Los originales de las fuentes locales y los Markdown exportados se gestionan en sus ubicaciones respectivas.

## Proveedores

En **Ajustes → Asistencia**, elige **Proveedor por defecto**. Usa **Configurar proveedor** para editar el modelo de cada proveedor por separado. También puedes pulsar **Usar proveedor y modelo en nuevas reuniones** durante la preparación. Cada sesión recuerda los cambios de modelo al alternar entre proveedores. Si Gemini no está disponible, la app avisa y conserva tu elección. La clave aparece al elegir un proveedor de Gemini. En una reunión puedes cambiar el proveedor desde el panel de asistencia. **Longitud de las respuestas** se guarda para las siguientes consultas escritas, **Responder ⌘↩** y Auto-Answer. Elige **Detallada** para desarrollar la implementación, sus riesgos y las comprobaciones de una propuesta técnica.

Al responder desde una intervención, el asistente prioriza ese tema y hasta cuatro turnos previos de los últimos 40 segundos. Si la intervención trae un tema explícito, solo adjunta notas y código con una coincidencia temática. Para seguimientos como «¿Y cómo lo haríamos?», usa los turnos cercanos para orientar la búsqueda. En **Estándar**, la propuesta técnica empieza con algo que puedes decir en la llamada y desarrolla el mecanismo, cuándo conviene la alternativa y cómo comprobarla.

| Proveedor | Configuración | Datos que recibe |
| --- | --- | --- |
| Ollama | Ejecuta `ollama serve` en `127.0.0.1:11434` y descarga el modelo validado con `ollama pull gemma3:4b`. Puedes editar el identificador en Ajustes. Al iniciar la captura, WhisperBuddy carga el modelo y lo mantiene cargado 30 minutos. | Pregunta y evidencia recuperada, en el Mac. |
| Gemini Flash | Guarda la clave en **Ajustes** y selecciona **Gemini Flash · texto**. El modelo por defecto es `gemini-3.5-flash-lite`. Puedes elegir `gemini-3.8-flash` en el mismo campo. | Pregunta, brief y extractos autorizados, incluidos los que no aparezcan citados en la respuesta. De las fuentes con **Archivos completos**, también archivos enteros. En Entrevista, los PDF autorizados van enteros si no son muy largos: una vez al abrir la sesión, para separar lo que tus notas se reservan, y con cada pregunta. |
| Gemini Live | Usa la misma clave, selecciona **Gemini Live · audio** y activa el envío explícito en la reunión. El modelo por defecto es `gemini-3.8-live`. | Contexto de texto. Durante la captura, las consultas automáticas y las preguntas libres pueden incluir hasta 12 s de audio reciente. Una nueva consulta abre una sesión nueva a partir del registro local. |
| Simulador | Selecciónalo para comprobar el recorrido de fuentes sin credenciales. | Ningún dato sale del Mac. |

En Gemini Flash, pregunta por el resultado de una función para obtener la condición y el cálculo que lo explican. Si pides una solución, el asistente puede proponer un cambio que aún no existe en el repositorio. Pide una prueba con el resultado esperado y comprueba las citas que describen el sistema actual. En una pregunta como «Dos procesos intentan reservar el último asiento. ¿Cómo lo resolverías?», Auto conserva el problema del mismo turno para orientar la búsqueda.

En esas consultas técnicas con `gemini-3.5-flash-lite`, la longitud estándar manual usa un [nivel de razonamiento](https://aistudio.google.com/docs/thinking) medio y un máximo de 4.096 tokens. La respuesta completa tarda unos segundos más que en Breve. Cuando la pregunta es independiente, sin contexto inicial ni turno seleccionado, y las únicas fuentes son código de Git y notas opcionales autorizadas, la respuesta estándar aparece completa después de comprobar las referencias de cada tipo. Pide el resultado para una entrada concreta y abre las citas del código y de la nota para contrastar la implementación y el acuerdo. Detallada usa el nivel alto y 4.608 tokens. Breve y Auto usan el nivel bajo. El límite incluye el razonamiento y la respuesta. Con `gemini-3.8-flash`, las consultas manuales con código mantienen el nivel bajo y los límites de 2.048 y 2.560 tokens para estándar y detallada. La selección de citas para datos concretos y Gemini Live conservan su configuración.

**Gemini Live** requiere autorización en cada reunión. Solo puede usar audio capturado después de conceder el permiso. Al pausar, terminar, cambiar de fuente de audio, proveedor o modelo de respuesta, o retirar el permiso, WhisperBuddy vacía el búfer y cancela los envíos de audio pendientes. Las consultas escritas durante una pausa o al volver al historial usan únicamente texto. Los WAV guardados en el Mac quedan fuera de las consultas.

Al completarse una consulta a Gemini Live, el registro local `providers.jsonl` incluye `liveAudioSent.frames` y `liveAudioSent.pcmBytes`. Cuentan las tramas de audio que el cliente escribió en el WebSocket y sus bytes PCM antes de codificarlos. Una consulta de solo texto muestra cero en ambos campos. Los tokens de audio que comunica el servicio usan su propia contabilidad.

Live recorta el silencio digital de los extremos del audio. Conserva las pausas internas y las muestras de bajo volumen. Si toda la ventana está en silencio digital, solo envía texto. Con el modelo predeterminado de Live, WhisperBuddy muestra la transcripción completa al terminar la generación. El recuento final de tokens del proveedor puede llegar después. Los tiempos locales quedan en `liveTiming`.

Selecciona una intervención y pulsa **Contrastar** para comprobarla con las notas y el código autorizados. **Fuentes sin citar** indica qué grupos recibió el asistente y dejó sin cita en la respuesta. Si el texto de todas las citas está disponible, el aviso «Comprueba el plazo» señala duraciones que no aparecen con esa cantidad y unidad en los fragmentos. Reconoce horas, días, semanas y meses en español e inglés. La coincidencia de una duración no acredita por sí sola un acuerdo. Abre cada referencia para comprobar que respalda la afirmación. Si el resultado es demasiado general, añade a tu pregunta el encabezado, el archivo o el nombre de la función. Una prueba o un requisito pueden describir un comportamiento distinto del que implementa el código actual.

La captura local y SQLite siguen funcionando durante un corte de red. Si una consulta falla, repítela al recuperar el proveedor o cambia a otro. El modo local usa un cliente sin proxy y conecta Ollama a la interfaz de loopback. El envío a Gemini, la descarga de modelos y la publicación privada se disparan desde sus controles.

[Gemini 3.5 Flash-Lite](https://aistudio.google.com/docs/models/gemini-3.5-flash-lite) · [Gemini 3.8 Flash](https://aistudio.google.com/docs/models/gemini-3.8-flash) · [Gemini 3.8 Live](https://aistudio.google.com/docs/models/gemini-3.8-live).

El asistente busca en toda la reunión por palabras y por significado, y añade intervenciones recientes y estados revisados. Puedes preguntar en español sobre una reunión en inglés, o al revés. La comparación se hace en el Mac. Se puede abrir cada cita desde la respuesta. Verifica la cita antes de usar una cifra, un nombre o una negación como evidencia. La clasificación automática marca expresiones claras y admite correcciones desde el historial.

Al reabrir una reunión, **Asistencia** muestra sus respuestas guardadas y permite volver a abrir las citas que siguen autorizadas. La petición manual y **Responder ⌘↩** están disponibles aunque Auto-Answer descarte una intervención. Auto-Answer comprueba si la pregunta está dirigida antes de llamar al proveedor.

## Adjuntar PDF y capturas

En **Fuentes y adjuntos**, **PDF para la reunión** permite consultar el documento en una sesión. **PDF para el perfil** lo añade a esta sesión y lo guarda para las nuevas del mismo perfil. Al prepararlas no se incluye solo: marca **Incluir en la sesión** si lo quieres usar. Elige por separado qué PDF pueden aportar extractos a Gemini. El permiso se guarda para esta sesión. Los PDF de versiones anteriores empiezan como locales.

En Entrevista, separa CV, oferta y guía de práctica. Puedes escribir en tus notas lo que quieres decir y lo que es solo para ti, como tu mínimo o una duda: el asistente intenta no contarlo en las respuestas para quien entrevista y te lo da si preguntas tú. Es una ayuda, no una garantía. Revisa cada respuesta antes de decirla y no autorices un PDF que Gemini no deba leer. Si un PDF antiguo perdió texto escaneado, vuelve a importar el original. [Recuperación de PDF en entrevistas](pdf-retrieval.md).

Durante la llamada, pulsa **Captura** o `⌘⇧↩`. Revisa la imagen y pulsa **Adjuntar a esta reunión**. Puedes mantener varias capturas o elegir cuál reemplazar. **Ver captura adjunta** muestra el minuto y el texto reconocido. Autoriza los extractos a Gemini por imagen. El PNG se queda en el Mac. Cada reemplazo necesita su propio permiso. [Detalles y pruebas](integrations.md).

## Usar notas y código durante la reunión

1. En **Preparar reunión → Fuentes locales**, añade un archivo `.md`, una carpeta de notas Markdown o la raíz de un repo Git. Si una nota tiene una propiedad `ruta` que señala un repo local, **Autorizar repositorio** permite añadirlo por separado.
2. Deja **Solo esta reunión** para limitar el permiso a esa sesión o elige **Guardar en el perfil** para reutilizar la fuente. Se incluye en la sesión en la que la añades. Las demás sesiones que ya existen no cambian: para usarla en una de ellas, añádela también desde allí. En las reuniones nuevas aparece sin marcar: activa **Incluir en esta sesión** en las que necesites. Cada fuente se indexa en segundo plano.
3. Usa el buscador de la transcripción, una pregunta al asistente o **Responder ⌘↩**. Una cita Markdown muestra el pasaje con su encabezado o bloque. Una cita de Git muestra el archivo, las líneas y el commit o la indicación **Cambios locales**. **Abrir archivo original** abre la nota en tu editor de texto o, si pertenece a un vault reconocido, intenta saltar al pasaje en Obsidian.
4. En **Asistencia**, **Fuentes y adjuntos** suma los PDF, las capturas adjuntas y las fuentes locales de la reunión y su perfil. El resumen de fuentes indica cuántas están enlazadas y cuántas puede usar el proveedor seleccionado. Abre **Fuentes locales** para consultar su estado, añadir, reindexar o retirar una fuente durante la reunión o desde el historial. **Permitir el envío a la nube** autoriza extractos de esa fuente en consultas remotas. Un archivo corto puede ir entero. Al activarlo aparece **Archivos completos**, un permiso aparte: Gemini Flash puede recibir archivos enteros de la fuente en cada pregunta, aunque no los menciones. Si todo lo autorizado cabe en unos 150.000 caracteres, va todo. Si no, van los archivos encontrados y los relacionados con ellos. En Entrevista, las notas no se envían por esta vía, aunque también estén en un repositorio vinculado. Los dos permisos están desactivados al añadir una fuente. Si ya permitías el envío a la nube de alguna fuente antes de la 0.1.80, la app te pregunta al abrirse cuáles pueden enviar archivos completos. Las que no marques siguen como hasta entonces. **Decidir más tarde** no cambia nada y la pregunta vuelve en el siguiente arranque. El permiso de audio de Live se configura aparte.

Al pulsar **Preparar otra sesión**, los permisos de nube de las fuentes copiadas empiezan desactivados. **Aplicar permisos de la sesión anterior** recupera los que aprobaste para esa reunión. Puedes revisar cada fuente antes de crear la nueva. Cambiar una fuente de alcance vuelve a dejar su permiso apagado.

El buscador de fuentes admite consultas en inglés sobre notas en español y consultas en español sobre código y notas en inglés. La cita conserva el texto original y el asistente responde en el idioma de la pregunta.

Si un repositorio autorizado tiene `graphify-out/graph.json`, WhisperBuddy lo carga en segundo plano. Puedes preguntar por nombre de función, archivo, llamadores o impacto. El grafo ayuda a localizar código relacionado y las citas muestran el código actual. Si el grafo corresponde a otro commit o hay cambios rastreados pendientes, WhisperBuddy sigue buscando por texto. [Funcionamiento de Graphify](local-context-design.md#graphify-y-comprobación-de-citas).

Los extractos de notas y código permanecen en este Mac con Ollama. La publicación privada conserva los cuatro Markdown de la reunión. El índice local se guarda aparte en `local-context.sqlite3` y contiene extractos y las autorizaciones de reunión y perfil. Protege sus copias igual que el historial. Para retirar una fuente, usa el botón de su fila antes de mover el archivo o la carpeta. [Diseño y límites](local-context-design.md) · [Pruebas de fuentes](validation.md#fuentes-y-permisos).

## Datos y copia del Mac

El historial está en `~/Library/Application Support/com.orlandohurtado.whisperbuddy/meetings.sqlite3` e incluye las respuestas y las referencias de sus citas. En la misma carpeta se guardan los modelos, los adjuntos confirmados y los registros de métricas del proveedor. La retención WAV es opcional. Con **Guardar pistas WAV**, cada tramo entre pausas tiene un archivo por pista en `recordings/<id-de-reunión>/`. La app conserva el texto de los PDF por página.

Al pausar o terminar, abre una intervención y pulsa **Escuchar cita** para oír hasta 20 segundos de ese turno con un segundo de contexto a cada lado, si está disponible. Cada WAV nuevo tiene un índice local de tiempos (`.timing.json`) para distinguir los cambios de dispositivo y las interrupciones. En grabaciones antiguas la posición es aproximada.

Para conservar la transcripción y eliminar las pistas y sus índices, usa **Ajustes → Audio → Borrar solo el audio** y confirma. Si lo haces durante una pausa y quieres dejar de grabar al reanudar, desmarca también **Conservar audio en este Mac (WAV)**.

Para hacer una copia en reposo, cierra WhisperBuddy y copia la carpeta de Application Support a un destino protegido. Al restaurar, cierra la app, aparta la carpeta vigente y copia la copia en su lugar. Abre la app y comprueba que aparecen las reuniones y que una cita abre su intervención. Conserva la carpeta anterior hasta verificar la copia. Reconfigura las credenciales del Llavero en el Mac de destino o desbloquea el archivo de Gemini con su contraseña local.

## Construir y verificar

Requiere Xcode y sus herramientas de línea de comandos, Rust estable, Node 24 y CMake. Ninja acelera la compilación. Las dependencias de npm y Cargo están fijadas en sus archivos de bloqueo.

```sh
brew install cmake ninja
npm ci
./build-mac.sh --bundles app,dmg
```

El paquete ad hoc queda en `src-tauri/target/release/bundle/`. Para desarrollo, usa `source scripts/macos-env.sh` y `npm run tauri -- dev`. El empaquetador verifica la suma de ONNX Runtime antes de incluirlo. El paquete conserva la licencia MIT de NexQ y los avisos de ONNX Runtime. Parakeet Ultra y Whisper Turbo se descargan aparte bajo las licencias de sus distribuidores. [Procedencia de los modelos](provenance.md) · [Whisper.cpp](https://github.com/ggml-org/whisper.cpp/blob/master/LICENSE) · [ONNX Runtime 1.24.2](https://pypi.org/project/onnxruntime/1.24.2/).

### Conservar los permisos al actualizar

La entrega local conserva el identificador y el certificado de WhisperBuddy. Con esa firma, el Llavero también comprueba la huella del proceso que lee la clave. En modo Llavero, el auxiliar de credenciales conserva sus bytes firmados entre actualizaciones. Si **Ajustes → Asistencia** muestra **Autorizar acceso** al migrar la clave existente, usa esa acción una vez. WhisperBuddy reutiliza la clave cifrada del Llavero con el auxiliar en las siguientes sesiones y actualizaciones. macOS gestiona por separado el micrófono y el audio del sistema. [Preparar futuras entregas](DEVELOPMENT.md#empaquetar-para-apple-silicon) · [Llaveros de macOS](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains)

Al actualizar una versión con firma ad hoc, macOS puede pedir de nuevo los permisos de micrófono, audio del sistema, Calendario o Llavero. Verifica el paquete antes de conceder los permisos que uses. Prueba la actualización con una pregunta ficticia. [Cómo compilar y verificar tu copia](DEVELOPMENT.md#empaquetar-para-apple-silicon).

[Validación ejecutada](validation.md) · [Llamada de referencia](call-fixture.md)

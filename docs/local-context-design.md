# Contexto local de Markdown y Git

[English](local-context-design.en.md)

Desde **Fuentes locales**, WhisperBuddy indexa archivos y carpetas Markdown y repositorios Git. Cada cita apunta al apartado de una nota o a un intervalo de líneas del código.

## Permisos

Vincula una ruta a una reunión o a un perfil. Cada vinculación tiene un permiso para enviar extractos a los proveedores en la nube y otro, aparte, para enviar archivos completos. El índice y los permisos residen en el Mac. Para Ollama, el asistente puede usar cualquier vínculo vigente de la reunión. Para Gemini, filtra antes de buscar y comprueba el permiso otra vez antes de enviar el contexto. Al revocar un vínculo o editar la fuente, se actualiza la disponibilidad de las citas.

La ventana **Fuentes locales** muestra el estado del índice y permite actualizarlo. Puedes elegir cualquier carpeta de archivos `.md`, incluido un vault de Obsidian, y cualquier repositorio que ya tengas clonado. [Guía de uso](whisperbuddy.md#usar-notas-y-código-durante-la-reunión).

## Qué se recupera

En la 0.1.50, `semantic.rs` complementa FTS5 con una representación dispersa de operaciones en español e inglés. El cálculo es local y no se envía el índice a un servicio de vectores. Una consulta manual estándar de Flash dispone de hasta ocho fuentes en total, compartidas con la reunión. Si queda espacio, pueden entrar fragmentos breves de una función auxiliar o un acuerdo relacionado. Las preguntas sobre una intervención mantienen un máximo de tres extractos locales. Cada fragmento conserva su permiso, revisión y rango de líneas. La búsqueda aún puede omitir una función o un acuerdo. [Límites observados](validacion-mac-0.1.50.md).

| Fuente | Unidad | Cita |
| --- | --- | --- |
| Transcripción | Intervención guardada y turnos cercanos | Minuto y hablante disponible |
| PDF | Página extraída con PDFKit u OCR de Vision | Página física |
| Markdown | Nota dividida por encabezados, con enlaces y alias | Nota y apartado |
| Git | Fragmento de código o documentación, con ruta y símbolos cuando están disponibles | Archivo, intervalo de líneas y revisión |

SQLite FTS5 busca pasajes por términos y familias bilingües. Al responder desde un turno, ese turno conserva la primera cita y aporta el tema de búsqueda. Un índice pequeño por tipo se puede consultar en memoria. Git prueba términos exactos antes de ampliar con prefijos. Notas y código comparten un plazo de 400 ms. Si vence, el asistente conserva los pasajes ya comprobados. **Detalles** muestra el contexto enviado por tipo y las citas abren el fragmento recuperado. Flash recibe hasta 1.600 caracteres de texto por referencia. El rango de líneas puede abarcar más texto.

En 0.1.49 actualiza los repositorios antiguos para indexar las palabras de identificadores compuestos y la función que contiene cada declaración. En consultas descriptivas el índice considera hasta 128 candidatos por tipo de fuente. Para ordenarlos, valora los conceptos distintos, su proximidad y las declaraciones cercanas. Para las preguntas sobre comportamiento, reconoce filtros SQL y da más peso a una condición que completa lo descrito en el fragmento inmediatamente anterior del mismo archivo. Primero ordena los identificadores permitidos y sus puntuaciones. Solo carga el texto y los metadatos de los candidatos seleccionados. Las dos citas se mantienen separadas y se verifican por sus líneas originales. Puede devolver un tercer pasaje de un mismo archivo de implementación si coincide estrechamente con la pregunta. Las notas y los archivos de prueba mantienen el límite de dos pasajes. Solo los pasajes comprobados pueden llegar al proveedor. Una fuente pertinente puede quedar sin citar. **Contrastar** avisa si faltan citas de alguno de los grupos enviados. Comprueba en cada pasaje la condición que determina el comportamiento.

En **Aclarar** y **Contrastar**, la búsqueda usa el asunto de la intervención seleccionada. Si hay notas, código e historial de una reunión anterior, reserva sitio para un pasaje de cada tipo de fuente local disponible. Contrastar pide separar la intervención, el requisito documentado y la implementación. Comprueba la revisión y abre las citas antes de considerar resuelta una discrepancia. Una búsqueda que no devuelve código no demuestra que la función no exista.

Actualiza el índice de las fuentes antiguas para recuperar texto omitido. Las líneas que superan los 1.450 caracteres se dividen en pasajes con citas independientes que apuntan a la misma línea. Para averiguar quién llama a una función, incluye el nombre exacto y, si lo sabes, el archivo. Prueba con `¿Quién llama a retryInvoice en producción?`.

Las preguntas en español pueden usar términos de tipos y colecciones aunque los identificadores estén en inglés. La búsqueda valora que varios conceptos aparezcan en una misma operación o en llamadas asíncronas consecutivas. Calcula la frecuencia de los términos solo entre los candidatos permitidos. Si necesitas verificar una condición concreta, añade el nombre del módulo o la función y abre la línea citada. [Resultados con preguntas inéditas](validacion-mac-0.1.49.md).

En las preguntas sobre el comportamiento de una función, el buscador puede seguir una llamada hasta una declaración en el mismo repositorio. Usa como pistas hasta 12 nombres compuestos, comprueba hasta 32 definiciones y puede incorporar una a partir de la cuarta posición. Sigue exigiendo acceso a la fuente y el mismo contenido del archivo. Un nombre compartido por varias funciones no demuestra qué implementación se ejecutó.

Cuando el comentario y la declaración caben juntos en 42 líneas y 1.450 caracteres, la cita puede incluir las líneas originales que explican esa función. Omite la ampliación si detecta un ejemplo delimitado o un límite ambiguo. Las citas guardadas antes del cambio conservan sus rangos. La búsqueda funciona en el Mac, sin pedir otra traducción a un modelo. Los permisos de nube de cada fuente siguen determinando qué puede recibir Gemini.

En las búsquedas de reunión por tipo de fuente, un fragmento de código verificado puede ampliarse a una función corta, una función auxiliar contigua que invoca y las constantes cercanas que utiliza. El intervalo se mantiene en el mismo archivo y dentro de las 42 líneas y 1.450 caracteres. Esta ampliación se limita a declaraciones de nivel superior reconocibles en TypeScript, JavaScript y Rust. Si hay ambigüedad se conserva el pasaje original. La cita con sufijo `:routine1` vuelve a verificar el archivo al abrirse. Si cambió su revisión, la app señala el cambio. Las citas antiguas conservan sus rangos. Una descripción de un flujo puede usar esta ampliación cuando el grafo no aporta candidatos de ese repositorio. Al formular una pregunta manual a Flash con código, la app filtra la propuesta anterior según las referencias al tema, la longitud de la pregunta y los términos compartidos. Es una heurística. Las preguntas cortas pueden conservar una propuesta anterior aunque cambies de tema.

Una cita nueva puede incorporar hasta tres líneas de comentario en prosa inmediatamente anteriores a la función, por ejemplo, la unidad de un importe. Las citas antiguas conservan su intervalo. En un contraste de código y decisiones, una nota sobre una alternativa pendiente puede ocupar el lugar de un resultado de código secundario si comparte tema con la decisión y la implementación. La mezcla mantiene el máximo de cinco pasajes antes de seleccionar el contexto de la reunión.

Cuando varias funciones coinciden, el buscador distingue valores iniciales, condiciones, lecturas y cambios de estado. En Rust considera si el método puede modificar el receptor, si devuelve un valor y si el ejemplo ilustra la explicación. Puede subir una función del mismo archivo cuando la llama directamente el primer resultado y ambas puntuaciones son próximas. La búsqueda solo ordena fragmentos autorizados.

Cuando una declaración local corta una rama de código, una cita `:body1` puede completar el cuerpo de la función en el mismo archivo. La función debe tener un cierre inequívoco y respetar los límites de 42 líneas y 1.450 caracteres. Las citas guardadas con otro formato conservan sus rangos. Una cita `:file1` contiene el archivo entero si no pasa de 60 líneas y 1.450 caracteres, y se vuelve a verificar al abrirse. La instrucción de diseño pide exponer el comportamiento actual, el cambio y una prueba con resultado observable. Para reintentos, pide separar una operación pendiente de una completada.

Gemini Flash recibe las referencias numeradas como datos y la pregunta en una parte final independiente. Para describir código, la instrucción pide seguir las ramas, los límites y las unidades. Para proponer una solución, pide identificar el comportamiento observado con citas, recomendar un mecanismo y ponerlo a prueba. El registro local conserva la ruta de respuesta, el tamaño de las instrucciones, el nivel solicitado, el límite de salida y si se usó un intercambio anterior. Estos campos no incluyen preguntas, fragmentos ni rutas del Mac.

Las notas de un mismo archivo, o de la misma carpeta si comparten al menos tres términos con la nota principal, se conservan aunque estén en otro idioma. También se conservan los archivos que declaran lo que usa el código elegido y las tablas de casos que llevan su nombre.

## Preguntas de código en Gemini 3.5 Flash Lite

En una pregunta escrita independiente de longitud Estándar con código y, en su caso, notas Markdown, se recuperan hasta ocho fragmentos. El Mac prioriza símbolos nombrados, operaciones equivalentes en español e inglés, partes de la misma función y dependencias directas. Una nota relacionada, una posible política y un borrador son pistas distintas. Si la pregunta pide un contraste, se mantienen candidatos inciertos para no perder excepciones.

En **Detalles** puedes ver los archivos consultados en una respuesta nueva y distinguir los citados. **Priorizar** adelanta un archivo si vuelve a aparecer en la búsqueda. **Excluir** aparta sus fragmentos para la siguiente pregunta escrita. La selección de hasta ocho archivos se consume al enviar y la pregunta se trata por separado de la propuesta anterior. Los nombres de los archivos consultados sin cita no se guardan en la respuesta. Los permisos permanentes se gestionan en **Fuentes y adjuntos**.

La app pide a Gemini que separe lo que ejecuta el programa, los acuerdos aplicables, la información ausente y, si procede, el diseño, la medición o la prueba solicitada. Desde la 0.1.55, el Mac divide cada extracto en hasta cuatro pasajes contiguos. El modelo elige para cada afirmación identificadores de pasajes disponibles en esa petición. Solo puede seleccionar código para el comportamiento y notas para los acuerdos. La app relaciona cada identificador con el texto original sin pedirle al modelo que lo transcriba o lo traduzca. En la respuesta agrupa las citas por extracto. Vuelve a verificar permisos y revisiones antes de mostrar el resultado. Una coincidencia de texto por sí sola no demuestra la conclusión. Revisa las citas antes de aplicar una propuesta.

Un evaluador local comprueba ecuaciones enteras explícitas y algunos ejemplos de funciones JavaScript y TypeScript con un parámetro numérico y una expresión de retorno. Omite operaciones ambiguas, números fuera del intervalo seguro y llamadas externas. Nunca ejecuta scripts del repositorio. La app registra el motivo de un rechazo mediante un código, sin guardar la respuesta rechazada en el historial.

En esta modalidad, un 429 detiene el envío. Un error transitorio admite un solo reintento si la espera y la estimación de respuesta caben en los cinco segundos desde el comienzo de la consulta. La respuesta en curso puede terminar más tarde. Comprueba el tiempo en **Detalles**.

## Graphify y comprobación de citas

En un repo que ya tenga un artefacto Graphify compatible, WhisperBuddy puede seguir relaciones para consultas de arquitectura. La fuente debe seguir en la revisión que describe el grafo. Cuando falta el grafo o está desactualizado, la búsqueda sigue con FTS5. La cita se verifica contra el archivo actual antes de incorporar el pasaje.

El vocabulario de un proyecto puede ayudar con su grafía en Whisper Turbo cuando la sesión fija el idioma. La sugerencia de vocabulario se genera en segundo plano desde fuentes vigentes y se aplica al confirmar una intervención de voz. [Arquitectura y persistencia](ARCHITECTURE.md) · [Ensayo de fuentes ficticias](validation.md#fuentes-y-permisos).

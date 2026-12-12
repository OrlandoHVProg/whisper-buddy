# Cambios de WhisperBuddy

## 0.1.48

Ajustes organiza las preferencias en cinco secciones con navegación por teclado. Al abrir una sesión se añade **Esta reunión**, con los modelos, los dispositivos y los permisos de Gemini. El flotante reparte el espacio por igual entre la transcripción y la respuesta.

La biblioteca muestra el origen de cada cita. La preparación agrupa los perfiles. Cuando la transcripción sin signos repite una acción que se acaba de prohibir, se ofrece revisarla antes de enviar una consulta.

La biblioteca permite buscar decisiones confirmadas, abrir citas y recuperar pendientes por serie. La preparación rápida distingue el modelo de transcripción del proveedor de respuestas. Gemini y Ollama guardan sus modelos por separado.

Antes de empezar puedes probar las dos fuentes durante diez segundos en Ajustes. La prueba distingue silencio y falta de señal sin guardar ni enviar audio. Las respuestas vuelven a comprobar los permisos antes de guardarse. Las citas de una consulta factual deben corresponder al asunto preguntado.

Los PDF anteriores quedan disponibles localmente. Antes de usarlos con Gemini, autoriza cada archivo en la sesión correspondiente. Las capturas se pueden conservar por separado. Gemini Live descarta el audio pendiente al pausar, terminar o retirar el permiso.

Al terminar, **Revisar y entregar** reúne los asuntos, el resumen y los documentos. Las correcciones de texto y los cambios de hablante quedan separados de la confirmación de acuerdos. Revisa las clasificaciones antiguas antes de incluirlas en tickets. La actualización migra las bases locales a los esquemas 13 y 3. Para volver a una versión anterior se necesita una copia previa de ambas bases. [Pruebas y límites](docs/validacion-mac-0.1.48.md).

Una objeción no se puede aprobar cambiando solo el resumen. Si una intervención mezcla un acuerdo y una negativa, elige la frase acordada antes de preparar el ticket. Corregir una cifra invalida la aprobación anterior.

## 0.1.47

Interfaz en español e inglés, con detección del idioma de macOS y un selector persistente en Ajustes. Cada reunión conserva su configuración de transcripción. La guía en inglés utiliza las etiquetas de la interfaz en ese idioma. [Validación](docs/validacion-mac-0.1.47.md).

## 0.1.46

Primera publicación con DMG para Apple Silicon, arranque desde una clonación limpia y configuración de proveedores con credenciales propias. Las fuentes aceptan archivos o carpetas Markdown y las citas abren su original. Puedes guardar resúmenes fechados en cualquier carpeta de notas, incluidos los vaults de Obsidian. El archivo autoalojado arranca como usuario sin privilegios al construirlo desde una copia con permisos restrictivos. [Validación](docs/validacion-mac-0.1.46.md).

## 0.1.45

Las intervenciones confirmadas muestran botones directos para sugerir una respuesta y editar la transcripción. En la barra flotante, Asistencia se abre con el icono de bombilla. [Validación](docs/validacion-mac-0.1.45.md).

## 0.1.44

El borrado de una sesión con miles de notas enlazadas limpia el índice en bloque y conserva las fuentes compartidas. El diálogo refleja el estado de la sesión si la limpieza queda pendiente. [Validación](docs/validacion-mac-0.1.44.md).

## 0.1.43

La vista previa de captura obtiene un fotograma de la ventana o pantalla elegida con el selector de macOS y detiene la captura. El permiso de la selección basta para generar la imagen. [Validación](docs/validacion-mac-0.1.43.md).

## 0.1.42

El resumen recupera acuerdos, requisitos y propuestas explícitos con sus citas cuando el borrador los omite. Los puntos recuperados quedan por revisar y se tienen en cuenta las sustituciones y las revisiones guardadas. [Validación](docs/validacion-mac-0.1.42.md).

## 0.1.41

Las consultas factuales de Ollama y las preguntas explícitas sobre acuerdos en Flash-Lite enlazan los extractos originales. Los seguimientos de inserciones concurrentes en PostgreSQL conservan la operación atómica cuando figura en las fuentes. El flotante restaura el tamaño y la posición al pasar entre pantallas de distinta escala. [Validación](docs/validacion-mac-0.1.41.md).

## 0.1.40

Guarda el proveedor y el motor de voz por reunión. Recupera la transcripción por pista sin cortar el WAV. Añade OCR con citas para las capturas, revisiones para entregables y borradores, y agrupación por ocurrencias de calendario. [Validación](docs/validacion-mac-0.1.40.md).

## 0.1.39

La biblioteca permite plegar las sesiones de cada reunión y recuerda el estado de cada grupo.

## 0.1.38

Retira la explicación repetida de Gemini Flash en las opciones de Asistencia.

## 0.1.37

Versión preparada para publicar el código de WhisperBuddy para Apple Silicon y el archivo autoalojado. La biblioteca agrupa sesiones de una misma preparación y muestra cuántas reuniones hay. Los entregables conservan su tamaño al cambiar de pestaña y Gemini admite un almacén local cifrado con contraseña. [Instalación](docs/DEVELOPMENT.md) · [Pruebas](docs/validation.md).

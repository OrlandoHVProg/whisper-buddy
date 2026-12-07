# Cambios de WhisperBuddy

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

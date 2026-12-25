# WhisperBuddy · Transcripción local de reuniones para macOS

<p align="center">
  <img src="docs/media/whisperbuddy-banner.webp" alt="WhisperBuddy de WhisperDev" width="100%">
</p>

**WhisperBuddy es el asistente de reuniones y entrevistas de código abierto de [WhisperDev](https://whisperdev.es/#whisperbuddy).** Transcribe en tu Mac el micrófono y el audio de la llamada por separado, en español e inglés. Durante la conversación puedes preguntar qué se acordó y abrir la cita para comprobar el minuto, la página de un PDF o la línea de código.

[**Descargar para Mac**](https://github.com/OrlandoHVProg/whisper-buddy/releases/latest) · [Novedades de la 0.1.80](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.80) · [Ver la demo en WhisperDev](https://whisperdev.es/#whisperbuddy) · [Primera reunión](#primera-reunión) · [English](README.en.md)

![Reunión ficticia con la transcripción bilingüe y una respuesta que cita el acuerdo de 30 días y la propuesta pendiente de 90 días](docs/media/whisperbuddy-live.webp)

## Actas, preparación de entrevistas y búsqueda de código

| Pregunta durante la llamada | Qué puedes comprobar |
| --- | --- |
| «¿Acordamos 30 días o 90?» | Vuelve al momento de la conversación y confirma la decisión para el acta y las tareas. |
| «¿Qué experiencia de mi CV cubre este requisito?» | Compara el currículum en inglés con una oferta en español. Abre las páginas citadas de los PDF, incluidos los escaneos con OCR. |
| «¿El código refleja lo que decidimos?» | Contrasta la transcripción con las notas de Obsidian o Markdown y la implementación del repositorio Git. La cita abre las líneas pertinentes. |

La transcripción se ejecuta en el Mac. Para las respuestas de IA puedes usar un modelo local con Ollama o configurar Gemini con tu propia clave. Tú eliges qué fuentes pueden enviar fragmentos a Gemini y cuáles, además, archivos enteros. Gemini Live requiere un permiso adicional para el audio. [Datos y permisos](docs/whisperbuddy.md#proveedores) · [Reproducir las pruebas de código](src-tauri/tests/fixtures/technical-qa/README.es.md)

## Qué cambia en la 0.1.80

Cada carpeta de notas o repositorio puede tener un permiso nuevo, **Archivos completos**. Con él, Gemini Flash lee archivos enteros además de extractos, y mejoran las respuestas sobre tu código y tus notas. Viene desactivado y la app te pregunta una vez por las fuentes que ya podían enviar extractos a Gemini.

Las preguntas sobre repositorios grandes también tienen en cuenta las notas relacionadas, y el índice de un repositorio se actualiza mucho antes tras un commit.

Antes de actualizar, cierra la app y guarda una [copia completa](docs/whisperbuddy.md#datos-y-copia-del-mac). Tus reuniones no cambian de formato. El índice de fuentes locales pasa al esquema 4 y la 0.1.79 ya no puede abrirlo.

[Informe técnico](docs/validacion-mac-0.1.80.md) · [Búsqueda en PDF](docs/validacion-mac-0.1.52.md) · [Historial de cambios](CHANGELOG.md)

## Instalar

Necesitas un **Mac con Apple Silicon y macOS 14.2 o posterior**. Abre el [DMG de la última versión](https://github.com/OrlandoHVProg/whisper-buddy/releases/latest) y arrastra **WhisperBuddy** a **Aplicaciones**. El DMG tiene firma ad hoc y está sin notarizar. Puedes instalarlo o compilar el código sin pagar una suscripción de desarrollador de Apple. Consulta cómo verificar su suma y abrirlo en macOS, o construye tu propia copia. [Instalación](docs/whisperbuddy.md#abrir-en-apple-silicon) · [Compilar desde una clonación limpia](docs/DEVELOPMENT.md#compilar-desde-una-clonación-limpia).

**¿Ya tienes WhisperBuddy?** Termina la captura antes de actualizar. [Guía de actualización](docs/whisperbuddy.md#actualizar-whisperbuddy)

- **Edición comunitaria desde la 0.1.50.** Al abrir la app, elige **Ver actualización** en la biblioteca y luego **Instalar y reiniciar**. La app verifica la firma del paquete. En **Ajustes → Actualizaciones** puedes buscar manualmente o desactivar la comprobación al inicio.
- **0.1.48 o anterior.** Haz una copia de los datos, cierra la app e instala el nuevo DMG una vez. Actualiza los repositorios vinculados para incorporar las nuevas pistas de búsqueda.
- **Escaneos antiguos.** Si de un PDF solo se recuperó el número de página, vuelve a adjuntar el original para que el OCR lea también el texto junto a los márgenes.

## Primera reunión

WhisperBuddy sigue el idioma preferido de macOS. Puedes elegir **Sistema**, **Español** o **English** en **Ajustes → Ventana e idioma → Idioma de la interfaz**. El idioma de transcripción se elige al preparar cada reunión.

1. Pulsa **Nueva reunión** y elige el idioma. Para una sesión bilingüe, descarga **Parakeet Ultra**. Para fijar español o inglés, elige **Whisper Turbo**. La descarga se hace una vez y la transcripción se ejecuta en el Mac.
2. Elige un proveedor de asistencia. Puedes empezar con **Simulador** para probar el flujo con respuestas de ejemplo o configurar tu proveedor en **Ajustes → Asistencia**. En **Proveedor por defecto** puedes dejar Gemini Flash, Gemini Live u Ollama. Cada sesión conserva su proveedor y su modelo. La captura local funciona sin clave.
3. Pulsa **Crear e iniciar captura**. Si vas a revisar las fuentes antes de grabar, elige **Crear reunión** y luego **Iniciar captura**. Concede acceso al micrófono y al audio del sistema cuando macOS lo solicite. Comprueba los dos indicadores de audio. Usa **Responder ⌘↩** para pedir una sugerencia o **Flotante** para seguir la llamada con los dos paneles a mano.
4. Abre **Revisar y entregar** al terminar. Confirma los acuerdos e indica cuáles pasan a tickets. **Preparar entrega** reúne transcripción, acta, tickets y brief. También puedes editar el resumen y guardarlo como PDF, Markdown o nota fechada.

| Si quieres… | Elige y configura |
| --- | --- |
| Respuestas en tu Mac | Abre [Ollama para macOS](https://docs.ollama.com/macos), ejecuta `ollama pull gemma3:4b` y elige **Ollama local**. |
| Respuestas de Gemini por texto | Crea una clave en [Google AI Studio](https://aistudio.google.com/apikey). En **Ajustes → Asistencia**, elige **Gemini Flash · texto**, pega tu propia clave y pulsa **Guardar**. |
| Usar audio reciente para una consulta | Elige **Gemini Live · audio** con tu clave y autoriza el envío de audio para esa reunión. |

[Guía paso a paso](docs/whisperbuddy.md#primera-reunión) · [Qué recibe cada proveedor](docs/whisperbuddy.md#proveedores) · [Almacenamiento cifrado de la clave](docs/whisperbuddy.md#guardar-la-clave-de-gemini).

## Durante y después de la llamada

- **Citas que puedes comprobar.** Busca a lo largo de toda la reunión. Vincula PDF con texto o escaneados, archivos o carpetas Markdown y repositorios Git. Cada fuente tiene su propio permiso de envío a la nube.
- **Un flotante con dos paneles iguales.** Lee la transcripción y la respuesta a la vez. Puedes plegar cada panel por separado y ajustar la opacidad del fondo.
- **Ajustes de la sesión.** En **Esta reunión** puedes comprobar el proveedor, los modelos, los dispositivos de audio y los permisos de Gemini. En **Asistencia** eliges los valores para futuras reuniones.
- **Historial para dar seguimiento.** Busca acuerdos confirmados por serie, abre la cita original y elige qué preguntas llevar a la próxima reunión.
- **Archivo con Docker Compose.** Publica los cuatro Markdown de las reuniones que elijas en tu propio servidor. El resto del historial vive en el Mac.

<details>
  <summary>Ver la preparación, los permisos y el flotante con datos de ejemplo</summary>
  <p><img src="docs/media/whisperbuddy-setup.webp" alt="Preparación ficticia con selección de idioma, motor local y proveedor" width="780"></p>
  <p><img src="docs/media/whisperbuddy-settings.png" alt="Permisos de Gemini Live con la captura en pausa y acceso a uno de dos PDF" width="760"></p>
  <p><img src="docs/media/whisperbuddy-floating.webp" alt="Barra flotante con el micrófono, el audio remoto y los paneles de transcripción y asistencia" width="780"></p>
</details>

## Documentación

| Quiero… | Leer |
| --- | --- |
| Usar el calendario, fuentes locales o capturas | [Guía de uso](docs/whisperbuddy.md) · [Integraciones](docs/integrations.md) |
| Configurar atajos o la privacidad de la ventana | [Controles y atajos](docs/interface.md) · [Compartir pantalla](docs/screen-sharing.md) |
| Montar el archivo privado | [Docker Compose, copia y restauración](docs/self-hosted.md) |
| Entender el código o contribuir | [Arquitectura](docs/ARCHITECTURE.md) · [Desarrollo](docs/DEVELOPMENT.md) · [Pruebas](docs/validation.md) · [Contribuir](CONTRIBUTING.md) |
| Informar de un problema | [Issues](https://github.com/OrlandoHVProg/whisper-buddy/issues) · [Privacidad y seguridad](SECURITY.md) |

## Sobre WhisperDev

[WhisperDev](https://whisperdev.es/) es el estudio independiente que desarrolla WhisperBuddy. Puedes [explorar la demo interactiva](https://whisperdev.es/#whisperbuddy) o [contribuir al proyecto](CONTRIBUTING.md). Si comunicas un fallo, usa datos ficticios.

## Licencia

WhisperBuddy usa la licencia MIT y parte de NexQ v2.37.0. El proyecto conserva los avisos originales y los de las dependencias y modelos. [Licencia MIT](LICENSE.es.md) · [Procedencia](docs/provenance.md) · [Avisos de terceros](docs/licenses/README.md).

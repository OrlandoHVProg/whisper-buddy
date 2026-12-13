<p align="center">
  <img src="docs/media/whisperbuddy-banner.webp" alt="WhisperBuddy" width="100%">
</p>

<p align="center"><strong>Asistente de reuniones para macOS. Interfaz y transcripción local en español e inglés.</strong></p>

<p align="center">
  <a href="https://github.com/OrlandoHVProg/whisper-buddy/releases/latest"><strong>Descargar para Mac</strong></a> ·
  <a href="#primera-reunión">Empezar</a> ·
  <a href="docs/DEVELOPMENT.md#compilar-desde-una-clonación-limpia">Compilar</a> ·
  <a href="https://whisperdev.es/">WhisperDev</a> ·
  <a href="README.en.md">English</a>
</p>

WhisperBuddy transcribe el micrófono y el audio de la llamada por separado. Mientras conversas, puedes preguntar qué se acordó o pedir una sugerencia para responder. Las citas te llevan al minuto de la reunión, a una página de PDF, a una nota Markdown o a una línea de un repo que hayas autorizado.

![Una reunión ficticia con transcripción bilingüe y una respuesta que cita el acuerdo de 30 días y la propuesta pendiente de 90 días](docs/media/whisperbuddy-live.webp)

*En esta reunión ficticia, la respuesta cita el acuerdo de 30 días y la propuesta pendiente de 90.*

[Candidata 0.1.50 y resultados](docs/validacion-mac-0.1.50.md) · [Reproducir las pruebas de código](src-tauri/tests/fixtures/technical-qa/README.es.md)

## Instalar

Necesitas un **Mac con Apple Silicon y macOS 14.2 o posterior**. Abre el [DMG de la última versión](https://github.com/OrlandoHVProg/whisper-buddy/releases/latest) y arrastra **WhisperBuddy** a **Aplicaciones**. El DMG tiene firma ad hoc y está sin notarizar. Puedes instalarlo o compilar el código sin pagar una suscripción de desarrollador de Apple. Consulta cómo verificar su suma y abrirlo en macOS, o construye tu propia copia. [Instalación](docs/whisperbuddy.md#abrir-en-apple-silicon) · [Compilar desde una clonación limpia](docs/DEVELOPMENT.md#compilar-desde-una-clonación-limpia).

Desde la 0.1.49, **Ajustes → Actualizaciones** permite comprobar la última versión de GitHub y desactivar el aviso de inicio. Si vienes de la 0.1.48 o anterior, instala una vez el nuevo DMG. [Cómo actualizar](docs/whisperbuddy.md#actualizar-whisperbuddy).

## Primera reunión

WhisperBuddy sigue el idioma preferido de macOS. Puedes elegir **Sistema**, **Español** o **English** en **Ajustes → Ventana e idioma → Idioma de la interfaz**. El idioma de transcripción se elige al preparar cada reunión.

1. Pulsa **Nueva reunión** y elige el idioma. Para una sesión bilingüe, descarga **Parakeet Ultra**. Para fijar español o inglés, elige **Whisper Turbo**. La descarga se hace una vez y la transcripción se ejecuta en el Mac.
2. Elige un proveedor de asistencia. Puedes empezar con **Simulador** para probar el flujo con respuestas de ejemplo o configurar tu proveedor en **Ajustes → Asistencia**. En **Predeterminado para nuevas reuniones** puedes dejar Gemini Flash, Gemini Live u Ollama. Cada sesión conserva su proveedor y su modelo. La captura local funciona sin clave.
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

## Licencia

WhisperBuddy usa la licencia MIT y parte de NexQ v2.37.0. El proyecto conserva los avisos originales y los de las dependencias y modelos. [Licencia MIT](LICENSE.es.md) · [Procedencia](docs/provenance.md) · [Avisos de terceros](docs/licenses/README.md) · [WhisperDev](https://whisperdev.es/).

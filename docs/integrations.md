# PDF, calendario y capturas en macOS

[English](integrations.en.md)

## Añadir un PDF

Abre una reunión o elige su perfil y selecciona un PDF desde la app. La reunión limita el acceso a ese encuentro. El perfil permite recuperarlo en las reuniones de ese perfil. En la preparación, desmarca **Incluir en esta sesión** para excluir un PDF del perfil de las búsquedas y consultas de esa reunión. Los demás encuentros conservan acceso.

Elige **Permitir extractos a Gemini en esta sesión** junto a cada PDF que Gemini pueda consultar. También puedes cambiar el permiso **Gemini** en **Fuentes y adjuntos**. Se guarda por PDF y sesión, incluso si el PDF pertenece a un perfil. Los PDF anteriores a la versión 0.1.48 y las copias nuevas empiezan como locales.

PDFKit extrae la capa de texto página por página. En páginas sin texto, Vision aplica OCR local con inglés y español. Los resultados conservan la numeración física de páginas desde 1. Una página en blanco puede quedar vacía. El PDF debe poder abrirse sin contraseña y tener como máximo 500 páginas y 50 MiB. El análisis funciona sin red. Ollama puede usar pasajes de los PDF incluidos en la sesión. Flash y Live solo reciben extractos autorizados.

## Elegir un evento

1. Pulsa **Elegir del calendario** en el historial o al preparar una reunión. Si todavía falta autorizar la lectura, el selector pide el permiso de macOS al abrirse.
2. Si el acceso ya se denegó, pulsa **Abrir Ajustes de Calendarios** y permite el acceso a WhisperBuddy. El selector se actualiza al volver. **Volver a comprobar** permite actualizarlo desde el propio diálogo.
3. Elige un evento. WhisperBuddy usa su título y hora para preparar la reunión.

Se usa EventKit con los calendarios ya configurados en macOS. WhisperBuddy lee título, inicio, fin y calendario. Identifica la serie y la fecha original de cada ocurrencia cuando EventKit proporciona esas claves. Puedes abrir la sesión de esa fecha o preparar otra bajo la misma reunión. El selector siempre deja preparar sin evento. La integración solo lee los eventos.

El paquete firmado con runtime endurecido incluye `com.apple.security.personal-information.calendars`. El texto del aviso se declara en `NSCalendarsFullAccessUsageDescription`. [Acceso al almacén de EventKit](https://developer.apple.com/documentation/eventkit/accessing-the-event-store).

## Adjuntar una captura

Durante la reunión, pulsa **Captura**. En el historial, abre **Fuentes y adjuntos → Capturar pantalla**. El selector de macOS permite elegir una ventana o pantalla. Revisa el PNG de hasta 1280 píxeles en su lado más largo y pulsa **Adjuntar a esta reunión**. Si ya hay imágenes, deja **Añadir sin sustituir** o elige la captura que quieres reemplazar.

**Ver captura adjunta** muestra el minuto y el texto obtenido con Vision. Asistencia y búsqueda pueden citar el extracto pertinente. El texto se queda en el Mac hasta que habilites **Permitir el envío del texto al proveedor remoto** en el adjunto. La imagen se conserva localmente. **Retirar captura** invalida las citas de la imagen retirada. Las otras capturas conservan sus citas y permisos. Una imagen nueva requiere su propia autorización. Si falla el OCR, la imagen sigue disponible y puedes volver a intentar **Reconocer texto**.

## Validación

Ejecuta esta prueba en un Mac Apple Silicon con Xcode.

```sh
bash scripts/test-whisperbuddy-integrations.sh
```

La prueba genera dos PDFs ficticios, uno con texto y otro con una imagen rasterizada, y ejecuta PDFKit y Vision reales. También verifica la codificación de un PNG de prueba y la conversión de un evento EventKit sin guardarlo. El tiempo de cada caso sale en milisegundos. Pasa una carpeta nueva como argumento si quieres conservar los PDFs para importarlos desde el paquete.

Para comprobar el permiso en la firma del paquete, añade la ruta de la app compilada al ejecutar la prueba.

```sh
WHISPERBUDDY_TEST_APP="$PWD/src-tauri/target/release/bundle/macos/WhisperBuddy.app" \
  bash scripts/test-whisperbuddy-integrations.sh
```

Con Vite abierto en `127.0.0.1:5173` y Chrome instalado, prueba el flujo de interfaz con un calendario, documentos y capturas ficticios.

```sh
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-ui.py /ruta/al/schedule.json
```

El manifiesto sale de `scripts/whisperbuddy-call-fixture.py`. La prueba recorre los 50 minutos de la agenda virtual en un navegador real. El puente Tauri está simulado.

### Calendario en una cuenta aislada

Usa una cuenta local de macOS o una máquina virtual de pruebas sin cuentas de calendario sincronizadas. En Calendario, crea un calendario **En mi Mac** llamado **Prueba WhisperBuddy**. Añade allí un único evento llamado **WB prueba · Calendario ficticio**, con inicio dentro de la próxima hora. Déjalo sin invitados, ubicación, notas ni videollamada.

En el paquete, pulsa **Elegir del calendario** y concede el permiso de Calendario cuando aparezca el aviso. Verifica que el listado contiene el evento ficticio, selecciona su botón y comprueba que su título, hora y calendario aparecen en **Nueva reunión**. Pulsa **Continuar → Crear reunión** y verifica que la reunión resultante lleva el título del evento. Anota el tiempo desde la aprobación hasta el listado y desde la selección hasta el formulario.

EventKit exige acceso completo para consultar eventos. El permiso se aplica a los calendarios de la cuenta activa, incluso cuando la prueba utiliza un calendario local. La lectura de eventos reales queda pendiente hasta contar con la cuenta aislada o con permiso expreso del titular. [Niveles de acceso de EventKit](https://developer.apple.com/documentation/eventkit/accessing-the-event-store).

### Selección y adjunto de una ventana ficticia

En una terminal, abre la ventana de prueba. El comando se mantiene activo hasta que cierres esa ventana.

```sh
bash scripts/test-whisperbuddy-screenshot-native.sh --show-window
```

1. En WhisperBuddy abre una reunión ficticia y pulsa **Captura** o **Documentos y capturas → Capturar pantalla**.
2. En el selector de macOS elige únicamente **WhisperBuddy Screenshot Fixture**. Si el selector propone otra ventana o una pantalla completa, abre la vista de todas las ventanas y busca la ventana ficticia por su título.
3. Verifica que **Vista previa de la captura** contiene el fondo rojo y el texto ficticio. Anota el tiempo entre la confirmación del selector y la vista previa.
4. Pulsa **Adjuntar a esta reunión**. Comprueba **Ver captura adjunta** y abre la reunión de nuevo desde el historial para verificar que el adjunto persiste.
5. Repite el flujo con Escape en el selector y, en una tercera ejecución, pulsa **Descartar** en la vista previa. Comprueba que el adjunto anterior sigue accesible.

El selector de ScreenCaptureKit autoriza el contenido elegido. WhisperBuddy toma un fotograma de ese contenido y cierra la captura. La prueba de una ventana externa usa ese permiso de selección. [Selector de captura de macOS](https://developer.apple.com/videos/play/wwdc2023/10053/?time=1475) · [Validación de la 0.1.43](validacion-mac-0.1.43.md).

Referencias de Apple para [PDFKit](https://developer.apple.com/documentation/pdfkit), [Vision OCR](https://developer.apple.com/documentation/vision/recognizing-text-in-images), [acceso a Calendario](https://developer.apple.com/documentation/technotes/tn3152-migrating-to-the-latest-calendar-access-levels) y [selección de pantalla](https://developer.apple.com/documentation/screencapturekit/sccontentsharingpicker).

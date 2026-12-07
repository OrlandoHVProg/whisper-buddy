# WhisperBuddy 0.1.43 en macOS Apple Silicon

[English](validacion-mac-0.1.43.en.md)

Prueba de captura de una sola ventana, realizada el 2026-12-02 en macOS 26.6.2. Se usó una ventana de ensayo con fondo rojo y el texto «WhisperBuddy test window · 30 days».

## Reproducción del fallo

La 0.1.42 recibió el filtro de la ventana ficticia desde el selector real de macOS. El gestor de capturas rechazó la imagen con el código `-3801` y la app se quedó sin vista previa. El arnés aislado reprodujo el mismo error con las dos API de imagen de ScreenCaptureKit, aun después de comprobar que el filtro contenía exclusivamente la ventana ficticia. macOS mostró un aviso de grabación completa de pantalla y audio. El ensayo mantuvo desactivado ese permiso.

Con el mismo selector y sin permiso global, una captura con `SCStream` obtuvo un fotograma completo de 500 × 312 px. La 0.1.43 usa esa ruta y detiene la captura inmediatamente después de obtener el fotograma. La captura de la ventana queda separada de las pistas de audio de la reunión. [Selector de contenido de ScreenCaptureKit](https://developer.apple.com/videos/play/wwdc2023/10053/?time=1475).

## Selección, adjunto y reapertura

La app instalada mostró **WhisperBuddy Screenshot Fixture** en el selector nativo. Al seleccionarla, la vista previa mostró el fondo rojo y el texto de prueba. Tras confirmar el adjunto, Vision reconoció «WhisperBuddy test window · 30 days». La autorización de enviar texto a un proveedor remoto permaneció desactivada. Se volvió a la biblioteca, se abrió la misma reunión y la búsqueda por el texto reconocido llevó a la imagen adjunta en 01:17. El PNG de la primera pasada medía 500 × 312 px.

Se repitió la captura y el adjunto en el DMG final. La imagen de 500 × 312 px conservó el perfil sRGB IEC61966-2.1, ocupó 17.284 bytes y quedó sin permiso de envío remoto. En una entrevista ficticia sin transcripción ni fuentes vinculadas, Ollama recibió un extracto del OCR y respondió «30 days» con una cita a **Captura · 00:00** en 1.006 ms. El primer texto llegó en 935 ms y la recuperación local tardó 15 ms. La cita abrió la imagen y siguió abriéndola desde la respuesta al reingresar a la reunión.

Se canceló otra selección en el selector nativo. En una tercera selección se abrió la vista previa de reemplazo y se pulsó **Descartar**. El adjunto original conservó el mismo ID, la misma suma SHA-256, el OCR y la cita ya guardada.

En un control aparte, Ollama recibió el OCR junto con dos extractos de la transcripción y cinco del código. La consulta de 7,10 s eligió dos citas del código ajenas a la ventana. El OCR seguía presente y la búsqueda de la reunión abría la imagen correcta.

## Batería de cierre

| Entorno | Resultado |
|---|---|
| TypeScript y Vitest | Compilación correcta. 100 pruebas pasaron y 1 omitida. |
| Rust en Apple Silicon | 188 pasaron en 10,92 s. 17 pruebas de activación explícita quedaron fuera de la suite base. |
| Chromium con puente Tauri simulado | El recorrido principal pasó en 57,82 s e incluyó captura, descarte, reemplazo de adjunto y apertura de citas. |
| Arnés nativo con material ficticio | Siete casos correctos. OCR de captura en 75,3 ms, PDF escaneado en 353,1 ms y serialización de un evento en 44,1 ms. |
| Orden de callbacks y conversión a PNG | Tres comprobaciones dirigidas en Objective-C. Un frame que llega antes del inicio, una cancelación antes del inicio tardío y la conversión de BGRA a PNG conservan una sola devolución y el color esperado. |
| Instalación firmada | DMG arm64, mismo requisito de firma y mismo auxiliar de credenciales. La app abrió con SQLite intacto en esquema 12. |

SHA-256 del DMG validado `9593fd6be16dbf72b9736fa6adc92fc85f1365177d0f5d81e3fcd2050caed690`.

## Repetición

Sigue la [prueba de selección y adjunto](integrations.md#selección-y-adjunto-de-una-ventana-ficticia) en una reunión ficticia. Comprueba el contenido visible en la vista previa antes de confirmar. Pregunta por la retención del texto en la ventana con Ollama local y sigue la cita hasta la imagen. Reabre la reunión y verifica que el adjunto persiste. Comprueba también que cancelar y descartar conservan el adjunto existente.

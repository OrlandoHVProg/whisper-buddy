# Compartir pantalla con WhisperBuddy en macOS

**Ajustes → Modo privacidad** viene activado por defecto. La app solicita a macOS que excluya la ventana principal y la vista flotante, que comparten la misma ventana de sistema. Puedes desactivarlo o reactivarlo durante la reunión sin pausar la transcripción. Tu elección se conserva después de cerrar la app. El resultado depende también de la ruta de captura elegida por macOS o por la aplicación que presenta.

| Situación | Qué se puede hacer |
| --- | --- |
| Meet con una pestaña o ventana | En **Presentar ahora**, elige la pestaña o ventana que quieres mostrar. Si quieres enseñar WhisperBuddy, desactiva la privacidad y elige su ventana o el monitor en el que está visible. |
| Meet con toda la pantalla | Con la privacidad activa, WhisperBuddy solicita exclusión. Comprueba el resultado desde la vista de un segundo participante antes de confiar en esa ruta. |
| Captura de macOS | `⇧⌘4` y luego espacio permite capturar una ventana determinada. Desactiva la privacidad si quieres incluir WhisperBuddy en una captura de área o pantalla que cubra su ventana. |
| Botón **Captura** de WhisperBuddy | Con privacidad activa, el selector propio omite la app entre las ventanas elegibles. Comprueba el resultado en la vista previa cuando elijas todo el monitor. |

[Opciones de presentación de Meet](https://support.google.com/meet/answer/9308856?hl=es) · [Capturas de macOS](https://support.apple.com/en-ie/102646) · [Exclusiones del selector](https://developer.apple.com/documentation/screencapturekit/sccontentsharingpickerconfiguration-swift.struct/excludedbundleids)

## Verificar el ajuste en el paquete

1. Abre WhisperBuddy con **Modo privacidad** activado y coloca una ventana de prueba con un fondo reconocible debajo. Deja los Ajustes visibles.
2. Captura una región donde se superpongan las dos ventanas con `⇧⌘4`, y luego el monitor completo con `⇧⌘3`. Comprueba si la zona cubierta revela el fondo de prueba.
3. Desactiva el ajuste y repite las dos capturas. Comprueba si se ve la ventana de WhisperBuddy. Ciérrala y ábrela para comprobar que el ajuste sigue desactivado. Reactívalo y repite ambas capturas para verificar que se recuperó la exclusión.

Para validar Meet, repite el recorrido con una sesión ficticia y un receptor independiente. Comprueba pestaña, ventana y pantalla completa por separado. [AppKit](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none?language=objc).

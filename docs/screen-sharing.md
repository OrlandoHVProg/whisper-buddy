# Compartir pantalla con WhisperBuddy en macOS

[English](screen-sharing.en.md)

**Ajustes → Ventana e idioma → Ocultar al compartir pantalla** viene activado por defecto. La app solicita a macOS que excluya la ventana principal y la vista flotante, que comparten la misma ventana de sistema. Puedes desactivarlo o reactivarlo durante la reunión sin pausar la transcripción. Tu elección se conserva después de cerrar la app. El resultado depende también de la ruta de captura elegida por macOS o por la aplicación que presenta.

| Situación | Qué se puede hacer |
| --- | --- |
| Meet con una pestaña o ventana | En **Presentar ahora**, elige la pestaña o ventana que quieres mostrar. Si quieres enseñar WhisperBuddy, desactiva la privacidad y elige su ventana o el monitor en el que está visible. |
| Meet con toda la pantalla | Con la privacidad activa, WhisperBuddy solicita exclusión. Comprueba el resultado desde la vista de un segundo participante antes de confiar en esa ruta. |
| Captura de macOS | `⇧⌘4` y luego espacio permite capturar una ventana determinada. Desactiva la privacidad si quieres incluir WhisperBuddy en una captura de área o pantalla que cubra su ventana. |
| Botón **Captura** de WhisperBuddy | Con privacidad activa, el selector propio omite la app entre las ventanas elegibles. Comprueba el resultado en la vista previa cuando elijas todo el monitor. |

[Opciones de presentación de Meet](https://support.google.com/meet/answer/9308856?hl=es) · [Capturas de macOS](https://support.apple.com/en-ie/102646) · [Exclusiones del selector](https://developer.apple.com/documentation/screencapturekit/sccontentsharingpickerconfiguration-swift.struct/excludedbundleids)

## Verificar el ajuste en el paquete

1. Abre WhisperBuddy con **Ocultar al compartir pantalla** activado y coloca una ventana de prueba con un fondo reconocible debajo. Deja los Ajustes visibles.
2. Captura una región donde se superpongan las dos ventanas con `⇧⌘4`, y luego el monitor completo con `⇧⌘3`. Comprueba si la zona cubierta revela el fondo de prueba.
3. Desactiva el ajuste y repite las dos capturas. Comprueba si se ve la ventana de WhisperBuddy. Ciérrala y ábrela para comprobar que el ajuste sigue desactivado. Reactívalo y repite ambas capturas para verificar que se recuperó la exclusión.

Para validar Meet, repite el recorrido con una sesión ficticia y un receptor independiente. Comprueba pestaña, ventana y pantalla completa por separado. [AppKit](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none?language=objc).

## Evidencia del segundo cliente en macOS 26.6.2

En el ensayo de Google Meet con dos clientes de Chrome 157.0.8103.79, el receptor vio un fondo ficticio en la pantalla Retina completa. Con privacidad activa, el flotante quedó excluido. En la misma presentación apareció al desactivar el ajuste y desapareció al reactivarlo. Al compartir solo una ventana de prueba, el receptor vio esa ventana durante ambos estados. En el ensayo de pestaña recibió solo el contenido de la pestaña elegida, incluso con la privacidad desactivada. La captura nativa de la pantalla Retina confirmó la exclusión con el ajuste activado y mostró el flotante con el ajuste desactivado.

La compilación final de 0.1.41 repitió el control con pantalla completa mientras grababa ambas pistas. El segundo cliente vio el flotante sobre el fondo de prueba con el ajuste desactivado y vio solo el fondo al activarlo durante la misma presentación.

La comprobación se limita a estas rutas de captura y versiones. Apple desaconseja usar la opción heredada de AppKit como garantía general de exclusión. [Documentación de Apple](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none) · [Informe de la prueba](validacion-mac-0.1.41.md).

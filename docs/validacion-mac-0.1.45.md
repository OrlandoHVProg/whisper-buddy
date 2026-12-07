# WhisperBuddy 0.1.45 en macOS Apple Silicon

[English](validacion-mac-0.1.45.en.md)

## Controles de la llamada

Las intervenciones confirmadas de la llamada muestran dos botones. El bocadillo con flecha pide al asistente una sugerencia para esa línea con su contexto. El lápiz permite editar el texto, el hablante y la clasificación para el acta. Cada botón tiene una ayuda al pasar el puntero y un nombre accesible con el minuto.

La barra flotante usa la bombilla para mostrar u ocultar Asistencia. Mantiene el atajo ⌘⇧J y el indicador de actividad. Asistencia y Transcripción se pueden abrir por separado.

## Pruebas con datos ficticios

| Comprobación | Resultado | Tiempo del caso |
|---|---|---:|
| Solicitar una sugerencia desde una línea | Iconos y ayudas visibles. El teclado activa la sugerencia. Las respuestas desde el micrófono y el audio remoto citan la intervención elegida | 458 ms |
| Editar una intervención | El lápiz abre la edición con Enter. Guarda el acuerdo y la propuesta con clasificaciones distintas y devuelve el foco al botón | 198 ms |
| Barra flotante | Bombilla sin texto a 690 y 510 px, paneles independientes y atajo conservado. Las dos acciones de la línea se ven en el panel dividido | 9,38 s |
| Batería de interfaz | 53 casos en Chromium con puente Tauri simulado y 7 recorridos adicionales de interfaz | 60,85 s para la primera batería |

TypeScript compiló correctamente y Vitest pasó 100 pruebas, con una omitida. Rust pasó 189 pruebas en Apple Silicon, con 17 de activación explícita fuera de la batería base. La [batería de interfaz reproducible](validation.md#interfaz-con-datos-ficticios) genera la captura `whisperbuddy-ui-floating-turn-actions-simulated.png`.

## Instalación en el Mac

El DMG arm64 pasó la comprobación de imagen, el requisito de firma de la entrega anterior y la verificación de los avisos de licencia. Se respaldaron la base del historial y el paquete anterior. La primera ventana de la 0.1.45 apareció en 1,07 s. Los recuentos del historial coincidieron con el respaldo y la comprobación de integridad de SQLite devolvió `ok`.

SHA-256 del DMG validado `9688e4d0569dd8cea0e684b541c1587266e9b281f454e61a6115de7bbe8e58e3`.

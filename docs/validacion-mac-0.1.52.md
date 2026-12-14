# WhisperBuddy 0.1.52 · Validación en Mac

[English](validacion-mac-0.1.52.en.md) · 2026-12-14 · Apple Silicon · Código `bb8d0f3`

## Qué cambia en una entrevista

Al buscar en los PDF de la sesión, WhisperBuddy contrasta la pregunta con frases de las páginas autorizadas. Repite el cálculo sin los nombres propios y, para preguntas de selección, sin el atributo pedido. Así puede distinguir una mención del proyecto de un dato sobre ese proyecto. También comprueba las unidades, la actividad, los días de la semana y los periodos de pago. Una cifra en el pie de página no debe convertirse en una respuesta.

El modelo multilingüe E5 se ejecuta en el Mac. La búsqueda adicional respeta los permisos por archivo y conserva la página física y el texto de la cita. Los encabezados se descartan solo para valorar la relevancia de la frase. La prueba mide la recuperación de pasajes previa a generar una respuesta. No se usó Gemini ni se enviaron documentos reales.

## Seis tandas inéditas con la misma compilación

El objetivo anterior se medía sobre diez comparaciones y diez preguntas sin respuesta en cada tanda. En texto se alcanzaron **105/120 (87,5 %)**, con un mínimo de **16/20 en las seis tandas**. Con escaneos se alcanzaron 100/120. La primera tanda se quedó en 15/20 y las cinco siguientes llegaron al umbral. El [76,7 % anterior](validacion-mac-0.1.51.md) correspondía a otras preguntas. La comparación directa entre versiones está en la tabla.

| PDF | Versión | Comparaciones | Ausencias | Falsos positivos | Directas ES | Directas EN | Comparaciones y ausencias | Tres grupos principales | Total | Frases leídas |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Texto | 0.1.51 | 49/60 | 50/60 | 10 | 25/60 | 10/24 | 99/120 (82,5 %) | 124/180 (68,9 %) | 134/204 (65,7 %) | 204/204 |
| Texto | 0.1.52 | 59/60 | 46/60 | 14 | 43/60 | 18/24 | 105/120 (87,5 %) | 148/180 (82,2 %) | 166/204 (81,4 %) | 204/204 |
| Escaneo con pie digital | 0.1.51 | 45/60 | 49/60 | 11 | 23/60 | 9/24 | 94/120 (78,3 %) | 117/180 (65,0 %) | 126/204 (61,8 %) | 199/204 |
| Escaneo con pie digital | 0.1.52 | 55/60 | 45/60 | 15 | 40/60 | 17/24 | 100/120 (83,3 %) | 140/180 (77,8 %) | 157/204 (77,0 %) | 199/204 |
| Escaneo | 0.1.51 | 46/60 | 49/60 | 11 | 23/60 | 9/24 | 95/120 (79,2 %) | 118/180 (65,6 %) | 127/204 (62,3 %) | 199/204 |
| Escaneo | 0.1.52 | 55/60 | 45/60 | 15 | 40/60 | 17/24 | 100/120 (83,3 %) | 140/180 (77,8 %) | 157/204 (77,0 %) | 199/204 |

| Tandas en orden | Comparaciones y ausencias sobre 20 | Con directas en español sobre 30 |
| --- | --- | --- |
| Texto | 16, 18, 19, 17, 17, 18 | 25, 27, 26, 24, 24, 22 |
| Escaneo con pie digital | 15, 17, 18, 17, 17, 16 | 24, 26, 23, 24, 23, 20 |
| Escaneo | 15, 17, 18, 17, 17, 16 | 24, 26, 23, 24, 23, 20 |

**Límites.** Aumentó la recuperación de comparaciones y de preguntas directas. En las preguntas sin respuesta hay cuatro falsos positivos más por formato que con la 0.1.51. Las directas en español dieron 43/60 en texto y 40/60 con escaneos. El objetivo más exigente de un 80 % en cada categoría por separado sigue abierto. En los escaneos faltaron cinco frases ya en la extracción, antes de ordenar los pasajes. No se deben atribuir todos los fallos al OCR.

## Cómo se puntuó

Dos autores independientes prepararon las reservas 15 y 16 sin acceso al buscador. Cada una tiene tres entrevistas ficticias con un CV, una oferta, una guía y un proyecto. Son 204 preguntas distintas. Cada comparación exige las dos citas de documentos en idiomas opuestos. Las directas exigen la cita de referencia. Se comprueba archivo, página física y texto. Puede haber pasajes adicionales en los aciertos. Para una ausencia se exigen cero pasajes.

Los tres formatos contienen el mismo material. Se cuenta una vez la consulta escrita. Se utiliza el turno seleccionado para contrastar la ruta. Los conjuntos se cerraron con SHA-256 antes de la evaluación. Se usaron recuentos agregados y casos de desarrollo separados para decidir cambios. No se incorporaron al buscador los enunciados, los nombres ni las soluciones de las reservas.

Las primeras 14 reservas corresponden a versiones intermedias. Incluyendo **todos** los primeros intentos, el resultado de comparaciones y ausencias fue 811/960 (84,5 %) en texto, 794/960 (82,7 %) con pie y 795/960 (82,8 %) en escaneos sin pie. Al incluir las directas y los controles en inglés, hubo 1299/1632 (79,6 %) en texto. Estas cifras mezclan versiones y no estiman el rendimiento de la última por sí sola.

[Recuentos por tanda](../src-tauri/tests/fixtures/pdf-interview/regression52/summary.csv) · [Huellas](../src-tauri/tests/fixtures/pdf-interview/regression52/manifest.csv) · [Verificación de las cuentas](../src-tauri/tests/fixtures/pdf-interview/regression52/README.md). Los bancos inéditos y los PDF no se incluyen en el repositorio. El verificador permite recalcular los resultados, pero las huellas por sí solas no permiten reproducir cada búsqueda.

## Regresiones conocidas

La flecha va de 0.1.51 a 0.1.52 sobre las mismas preguntas. El bloque de 180 corresponde a la evaluación anterior y ya se utilizó durante el desarrollo.

| Preguntas anteriores | Comparaciones | Ausencias | Directas | Total |
| --- | ---: | ---: | ---: | ---: |
| 180 · Texto | 44 → 50/60 | 48 → 53/60 | 29 → 46/60 | 121 → 149/180 |
| 180 · Con pie digital | 42 → 50/60 | 49 → 53/60 | 28 → 45/60 | 119 → 148/180 |
| 1248 · Texto | 441 → 472/520 | 385 → 392/520 | 128 → 155/208 | 954 → 1019/1248 |
| 1248 · Con pie digital | 418 → 446/520 | 385 → 392/520 | 124 → 152/208 | 927 → 990/1248 |

En el bloque de 180, las directas en español pasaron de 12/30 a 23/30 en texto. Las ausencias en escaneos con pie mejoraron de 49/60 a 53/60. Los ensayos de desarrollo centrados en español dieron 50/60 directas y 28/30 ausencias. El bloque especializado en cantidades dio 46/60 y 20/30. Aún se puede confundir la cantidad de un proyecto con la de una subtarea.

En el histórico de 1.248 preguntas, los escaneos con pie digital dieron 128 falsos positivos de 520 preguntas sin respuesta, frente a los 135 anteriores. Esa mejora no se reprodujo en las entrevistas inéditas.

## Interfaz

Revisión de la app con [unslop de Damir Sokolovsky](https://github.com/heydamir/unslop). Se mantuvo la paleta carbón y lavanda y la tipografía Instrument Sans. El minuto de la intervención vincula la transcripción con la respuesta.

- **Espacio y color.** Se alinearon campos, títulos, acciones y permisos en preparación, Ajustes, revisión y actualizaciones. Las superficies neutras separan las opciones de la selección activa.
- **Iconos y textos.** Los controles habituales usan Lucide a 16 px. Los indicadores conservan sus tamaños. El proveedor por defecto se distingue del que se está configurando y cada casilla de permisos identifica su archivo, incluso si hay duplicados.
- **Tipografía y distribución.** Se redujeron los pesos, se quitaron los espaciados negativos y se igualaron las cifras de los minutos. En el flotante se mantienen las dos mitades y el texto de 15 px, peso 450. La primera comprobación detectó que el peso había cambiado y se restauró antes de instalar.
- **Detalles, contenido y movimiento.** Los atajos tienen contorno. El ejemplo de la biblioteca destaca la fila seleccionada y su minuto en la cita. Se redujo el destello de respuesta y se conserva la preferencia del sistema para reducir el movimiento. No se añadieron ilustraciones.

## Comprobaciones

Pasaron 434 pruebas de Rust, seis pruebas específicas con E5 y 189 de Vitest. Las ejecuciones ordinarias omitieron 28 pruebas de Rust y una de Vitest. Clippy terminó con advertencias previas. En Chromium se registraron 96 comprobaciones con el puente de Tauri simulado. Se inspeccionaron los ajustes y PDF en WebKit y Chromium, en español e inglés, y el flotante de 510 a 690 px. Se verificaron el DMG local, la firma, las integraciones nativas, el modelo incluido y la apertura de la biblioteca tras la copia de seguridad. Las preferencias y el historial coincidieron.

## Distribución comunitaria

El [DMG de la 0.1.52](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.52) para Apple Silicon se compiló por separado con firma ad hoc, sin notarización de Apple. Se verificaron los archivos incluidos, el modelo E5, la firma de la aplicación y las integraciones nativas. El paquete público excluye el asistente de credenciales de la instalación privada. [Instalación y actualización en macOS](whisperbuddy.md#abrir-en-apple-silicon).

El actualizador conserva la clave pública de la 0.1.50. En una instalación temporal rechazó un paquete alterado y una versión que no coincidía con la firmada. Después instaló la copia válida y se comprobó su firma. El archivo `latest.json` contiene la firma del paquete de actualización `WhisperBuddy.app.tar.gz`. El archivo `SHA256SUMS.txt` permite verificar el DMG.

```text
419504d9befa691d1ae204cfe4f034b1d6cb80abaf17ca3acec89938126e4807  WhisperBuddy_0.1.52_aarch64.dmg
```

# WhisperBuddy 0.1.42 en macOS Apple Silicon

Fecha de prueba 2026-12-02. El [informe de 0.1.41](validacion-mac-0.1.41.md) contiene el piloto de 50 minutos con el DMG firmado y dos entradas virtuales nativas, y separa los ensayos con Google Meet. El piloto de cierre conservó las 34 intervenciones y logró nueve respuestas automáticas útiles, con cita y en cinco segundos o menos. La transcripción dejó una pregunta oral de Slack como afirmación. Al consultarla manualmente, se recuperó la restricción en 711 ms.

## Regresión del resumen

En 0.1.41, la misma reunión conservaba en SQLite el acuerdo de 30 días y la propuesta de 90. Ni el borrador de Ollama ni la extracción local incluyeron esos puntos. Las referencias del borrador eran válidas, pero apuntaban a otros turnos.

Al cerrar el borrador, la corrección busca las declaraciones explícitas que faltan en español o inglés. Recupera el texto y su cita y lo deja por revisar. Tiene en cuenta las sustituciones documentadas y las revisiones humanas. Las preguntas y las afirmaciones inciertas quedan fuera de ese rescate.

Sobre las mismas 34 intervenciones, ambos modos incluyeron el acuerdo de 30 días en **Acuerdos** con cita a 03:10 y la propuesta de 90 días en **Propuestas pendientes** con cita a 22:55. Los dos quedaron por revisar. Ollama guardó el borrador en 9,58 s con siete citas válidas. La extracción local tardó 892 ms y guardó nueve citas válidas. Se abrieron las dos citas de retención desde la interfaz, se restauró el borrador de Ollama y se exportó en 36 ms tras confirmar el destino. El Markdown coincide byte por byte con el borrador restaurado. Al reabrir la reunión, **Resumen** mostró el mismo contenido en 475 ms y las 34 intervenciones conservaron sus IDs.

## Indexación durante la captura

En el paquete 0.1.41 se vinculó una carpeta con 12.500 notas ficticias mientras transcurría una grabación de 64 s por dos entradas virtuales nativas. Desde la primera escritura observada hasta completar el índice pasaron 15,79 s, con un sondeo de 100 ms. Cada pista guardó un turno antes de indexar, dos durante la indexación y tres después. La mediana desde el fin de voz hasta guardar fue de 1,393 s y el máximo de 1,493 s. SQLite registró cero huecos. Una consulta recuperó 37 días y abrió el archivo e intervalo de líneas exactos.

## Whisper Turbo en el paquete instalado

Se reprodujo la parte en español fijo de la comparación de vocabulario por las dos entradas virtuales de la 0.1.42. La reunión tenía una sola nota ficticia con la grafía `Vektaro`. Se guardaron los seis turnos de los dos WAV de 23 s, tres por pista y sin huecos. Los tres usos del nombre quedaron como `Vektaro`, dos en micrófono y uno en audio remoto. Los dos usos de «vector» conservaron la palabra original. Del fin de voz a la persistencia, la mediana fue 2,584 s y el máximo, 3,309 s. Con Ollama local y Auto-Answer desactivado, no se envió contenido a un proveedor remoto. [Comparación de vocabulario](validacion-mac-0.1.41.md#vocabulario-de-proyectos-en-whisper-turbo).

## Batería de cierre

| Entorno | Resultado |
|---|---|
| TypeScript y Vitest | Compilación correcta. 100 pruebas pasaron y 1 omitida. |
| Rust en Apple Silicon | 188 pasaron en 5,07 s. 17 pruebas de activación explícita quedaron fuera de la suite base. |
| Ollama real y transcripción ya guardada | El arnés de Rust repitió las diez consultas con Gemma 3 4B. Las diez dieron el dato correcto con cita en 621–756 ms desde el envío de la consulta. |
| Chromium con puente Tauri simulado | Las cinco suites registraron 89 comprobaciones correctas, incluido el recorrido de 50 minutos con reloj virtual, los estados de permisos, el resumen y las citas. El recorrido de la suite principal tardó 68,81 s. |
| Arnés nativo con material ficticio | PDFKit de texto en 37,6 ms, PDF escaneado con Vision en 358,1 ms, OCR de imagen en 91,0 ms y serialización de evento EventKit en 48,2 ms. |
| Docker Desktop y Chromium | 11 casos pasaron, incluida autenticación, persistencia al recrear el servicio, copia en 191 ms y restauración en 2,79 s. |
| Instalación firmada | El DMG arm64 conservó el requisito de firma y el auxiliar de credenciales byte por byte. Se abrió la app instalada con SQLite en esquema 12 e integridad `ok`. Los recuentos de reuniones, intervenciones, huecos, documentos, respuestas y borradores coincidieron con la copia previa. |

El SHA-256 del DMG validado es `52a553046a83b0e493dd9636894c480dc990d31fb6afb29017e00ad3fe33026b`.

## Calendario

La 0.1.40 comprobó la selección de un evento real con permiso del titular y el paso a la preparación. La 0.1.42 instalada conservó el permiso y mostró los grupos de fechas en 502 ms. El arnés nativo serializó por separado un evento ficticio sin guardarlo y el puente simulado pasó el recorrido de autorización y selección. En esta cuenta, **Nuevo calendario** y el importador de ICS solo ofrecían destinos sincronizados. Se canceló antes de importar. Para repetir el control con un almacén que contenga exclusivamente eventos ficticios, usa una cuenta local de macOS o una VM sin calendarios sincronizados. [Prueba del paquete 0.1.40](validacion-mac-0.1.40.md) · [Recorrido de Calendario](integrations.md#calendario-en-una-cuenta-aislada) · [Calendarios locales de macOS](https://support.apple.com/guide/calendar/add-calendars-and-calendar-accounts-icl4308d6701/mac).

## Captura de ventana

En la 0.1.42 instalada se abrió y canceló el selector de ScreenCaptureKit sin crear un adjunto. El arnés nativo capturó su propia ventana roja con la misma función de producción. Devolvió un PNG de 500 × 312 px en 122,9 ms y verificó el color. Una segunda ejecución entregó el PNG a Vision y leyó «WhisperBuddy test window • 30 days» en 377,7 ms de OCR. El puente simulado comprobó vista previa, adjuntar, descartar, reabrir y seguir una cita OCR. La herramienta que controlaba el selector de macOS no pudo seleccionar la ventana ficticia desde **Ver todas las ventanas**. Queda ese recorrido interactivo con el paquete nativo. [Ventana ficticia y pasos de comprobación](integrations.md#selección-y-adjunto-de-una-ventana-ficticia).

## Repetición

1. Reproduce la [llamada ficticia](call-fixture.md) en el paquete firmado y verifica que hay dos pistas, 34 turnos y referencias de retención. Si ya tienes la sesión ficticia guardada, reábrela en la biblioteca.
2. Selecciona Ollama con `gemma3:4b` y genera el resumen. Repite con **Local · sin modelo**. Comprueba los 30 días en **Acuerdos** y los 90 en **Propuestas pendientes**. Sigue ambos vínculos hasta los turnos originales y verifica que estén por revisar.
3. Restaura la revisión anterior, exporta a Markdown y vuelve a abrir la sesión. Comprueba que las citas se conservan y que los mismos IDs siguen en SQLite.
4. Ejecuta las [baterías automatizadas](validation.md#compilación-y-pruebas-locales). En Rust, `cargo test --locked --lib whisperbuddy::summary::` incluye la regresión del proveedor que devuelve un JSON válido pero omite acuerdos, requisitos y propuestas.

## Comprobación de campo

El piloto controlado y el [ensayo con voz humana anotada](validacion-mac-0.1.41.md#audio-bilingüe-con-referencia-humana) cubren dos pistas, ruido, cambios de idioma, citas y tiempos. Una conversación bilingüe espontánea en Meet permite cotejar cifras y negaciones con dos participantes autorizados y evaluar si las fuentes mejoran las propuestas técnicas.

En esa comprobación, marca de antemano un tramo que incluya una negación, una cifra y términos de proyecto. Coteja el texto confirmado con ambas voces y compara una consulta técnica con y sin una fuente autorizada. Si se usan los auriculares Bluetooth habituales, cambia de salida una vez durante el tramo de prueba y constata que vuelve el remoto y sigue guardándose el micrófono. Durante esta revisión solo estaban disponibles los altavoces del Mac, la pantalla externa y las rutas virtuales.

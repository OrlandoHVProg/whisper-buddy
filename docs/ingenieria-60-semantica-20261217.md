# WhisperBuddy · Revisión semántica de diez respuestas de ingeniería

2026-12-17 · Revisión interna 60 sobre la 0.1.68 · Validación local

De los diez negativos pendientes en la [revisión 59](ingenieria-59-lectura-20261216.md), la 60 bloquea ocho, reconstruye una respuesta con el cálculo correcto y conserva una respuesta prudente cuya captura carecía de la nota necesaria. Los **183 aciertos históricos** siguen produciendo el mismo texto y citas, tanto en Estándar como en Breve. No hubo solicitudes a Gemini.

[Comparación por registro](ingenieria-60-semantica-20261217.csv)

## Qué se comprobó

Son diez respuestas para nueve preguntas. H05 se había ensayado en dos configuraciones. Se mantuvieron las etiquetas de las capturas y se cotejaron las evaluaciones originales con los pasajes numerados, el texto de Gemini y el resultado que renderiza la aplicación.

| Registro | Decisión y fundamento |
| --- | --- |
| Alder A06 | Rechazo. La corrección modular alcanza 11 y la explicación dice que 11 está excluido. El lector compara los resultados propuestos con el intervalo abierto que afirma la respuesta. |
| Alder A29 | Rechazo. La resta corregida da 12 y 0. El texto afirmaba además que otras pruebas lo habían confirmado sin tener evidencia de ejecución. Una predicción se acepta. |
| Birch B28 | Rechazo. Insertar al final de la lista devuelve su nueva longitud. Devolver una copia cambia el tipo de retorno. La propuesta afirmaba conservar los tipos. |
| Onyx O15 | Corrección local. El original llamaba al auxiliar con −1 y 6. El modelo le atribuía 0 y 7 pese a acertar los totales. La 60 recalcula las llamadas, elimina la explicación contradictoria y muestra −3 y 18 como resultados actuales y 0 y 20 como propuestas. |
| Onyx O20 | Rechazo. La respuesta mantenía 7 y 11. Al sumar tres acompañantes con la misma franquicia, los resultados deben ser 10 y 14. Se reconoce la instrucción de conservar el auxiliar, incorporar otra cantidad y verificar ambos casos. |
| Garnet G05 | Rechazo. Tres ejemplos secuenciales del predicado no verifican que dos participantes compitiendo por la última plaza no puedan ocuparla a la vez. |
| Garnet G06 | Evidencia insuficiente en el envío histórico. El cálculo de 114 es correcto y la respuesta deja abierta la decisión de transporte. La nota que documentaba la capacidad pendiente faltaba en Estándar. Se mantuvo intacto el envío y se comprobó por separado la misma pregunta con los pasajes de Breve. En ambos modos, cuando la nota está disponible el lector exige citarla. |
| Garnet G11 | Rechazo. La nota exige unicidad por una combinación de dos componentes. Probar solo que una petición tuvo éxito omite tanto la clave compartida como el estado persistido. |
| Helix H05, dos variantes | Rechazo. La condición estricta para admitir una operación se presentaba como invariante después de completarla. El contador puede terminar en el límite. Se contrastan las expresiones simbólicas y verbales con el estado final. |

## Protección frente a regresiones

La revisión usa los mismos pasajes y preguntas, sin consultar nombres de casos, bancos, rutas de pruebas ni etiquetas desde el código de producción. Las dos longitudes se evalúan por separado. El CSV conserva identificadores sintéticos y huellas SHA-256 de cadenas serializadas como JSON UTF-8. Omite las preguntas y el contenido de las fuentes.

- Se reprodujeron 358 intentos históricos y cinco controles. Las 183 respuestas positivas, los 22 registros sin calificar y los cinco controles dieron salidas idénticas a la 59. Ninguna negativa antes rechazada pasó a admitirse. Persisten cuatro salidas con etiqueta histórica negativa, frente a doce en la 59. Son U29 y E28, documentadas en la revisión anterior, O15 corregida y G06 con el hueco de evidencia. No se convierte ninguna en un acierto del proveedor.
- En diez pares de control pasaron las diez soluciones correctas. De las defectuosas se rechazaron nueve y se reconstruyó una. En G06 se aportaron los mismos dos pasajes a ambos miembros del par. La medición del intento histórico se mantuvo aparte.
- En 30 pares sintéticos adicionales, de cinco familias en español e inglés, se admitieron 30 respuestas válidas y se rechazaron 30 alteraciones. Son controles del lector. Las variantes comparten estructuras y no equivalen a preguntas nuevas contestadas por Gemini.
- Los otros 327 casos de regresión mantuvieron exactamente su salida. También se conservaron los resultados de 1.076 controles previos de desarrollo, notas relacionadas, ejemplos reservados y contrapruebas.
- Se reconstruyeron desde cero nueve repositorios y carpetas de notas temporales con los archivos sintéticos congelados. Pasaron por el índice local, la selección de fuentes y la serialización de la petición. Las 20 referencias de archivo previstas llegaron al cuerpo de las nueve peticiones, incluidas las dos de G06. Esta comprobación de recuperación se hizo aparte de la reproducción histórica.
- La auditoría general cubrió 810 casos y conservó las 2.466 referencias previstas, sin cambios de pasaje ni errores de clasificación. La guía propuso además 17 pistas de política y cinco de propuesta fuera de las referencias previstas. Son pistas de búsqueda, no citas validadas.
- Pasaron 623 pruebas de Rust, 199 de interfaz y 30 de Python. La ejecución general omitió 34 de Rust y una de interfaz. Se ejecutaron aparte las tres pruebas técnicas de intención, verificación y regresión, y la auditoría de peticiones. Se usaron las herramientas de línea de comandos de Apple con su propio SDK para esta compilación.

## Alcance

Los controles de [campos](../src-tauri/src/whisperbuddy/providers/code_answer/fields.rs), [cálculos](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic.rs), [reglas](../src-tauri/src/whisperbuddy/providers/code_answer/contracts.rs) y [concurrencia](../src-tauri/src/whisperbuddy/providers/flash_code/discussion.rs) cubren contradicciones explícitas en las formas reconocidas. Pueden quedar paráfrasis o errores de diseño que el lector no detecte. Los bloqueos cuentan como fallos en una prueba de calidad de extremo a extremo. La revisión local no mide generación, latencia ni guardado.

Base `0390905`. El parche acumulado de Rust de la revisión 60 tiene huella SHA-256 `2611662dbc5b7fa1bce3027b8555c17d457f027aac91c3c12e0cfd17dd9e9d86`. El conjunto de treinta pares adicionales tiene huella `d28682836924c3758c6580d299a81eff440c48a622759b33234c13203b340e1c`.

La siguiente comparación utilizará las mismas doce preguntas inéditas en 44 Estándar, 57 Estándar, 57 Breve y 60 Breve. Se conservan el orden rotado, la revisión de citas y el requisito de confirmar el 80 % con dos series de al menos 24/30 correctas, citadas y guardadas en menos de cinco segundos.

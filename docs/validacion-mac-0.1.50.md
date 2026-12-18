# WhisperBuddy 0.1.50 · Validación de la versión pública

[English](validacion-mac-0.1.50.en.md) · 2026-12-13 · macOS Apple Silicon

La revisión `03e9566` pasó 415 pruebas de Rust. La ejecución general omitió 27. Entre ellas, las cinco comprobaciones multilingües y la de firma de actualizaciones pasaron por separado. La búsqueda local en PDF se describe en la [evaluación de PDF en entrevistas](pdf-retrieval.md).

## Cambios e instalación

Esta versión incorpora los cambios locales de la [0.1.49](validacion-mac-0.1.49.md). En JavaScript y TypeScript algunos fragmentos llevan indicaciones sobre mutación de arreglos, orden estable o redondeo. El asistente distingue el comportamiento del código de una propuesta y pide comprobar el cambio con los datos de la pregunta. La búsqueda local relaciona código y notas y comprueba el permiso de cada fragmento. Pulsa los números de las citas para comprobar si las líneas justifican la respuesta.

Haz una copia de los datos y cierra la aplicación antes de actualizar. Si vienes de la 0.1.48 o anterior, instala el DMG una vez y actualiza los repositorios antiguos. La edición comunitaria tiene firma ad hoc sin notarizar. Los siguientes paquetes de actualización se verifican antes de instalar. Las ediciones con firma propia mantienen su vía de actualización.

## Control de búsqueda local

Con las mismas 170 consultas conocidas en cuatro repositorios, `4bf552a` recuperó la línea esperada entre los cinco primeros resultados 138 veces, frente a 134 con `50ac75c`. Los casos difíciles pasaron de 5/12 a 8/12. En la ruta de reunión con grafo vigente, la mediana fue de 13,02 ms y el p95 de 19,02 ms. La herramienta de consola devuelve cinco pasajes. Este control no mide la ampliación manual a ocho ni la calidad de las respuestas generadas. Las fuentes privadas quedan fuera del repositorio.

En los tres proyectos inéditos de `field`, el piloto local recuperó entre los cinco primeros resultados las 104 líneas de referencia de las 30 preguntas. Había 58 de Git y 46 de Markdown. En 27 preguntas bastaron los tres primeros fragmentos y en tres hizo falta el quinto. El piloto repite la búsqueda por cada referencia esperada y comprueba su posición. Es una medición local independiente del envío a Gemini y de la corrección de sus respuestas.

## Paquetes y límites

Pasaron 415 pruebas de Rust y se omitieron 27. Pasaron 189 pruebas de interfaz y se omitió una. También pasaron el ensayo separado de actualización firmada, las integraciones nativas, la integridad del DMG y la comparación de paquetes. Clippy sigue señalando 34 advertencias. Esta compilación no requiere suscripción de desarrollador de Apple. Comprueba los cálculos, las operaciones simultáneas y el alcance exacto de una regla antes de aplicar una solución.

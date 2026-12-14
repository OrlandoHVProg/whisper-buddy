# Selección de fuentes y propuestas de ingeniería con Gemini

2026-12-14 · WhisperBuddy 0.1.61 · `d947caf`

[Atlas en 0.1.59](validacion-gemini-atlas-0.1.59.md) y [Boreal en 0.1.60](validacion-gemini-boreal-0.1.60.md) mostraron un fallo de atribución. En Boreal, los fragmentos reconstruidos contenían las 99 referencias necesarias, pero Gemini llegó a aplicar la regla de otra operación. En otros casos sustituyó los datos de entrada o perdió una condición al proponer la corrección.

## Cambios que se pueden probar sin red

Cuando la pregunta nombra una función, el selector distingue su declaración de las menciones incidentales. Conserva los archivos vinculados por llamadas y las notas asociadas al asunto, incluidas propuestas sin aprobar. La búsqueda mantiene las alternativas cuando no consigue vincular una nota. Se tomó como referencia la [selección de definiciones y relaciones de Aider](https://aider.chat/docs/repomap.html). En WhisperBuddy se trabaja con los fragmentos ya autorizados, sin enviar un mapa completo del repositorio.

Se reconstruyeron los casos que ya habían sido evaluados. Un fragmento ajeno significa aquí que el archivo no figura entre los de referencia para esa pregunta. También puede contener información útil. La última columna indica las referencias encontradas en ambas versiones.

| Serie | Fragmentos ajenos en 0.1.60 | En 0.1.61 | Referencias conservadas |
|---|---:|---:|---:|
| Atlas | 47 de 111 | 8 de 72 | 68 de 68 |
| Boreal | 81 de 156 | 11 de 86 | 99 de 99 |
| Crosscheck | 79 de 153 | 30 de 104 | 107 de 111 |
| Summit | 75 de 149 | 46 de 120 | 88 de 91 |

En el control completo de 358 preguntas, incluidas Field y las siete series de control, ambas versiones recuperaron las mismas 1.121 referencias y cubrieron por completo 337 preguntas. Los fragmentos ajenos pasaron de 948 a 737. La reducción de ruido se mide sobre casos ya conocidos. Solo una nueva serie con el proveedor permite evaluar la respuesta completa.

## Instrucciones y comprobaciones

Se siguieron las [recomendaciones de Google sobre ejemplos y preguntas con contexto](https://ai.google.dev/gemini-api/docs/prompting-strategies). La pregunta llega al final en una parte propia. El ejemplo de un límite inclusivo ilustra cómo contrastar el resultado del código y el de la propuesta. El campo `goal` recoge las condiciones de aceptación. `verification` se reserva para los ejemplos originales y `witness` para una prueba adicional. Los planes de medición deben indicar qué datos faltan, fijar los filtros y unidades y especificar qué ocurre con una población vacía.

Cada afirmación sobre la implementación o una regla necesita claves locales de pasajes. Los textos deben usar paréntesis para listas y evitar referencias incrustadas. Se conserva el rechazo de grupos numéricos ambiguos. Como explica la [guía de salida estructurada](https://ai.google.dev/gemini-api/docs/structured-output), el cliente debe validar el contenido recibido. Al puntuar se revisan además la semántica y las líneas citadas.

## Disponibilidad y latencia

Los [informes del foro sobre 3.1 Flash-Lite](https://discuss.ai.google.dev/t/gemini-3-1-flash-lite-frequent-503s-and-high-latency-recently/138414) describen problemas de disponibilidad. No permiten atribuirles la demora de una consulta concreta. La [guía de errores de Google](https://ai.google.dev/gemini-api/docs/troubleshooting) recomienda espaciar los reintentos. La validación detiene los nuevos envíos ante un 429 y contabiliza cada intento automático. Un 200 lento consume el mismo presupuesto de cinco segundos que una consulta recuperada tras un 503.

En las preguntas manuales estructuradas de longitud estándar, 3.5 y 3.1 Flash-Lite usan `LOW`. Los [resultados publicados por Google sobre programación](https://deepmind.google/models/gemini/flash-lite/) sirven para seleccionar un candidato. Las pruebas públicas de programación no miden respuestas con citas guardadas por WhisperBuddy en cinco segundos.

## Reproducción de la auditoría

Con el [entorno de desarrollo](DEVELOPMENT.md) preparado, ejecutar desde la raíz de la 0.1.61. El ensayo usa exclusivamente los archivos sintéticos sellados y no necesita una clave.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
cd src-tauri
cargo test --locked --offline --lib offline_technical_coverage -- --ignored --nocapture
for suite in atlas boreal crosscheck
do
  WB_TECHNICAL_MODEL=gemini-3.5-flash-lite WB_TECHNICAL_SUITE="$suite" \
    cargo test --locked --offline --lib offline_technical_requests -- --ignored --nocapture
done
```

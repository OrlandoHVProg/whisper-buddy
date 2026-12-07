# WhisperBuddy 0.1.41 · Respuestas factuales en Ollama

[English](validacion-ollama-0.1.41.en.md)

Se repitieron las diez preguntas de la llamada ficticia de 50 minutos con el mismo audio reconocido por Parakeet Ultra y el mismo modelo local Gemma 3 4B. El arnés usa la recuperación, la petición a Ollama y la reconstrucción de citas de producción. La latencia comprende la recuperación y la respuesta validada completa. Sigue separado del recorrido en Meet.

## Resultados

La 0.1.40 obtuvo 0 de 10 en su última ejecución. La 0.1.41 obtuvo **10 de 10 en cada una de cinco pasadas**, con contenido y citas correctas en **624–797 ms** con el modelo ya cargado. Se repitió también la consulta de una nota de Obsidian y un archivo Git autorizados, con ambos datos y sus citas en **757–827 ms**.

| Pregunta | Dato recuperado | Cita original | Rango en cinco pasadas |
|---|---|---|---:|
| Identificador de la factura | ABC74 | 04:17 | 659–682 ms |
| Responsable de la lista de exportación | Camilla | 06:48 | 693–714 ms |
| Presupuesto aprobado de staging | 58 euros, con el valor anterior sustituido | 10:02 | 637–648 ms |
| Permiso para integrar Slack | Requiere el visto bueno de Seguridad | 12:59 | 631–645 ms |
| Formato de exportación | CSV | 01:34 | 758–784 ms |
| Envío de factura por correo | La reunión indica que no se debe reenviar | 04:17 | 633–646 ms |
| Incidencias del informe | 27 | 24:55 | 677–726 ms |
| Límite de reintentos | Seis intentos | 25:20 | 624–644 ms |
| Fecha de la lista de exportación | 4 de diciembre de 2026 | 06:48 | 634–643 ms |
| Retención acordada y propuesta posterior | 30 días confirmados y propuesta de 90 días | 03:00, 03:13 y 22:45 | 764–797 ms |

Ollama elige los números de intervenciones o documentos autorizados en un formato estructurado. La app valida cada número y muestra los pasajes originales con sus citas. Ante una selección inválida o vacía, indica que falta evidencia. Las preguntas no sirven como fuente de su propia respuesta. Cuando se pregunta por un acuerdo y por la propuesta posterior, se recupera el pasaje que contiene la propuesta si destaca por su relación con el tema. Dos propuestas con igual pertinencia conservan la ambigüedad. La ruta de propuestas técnicas sigue disponible para preguntas como «¿Quién debería encargarse?». El contador de contexto de la respuesta refleja los pasajes que recibió el modelo.

Al cargar el historial se corrigen las etiquetas automáticas de acuerdo que se apoyaban en frases de incertidumbre. Se conservan las revisiones del usuario. Si el dato se encuentra en un resumen revisado, la respuesta lo atribuye al resumen y mantiene la cita a la intervención.

## Repetición

Genera las pistas y el manifiesto. Usa como `WB_PILOT_FIXTURES` el directorio que contiene `schedule.json` y los dos WAV. Para producir una salida nueva de Parakeet, elige una ruta de salida que todavía no exista y ejecuta el bloque desde la raíz del proyecto. [Llamada ficticia](call-fixture.md)

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
export WB_PILOT_FIXTURES="$fixture"
export WB_PILOT_OUTPUT=/ruta/a/la/salida/asr
export WB_PILOT_MODEL=/ruta/al/modelo/parakeet
(cd src-tauri && cargo test --locked --lib synthetic_dual_track_real_parakeet_fifty_minutes -- --ignored --test-threads=1 --nocapture)
```

Cuando `WB_PILOT_OUTPUT` contenga `pilot.json`, ejecuta la comprobación con Ollama escuchando en localhost y Gemma 3 4B disponible.

```sh
export WB_PILOT_OLLAMA_MODEL=gemma3:4b
(cd src-tauri && cargo test --locked --lib real_ollama_answers_from_fifty_minute_pilot -- --ignored --test-threads=1 --nocapture)
```

El arnés exige las diez respuestas con sus citas y guarda en `WB_PILOT_OUTPUT` un JSON por ejecución, con la latencia de cada caso, el texto y sus fuentes.

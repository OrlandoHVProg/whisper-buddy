# WhisperBuddy · Validación de preguntas de ingeniería con Gemini

2026-12-14 · macOS Apple Silicon · Serie `field` · Respuestas escritas en español e inglés

**12 de 30 aciertos con citas en menos de cinco segundos.** En ingeniería se consiguieron 5 de 18. El objetivo era 24 de 30 en total y 15 de 18 en ingeniería. Ninguno de los dos se alcanzó.

La serie reúne dos versiones. La candidata 0.1.50 (`35482cf`) recibió un 429 en F01. Se mantuvo ese fallo y se ejecutaron solo las 29 preguntas pendientes con la 0.1.52 (`aef9a6e`, mismo código de aplicación que `bb8d0f3`). Estas 29 consultas dieron 15 respuestas correctas con citas, 12 de ellas en plazo. La serie no permite estimar una mejora entre versiones. La [evaluación de PDF](validacion-mac-0.1.52.md) es independiente.

## Resultados de la serie completa

| Grupo | Casos | Correctas con citas | Guardadas en menos de 5 s | Cumplen ambos requisitos |
| --- | ---: | ---: | ---: | ---: |
| Total | 30 | 15 | 23 | **12** |
| Ingeniería | 18 | 8 | 12 | **5** |
| Comportamiento del código | 6 | 2 | 5 | 2 |
| Contraste entre implementación y acuerdos | 6 | 5 | 6 | 5 |
| Español | 15 | 8 | 11 | 6 |
| Inglés | 15 | 7 | 12 | 6 |

Las filas por tarea y por idioma desglosan los mismos casos. El guardado incluye los avisos que se muestran en lugar de una respuesta. Un aviso nunca puntúa como acierto. En las 28 salidas guardadas de la 0.1.52, la recuperación local tuvo una mediana de 10,5 ms. Desde Enviar hasta el guardado, la mediana fue de 3,05 s y el percentil 95 de 7,62 s por rango más próximo.

## Qué impidió llegar al objetivo

- **Ocho respuestas con errores de contenido o citas.** F03, F04, H01, H05, H06, U04, U08 y U10. En F04 la respuesta aplicó al código actual el resultado de la regla propuesta. En H05 el desempate se justificó con una nota sobre tiempo de respuesta. En U08 el cálculo omitió la separación de 5 px entre pestañas.
- **Cinco avisos de verificación.** F06, F07, H04, H07 y U07. Se recibió contenido del proveedor, pero la app guardó un aviso sin citas. No se puede atribuir el fallo a una etapa concreta a partir del aviso.
- **Tres respuestas correctas fuera de plazo.** U02, U03 y U05 necesitaron reintentos internos tras errores 503.
- **Dos fallos de servicio sin respuesta.** F01 fue el 429 anterior. U06 terminó en 503 tras tres intentos HTTP. Ninguna de las dos preguntas se volvió a enviar manualmente.

Incluso sin el límite de tiempo, solo 15 de 30 respuestas cumplieron los requisitos de contenido y citas. La siguiente comprobación local debe separar el seguimiento de la ejecución del código, la selección de citas y los descartes del verificador. Los casos de regresión sirven para comprobar esos cambios antes de gastar cuota en preguntas nuevas.

## Consumo de la reanudación

El [panel de AI Studio](https://aistudio.google.com/rate-limit) registró 41 solicitudes sobre un límite diario de 500, con un máximo de 7 de 15 por minuto y de unos 4.370 tokens de entrada sobre 250.000 por minuto. Son los límites observados para el proyecto y modelo de esta prueba. Los [límites de Gemini](https://ai.google.dev/gemini-api/docs/rate-limits) se aplican por proyecto.

Las 29 preguntas se enviaron en serie. Se contaron también los 12 reintentos internos. No hubo errores 429 en esta ejecución. Siete preguntas registraron al menos un 503 de [indisponibilidad temporal](https://ai.google.dev/gemini-api/docs/troubleshooting). Se recuperaron seis de ellas. En las otras 22 preguntas, sin reintentos, se consiguieron 12 aciertos en plazo. El CSV distingue el estado de cada intento del resultado final. Los tokens de entrada se refieren a la generación que informó del uso y excluyen intentos sin esa medición.

## Cómo se hizo

Se congelaron [tres repositorios de TypeScript, sus notas y la rúbrica](../src-tauri/tests/fixtures/technical-qa/field/rubrica.md) antes de la primera prueba. Los archivos son ficticios y están publicados. Ya se había comprobado la recuperación local de los pasajes. Esta es la primera ejecución de las 29 preguntas pendientes con el proveedor. En futuras pruebas estos casos cuentan como regresión.

Se usó la app instalada en Apple Silicon con el perfil Entrevista, respuesta estándar y `gemini-3.5-flash-lite`. En cada proyecto se vinculó una pareja de fuentes Git y Markdown solo a su sesión. Se verificaron los contenidos y los permisos antes de enviar las preguntas escritas. No se grabó audio ni se adjuntaron PDF, transcripciones o notas personales. Se preservó el orden de las preguntas y no se pulsó Reintentar.

La puntuación de contenido se hizo sin mostrar tiempos ni proveedor. Se comparó cada respuesta visible con el resultado esperado, las condiciones del caso y las líneas a las que apuntaba cada cita. Los avisos de verificación sin respuesta y los errores de servicio cuentan como fallos. Se requiere una solución aplicable cuando la pregunta la pide.

El tiempo de la app incluye la recuperación de fuentes y la generación completa. Una segunda medición va desde la pulsación de Enviar hasta observar el guardado, con lecturas cada 25 ms. En U03 se usó la hora de creación de la fila guardada porque el observador se detuvo al detectar un reintento anterior. La medición interna de U03 ya superaba los cinco segundos. Para aprobar, ambos tiempos deben ser inferiores a 5000 ms, la respuesta debe estar completa y las citas deben justificarla. Los errores sin respuesta guardada solo tienen la duración del intento.

Un segundo evaluador revisó el primer bloque sin tiempos. Coincidió en ocho de nueve dictámenes. En F09 se mantuvo el acierto porque la respuesta identificó qué indicador estaba fijado, el umbral inclusivo y la excepción que la protege. Dejó implícito que la regla aprobada archiva solo el primero. Si se exigiese esa conclusión explícita, el total bajaría a 11 de 30. El dictamen de ingeniería no cambiaría.

## Cómo verificar el resultado

El [CSV por pregunta](gemini-field-0.1.52.csv) identifica la serie mixta en `revision` y la revisión correspondiente a cada caso en `source_revision`. El error F01 se conserva en el [registro original](gemini-0.1.50.csv). El verificador revisa el orden, los intervalos citados, la aritmética y los umbrales a partir del dictamen de contenido. No vuelve a consultar a Gemini.

```sh
python3 -B src-tauri/tests/fixtures/technical-qa/score.py docs/gemini-field-0.1.52.csv
```

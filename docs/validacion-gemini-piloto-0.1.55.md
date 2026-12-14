# Selección de pasajes en WhisperBuddy 0.1.55

El 2026-12-14 se comprobó la compilación local `d1ff33e`. **El piloto con Gemini quedó incompleto.** La primera de ocho preguntas recibió un HTTP 503 al cabo de 1.208 ms. La búsqueda local había tardado 13 ms. No hubo reintento ni salida evaluable. Las otras siete preguntas quedaron sin enviar. No hay estimación de precisión para esta versión.

## Motivo del cambio

En la [prueba de 30 preguntas](validacion-gemini-summit-0.1.54.md), cinco respuestas fallaron la comprobación de la cita literal. Los registros no permiten determinar si cada rechazo se debió a una paráfrasis, una fuente mal elegida u otra diferencia de texto. En la 0.1.55 la aplicación proporciona las opciones de cita sin exigir al modelo que reproduzca una cadena del repositorio. El cambio también mejora la detección de preguntas en español e inglés que primero solicitan una explicación y después una corrección.

Para consultas técnicas independientes en modo Estándar con Gemini 3.5 Flash Lite, la aplicación divide cada extracto en hasta cuatro bloques de líneas contiguas. Al preparar la petición sustituye el texto por sus bloques en orden, sin duplicarlo. El esquema restringe las referencias a las claves de Git para la implementación y a las de Markdown para las decisiones. La aplicación vuelve a resolver cada clave dentro de la petición, comprueba los permisos y conserva la numeración del extracto para abrir la cita. Un pasaje auténtico puede seguir siendo irrelevante o estar mal interpretado.

## Qué se comprobó sin red

Se reconstruyeron 29 consultas comparables del ensayo anterior sobre repositorios y notas ficticios. Se excluyó T08 por la diferencia de espacios en el envío original. Para cada consulta se generó el cuerpo que prepara la aplicación y se comprobó el esquema. La prueba seleccionó individualmente **175 claves de pasajes** con texto de prueba y verificó que cada una se resolvía a su extracto. También comprobó que los bloques reconstruían el texto de entrada sin cambios, que los tipos de fuente estaban separados y que el lector rechazaba una clave inexistente. Los recuentos pueden variar ligeramente con los empates del buscador. No se generaron respuestas del modelo en esa reproducción.

La prueba de regresión mantuvo la cobertura anterior en 239 preguntas, con 29/29 completas en `field` y 192/210 en las otras baterías. Pasaron 461 pruebas de Rust y 193 de Vitest. Las suites ordinarias omitieron 29 pruebas de Rust y una de Vitest. El ensayo local de cobertura se ejecutó por separado. También se verificaron la compilación de la interfaz, el paquete de macOS, la firma local, la carga de E5 y las integraciones nativas con datos sintéticos.

Para repetir la comprobación de pasajes en el entorno de [desarrollo de macOS](DEVELOPMENT.md) desde la raíz del proyecto, usa estos comandos.

```sh
source scripts/macos-env.sh
cd src-tauri
cargo test --locked --offline --lib offline_technical_coverage -- --ignored --nocapture
```

## Qué queda sin demostrar

El piloto de desarrollo tenía cuatro problemas con dos formulaciones por problema, una en cada idioma. Incluía ejecución, implementación, decisiones y medición sin datos observados. Se usaron únicamente fuentes ficticias vinculadas a la entrevista. El servicio devolvió un error al primer intento y se activó la parada prevista. El ensayo anterior y este piloto sumaron **31 intentos de un máximo de 40**, incluidos los fallos. No hubo 429.

No se ejecutó la comparación emparejada de cuatro variantes, que por sí sola necesitaba 32 solicitudes, ni la comparación controlada de niveles de razonamiento. Para afirmar un 80 % sostenido se mantiene el [protocolo de confirmación](diagnostico-gemini-0.1.52.md#cómo-declarar-el-80--sostenido) de tres series independientes de proyectos nuevos, en días distintos, con al menos 24/30 aciertos globales y 15/18 de ingeniería en cada serie, citas válidas y respuesta completa antes de cinco segundos.

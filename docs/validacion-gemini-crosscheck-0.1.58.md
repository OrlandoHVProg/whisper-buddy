# WhisperBuddy y Gemini con código y notas

2026-12-14 · macOS Apple Silicon · Ediciones locales

**Resultado de la 0.1.58 con Gemini 3.1 Flash-Lite**. De 30 preguntas inéditas, 14 recibieron respuestas correctas con citas. Diez de ellas llegaron en menos de cinco segundos. El resultado conjunto fue del 33,3 %. En ingeniería se cumplieron ambos requisitos en 2 de 18. La serie queda por debajo de los umbrales de 24/30 y 15/18.

[Resultados por pregunta](gemini-crosscheck-0.1.58.csv) · [Fuentes y preguntas sintéticas](../src-tauri/tests/fixtures/technical-qa/crosscheck/) · [Criterios](../src-tauri/tests/fixtures/technical-qa/crosscheck/rubrica.md) · [Arquitectura](ARCHITECTURE.md)

## Qué explica la diferencia entre recuperación y respuesta

El [6/30 de Summit](validacion-gemini-summit-0.1.54.md) incluía nueve errores 503, cinco fragmentos literales que no coincidían, dos referencias incrustadas, siete respuestas erróneas o insuficientes con citas formalmente válidas y una pregunta alterada al introducirla. Los 26/29 de recuperación procedían de una reconstrucción local. Encontrar una línea en el contexto no garantiza que el modelo la cite, ejecute correctamente el código o llegue a tiempo.

La [auditoría de 0.1.56](auditoria-peticion-gemini-0.1.56.md) compara los cuerpos reconstruidos. Se redujo su tamaño total un 26,3 % y se eliminaron siete opciones de cita sin contenido útil. La app valida identificadores contra fragmentos autorizados y registra tamaños y motivos de rechazo. El diagnóstico de peticiones no guarda los cuerpos enviados. La pregunta original se mantiene separada de los extractos.

## Disponibilidad y ensayos previos

Google distingue [sobrecarga 503 y límite 429](https://discuss.ai.google.dev/t/handling-429-503-errors-from-the-gemini-api/124640). Hubo 503 reales de Google, incluso sin texto generado. La causa interna exacta del proveedor no se puede observar desde el cliente. Un rechazo local de una cita se contabiliza aparte.

- En la 0.1.56 con 3.5 Flash-Lite hubo 4/10 aciertos conjuntos y 0/6 en ingeniería. Se realizaron 11 intentos. Dos preguntas terminaron con 503 y otra se recuperó tarde, en 6.035 ms.
- En la 0.1.57 con 3.1 Flash-Lite hubo 3/10 y 2/6 en ingeniería. Las diez peticiones recibieron HTTP 200. Tres respuestas contenían referencias incrustadas y cuatro fallaron la revisión de contenido.
- Ambos pilotos se cerraron después del primer bloque. Los tres bloques de confirmación se eligieron de las reservas aún sin enviar. No se combinan resultados de distintos modelos, versiones o preguntas para atribuir una mejora causal.

Desde la 0.1.57 se ofrece cambiar de modelo para esa reunión. El usuario decide si vuelve a enviar. Dos consultas seguidas que terminan en 503 activan una pausa por modelo de 30 segundos, respetando una espera mayor de Google. El modelo por defecto sigue siendo 3.5. La x roja cierra la ventana, el amarillo minimiza y el verde maximiza o restaura. Opción y clic en el verde activa pantalla completa. El flotante separa las acciones de recuperación 8 px y permite que salten de línea.

## Confirmación en la 0.1.58

Se instaló el DMG local firmado de `f15878e`. Se utilizó Entrevista, longitud Estándar, texto manual y `gemini-3.1-flash-lite`. Cada proyecto tenía una reunión sin grabación ni historial heredado. Se concedió acceso solo a su repositorio y su carpeta Markdown sintéticos. Antes del primer envío se corrigió una variable ausente en la comprobación del índice y se verificaron de nuevo los manifiestos de preguntas y fuentes. Las 30 preguntas guardadas coinciden con el original. El modelo no tuvo acceso a los criterios ni a las respuestas esperadas.

Dos evaluadores independientes recibieron el texto, las citas con sus líneas, las fuentes y los criterios sin modelo ni tiempos. Coincidieron en los 30 dictámenes. Se midió el reloj interno y el tiempo desde pulsar Enviar hasta observar el guardado, con sondeo de 25 ms. Ambos deben ser inferiores a 5.000 ms. La columna de tiempo cuenta también respuestas erróneas y avisos.

| Grupo | Preguntas | Correctas con citas | A tiempo | Ambas |
|---|---:|---:|---:|---:|
| Total | 30 | 14 | 20 | 10 |
| Ingeniería | 18 | 6 | 9 | 2 |
| Ejecución | 6 | 5 | 6 | 5 |
| Contraste | 6 | 3 | 5 | 3 |
| Español | 15 | 7 | 10 | 5 |
| Inglés | 15 | 7 | 10 | 5 |
| A | 10 | 6 | 6 | 4 |
| B | 10 | 5 | 6 | 3 |
| C | 10 | 3 | 8 | 3 |
| Datos ausentes, subconjunto | 3 | 2 | 1 | 0 |

Las 30 solicitudes recibieron HTTP 200, sin reintentos, con un máximo estimado de tres por minuto. Se contabilizaron 19.041 tokens de entrada. La mediana del cuerpo fue de 4.263,5 bytes. La verificación formal aceptó 29 respuestas. Una se rechazó por una referencia incrustada. Entre las 29 aceptadas hubo 15 fallos de contenido o respaldo, entre ellos citar importaciones en lugar del cálculo, omitir un caso concreto y aplicar un borrador como norma. Otras cuatro eran correctas pero tardías.

| Tiempo en ms | Mediana | Percentil 95 |
|---|---:|---:|
| Recuperación | 13 | 19 |
| Primer fragmento | 2.964 | 6.665 |
| Fin interno | 3.566,5 | 7.525 |
| Enviar a guardado | 3.670,5 | 7.642 |

## Reproducción local

Desde la raíz del proyecto, con el entorno de [desarrollo](DEVELOPMENT.md) preparado, se puede verificar el conjunto y repetir el cálculo sin enviar consultas al proveedor.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 "$QA/prepare.py" --check
python3 "$QA/score.py" docs/gemini-crosscheck-0.1.58.csv
cd src-tauri
cargo test --locked --offline --lib offline_technical_coverage -- --ignored --nocapture
```

## Cambios posteriores en la 0.1.59

Con `96e8d30` se comprueban las posibles definiciones de funciones auxiliares dentro de los pasajes ya autorizados, se marcan los fragmentos que solo importan símbolos y se distingue la regla vinculante del borrador en la petición. El enrutado bilingüe reconoce más propuestas condicionales y métodos de medición. La alternativa 3.1 usa `LOW` en consultas técnicas estructuradas estándar. El ajuste conserva el esquema de respuesta. En un 503 se descuenta de `Retry-After` el tiempo transcurrido desde las cabeceras, incluido el consumido por el flujo. Se comprobó con un servidor local simulado.

Al reconstruir las 30 consultas sin red, la cobertura completa subió de 25/30 a 28/30, de 99 a 107 referencias sobre 111. Faltan referencias en L01 y L09. Los pasajes de archivos ajenos a las referencias mínimas también subieron, de 71/140 a 85/159. Pueden aportar contexto o distraer al modelo. Field conserva 29/29, los controles pasan de 192/210 a 193/210 y Summit mantiene 26/29. Estos casos ya se usaron para desarrollo. La recuperación local no equivale a una nueva validación de Gemini.

## Diagnóstico independiente de la 0.1.59

Se reservaron otras ocho preguntas sin enviar, en su orden original y con una regla previa de parada al primer 503 terminal o 429. Al cuarto envío se produjo un 503 terminal. El resultado parcial es **3 de 4** con citas en menos de cinco segundos. No se completaron las ocho consultas. Este diagnóstico en otro proyecto no demuestra el 80 % sostenido. Las claves de los casos pertenecen a cada conjunto y no son intercambiables.

| Caso | Resultado comprobado | Intentos | Enviar a guardado |
|---|---|---:|---:|
| K01 | Comprobó seis orientaciones e igualdad de dimensiones | 1 | 2.903 ms |
| K02 | Distinguió el límite del código y del acuerdo. El primer 503 se recuperó | 2 | 3.934 ms |
| K03 | Resolvió el intervalo nocturno, la hora de cierre y el intervalo vacío | 1 | 3.640 ms |
| K04 | HTTP 503 tras 15.470 ms sin texto. Ya no quedaba margen para reintentar | 1 | Sin respuesta |

[Datos y motivos del diagnóstico](gemini-diagnostico-0.1.59.csv). Los dos revisores independientes coincidieron en los cuatro casos y comprobaron siete citas. Se utilizaron cinco intentos, sin 429. Las dos mediciones de 0.1.58 y 0.1.59 consumieron en total 35 intentos de los 40 reservados. La demora del cuarto envío muestra que el presupuesto de reintentos no impone un corte de cinco segundos a la primera respuesta del proveedor.

## Comprobaciones de entrega

Se verificó la firma local, la imagen de disco y la apertura de la biblioteca. Pasaron 487 pruebas de Rust, con 29 omitidas, y la prueba aparte de recuperación local. La interfaz pasó 193 pruebas, con una omitida. Se comprobaron los controles de ventana y los botones de recuperación en español e inglés, incluido el flotante de 510 px. Ante el 503 real se cambió de modelo para la reunión y se comprobó que no hubo una nueva consulta. Después se retiraron las sesiones sintéticas, se verificaron los datos anteriores y se conservaron los permisos y las preferencias. Las bases de datos, los registros crudos y las copias de seguridad quedan fuera del repositorio.

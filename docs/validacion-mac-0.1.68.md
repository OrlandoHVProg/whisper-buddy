# WhisperBuddy 0.1.68 para Mac

2026-12-15 · Apple Silicon · macOS 14.2 o posterior · [English](validacion-mac-0.1.68.en.md)

**Mejora comprobada en la búsqueda y la lectura de respuestas.** Queda por medir la versión publicada con Gemini en preguntas inéditas. Para cumplir el objetivo hacen falta dos series independientes de ingeniería con al menos 24 de 30 respuestas correctas, con citas que respalden lo dicho y guardadas en menos de cinco segundos desde la acción en pantalla. El primer texto visible puede llegar bastante antes que el guardado.

## Fuentes que llegan a la petición

En la [comparación de 65 preguntas idénticas](comparacion-gemini-0.1.50-0.1.52-0.1.67.md), la 0.1.52 reunió todos los archivos necesarios en 60 preguntas y envió 132 de los 137 archivos requeridos. La búsqueda corregida en `ee3e7af`, incluida aquí, obtuvo 65/65 y 137/137. Los archivos adicionales, sumados por pregunta, bajaron de 84 a 4. El cambio recuperó funciones auxiliares y requisitos que antes se perdían.

En la 0.1.68, la auditoría sin red de 810 consultas de regresión sobre 81 parejas de fuentes sintéticas encontró los 2.466 pasajes esperados en las peticiones. El primer resultado cubrió un pasaje necesario en 792 casos. La cobertura completa requirió hasta ocho posiciones. Estas pruebas se usaron durante el desarrollo y solo miden el contexto disponible.

## Qué ocurrió al volver a leer las mismas respuestas

Se comparó el lector anterior con el de `c776693` usando las mismas salidas guardadas y fuentes ficticias. En 177 controles históricos, ambos aceptaron las mismas 169 respuestas y rechazaron las mismas ocho. El texto y el estado coincidieron en 176 casos. En el restante se añadió un cálculo local. La aceptación comprueba el formato y las referencias. La solución aún puede contener errores de razonamiento.

También se reprodujeron las 15 salidas disponibles del [último ensayo de instrucciones](comparacion-instrucciones-gemini-0.1.67.md). Estos casos ya eran conocidos y sirvieron para diagnosticar los fallos.

| Fallo observado | Cambio comprobado |
| --- | --- |
| Dos soluciones válidas se rechazaban por una cita de la regla dentro de una comparación y por encabezados repetidos. | Ambas pasan conservando las citas. Se exigen referencias compatibles y entradas distintas. |
| Un ejemplo indicaba 21 cuando la expresión propuesta daba 18. | El lector detecta la contradicción y rechaza la respuesta. El caso sigue sin una solución correcta. |
| Dos respuestas omitían los precios actuales al nombrar la función principal y la auxiliar. | Ambas muestran el cálculo local de 2 y 32, con referencias a las dos definiciones. |

En otras dos respuestas se añadió la traza de cálculo. Ocho salidas quedaron idénticas. La comprobación de expresiones se limita a operaciones compatibles con enteros en JavaScript y TypeScript. No ejecuta el repositorio ni el texto generado. Una cita válida por sí sola tampoco demuestra que la conclusión sea cierta.

## Qué sabemos de Gemini

El [piloto anterior](comparacion-instrucciones-gemini-0.1.67.md) comparó dos instrucciones de la 0.1.67 en 15 preguntas, con 30 intentos en total. Fallaron 15 por un error 503, incluido uno durante el flujo de texto. Solo cuatro preguntas tuvieron resultados guardados en ambas variantes.

| Variante de Gemini 3.5 Flash-Lite | Correctas con citas | También guardadas en menos de 5 s |
| --- | ---: | ---: |
| Instrucción base, conservada | 6/15 | 1/15 |
| Instrucción abreviada, descartada | 4/15 | 2/15 |

Seis de las siete respuestas correctas tardías ya excedían el plazo al llegar el primer texto. Estos datos no permiten afirmar que la nueva versión sea más rápida. La reproducción local no genera llamadas, no cambia esas puntuaciones y no mide la disponibilidad del proveedor.

## Repetir las pruebas

Desde la raíz del proyecto, con las [dependencias de macOS](DEVELOPMENT.md) preparadas, ejecuta las pruebas indicadas abajo. El [banco técnico](../src-tauri/tests/fixtures/technical-qa/README.es.md) incluye las fuentes sintéticas y los criterios de cobertura. Los controles del lector están en [fields.rs](../src-tauri/src/whisperbuddy/providers/code_answer/fields.rs). Las respuestas originales del proveedor no forman parte del banco público.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 WB_TECHNICAL_MODEL=gemini-3.5-flash-lite
npm test
(cd src-tauri && cargo test --locked --offline --lib)
(cd src-tauri && cargo test --locked --offline --lib technical_audit:: -- --ignored)
QA=src-tauri/tests/fixtures/technical-qa
python3 -B -m unittest discover -s "$QA" -p 'test_*.py'
python3 -B "$QA/audit_requests.py" --require-complete
```

## Validación de la entrega

- Pasaron 589 pruebas de la biblioteca Rust y las dos comprobaciones adicionales de intención y argumentos. La ejecución general excluyó 34 pruebas opcionales. En la interfaz pasaron 199 y se omitió una. Pasaron las 23 pruebas de Python del banco técnico.
- Las pruebas nativas cubrieron PDF con texto, escaneos, márgenes y páginas en blanco, OCR de capturas sintéticas, traducción de errores y eventos de calendario sin guardar. Se verificaron el modelo de búsqueda y el permiso de Calendario.
- El control del DMG rechazó una copia con permisos demasiado restrictivos en un aviso de licencia. Se corrigió el permiso y se reconstruyó la imagen. Se montó en modo de solo lectura y se comprobaron versión, firma ad hoc, permisos, recursos y ausencia de componentes privados.
- Se mantuvieron el identificador de la app y la clave pública de la 0.1.52. El ensayo del actualizador rechazó un archivo alterado y una versión manipulada antes de instalar el paquete válido en una aplicación temporal. La edición comunitaria se distribuye sin notarizar.

[Cómo preparar la actualización](DEVELOPMENT.md#preparar-las-actualizaciones-comunitarias) · [Instalar desde una versión anterior](whisperbuddy.md#actualizar-whisperbuddy)

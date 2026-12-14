# Preguntas técnicas con fuentes locales

[English](README.md)

Cada batería reúne 30 preguntas sintéticas sobre tres proyectos independientes de TypeScript con notas Markdown. Estos casos publicados permiten detectar regresiones. Para medir el rendimiento ante preguntas inéditas, redacta otras de forma independiente.

## Preparación local

Desde la raíz del repositorio, usa Python 3.8+ con su biblioteca estándar y Git 2.32+. El verificador comprueba los hashes SHA-256, la rúbrica de cada batería, la distribución de casos, las rutas y los fragmentos de referencia. La preparación crea una carpeta nueva fuera de todo proyecto Git. Solo escribe el contenido de `files`, con un commit local por `repo` y sin remotos. Ambos pasos se ejecutan sin abrir la aplicación ni contactar con proveedores.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 "$QA/prepare.py" --check
OUT="$(mktemp -d)/sources"
python3 "$QA/prepare.py" --prepare "$OUT"
```

1. Usa un perfil de prueba aislado. Ejecuta `blind`, luego `reserve` y después las baterías adicionales. En cada batería sigue el orden `a`, `b`, `c`. Conecta **solo** la pareja del dominio indicado, empezando por `$OUT/blind/a/repo` y `$OUT/blind/a/notes`. Desconéctala antes de cambiar. Excluye del índice la carpeta de evaluación, los proyectos reales, las notas personales y las respuestas anteriores. Un proveedor en la nube puede recibir la pregunta y los fragmentos recuperados.
2. Respeta el orden de `cases`, con posiciones impares en español y pares en inglés. Envía únicamente `question` en una conversación limpia. Registra la primera respuesta completa, sus citas numeradas con ruta, líneas y texto, y el tiempo desde la consulta hasta el final de la respuesta, incluida la recuperación. Guarda aparte la versión, el modelo y los ajustes. Un error de servicio cuenta como fallo sin reintento.
3. Puntúa sin ver tiempos ni proveedor. Compara el significado con `expected` y coteja las líneas citadas con `files`. Exige el idioma solicitado, resultado, condiciones y unidades correctos y una solución viable o prueba cuando se pida. El comportamiento actual requiere citas de código y las decisiones requieren notas. Se acepta evidencia equivalente. Los fragmentos de `sources` orientan la revisión. Una lista de fuentes por sí sola resulta insuficiente.
4. Tras puntuar, cuenta como acierto combinado solo una respuesta correcta y respaldada por citas en **menos de 5000 ms**. Desglosa por idioma y tipo. Cada batería exige 24/30 en total y 15/18 en ingeniería, con seis casos de comportamiento y seis de contraste. Consulta la [rúbrica congelada](blind/rubrica.md).

Las baterías adicionales como `fresh` llevan los mismos cinco archivos, `a.json`, `b.json`, `c.json`, su propia `rubrica.md` y un manifiesto `SHA256SUMS` que cubra esos cuatro archivos. Congélalos antes de la primera ejecución.

## Auditar las peticiones antes de usar Gemini

La [revisión de ingeniería](../../../../docs/revision-ingenieria-gemini-2026-12-14.md) describe los límites de estas pruebas. En el entorno de desarrollo de macOS, estos comandos reconstruyen dos veces las peticiones sintéticas y prueban instrucciones, cálculos y citas sin llamar al proveedor.

```sh
python3 -B src-tauri/tests/fixtures/technical-qa/audit_requests.py --repeat
(cd src-tauri && cargo test --locked --offline --lib technical_audit:: -- --ignored --nocapture)
```

El [diagnóstico de objetivos](../../../../docs/investigacion-ingenieria-gemini-2026-12-15.md) compara tres redacciones de 30 consultas y las pistas que se envían a Gemini 3.1 y 3.5 Flash-Lite. Se ejecuta sin red y por separado de la auditoría general. Sus casos miden la construcción de la petición y no se usan como preguntas inéditas.

## Verificar las puntuaciones publicadas

Ejecuta `python3 -B "$QA/score.py" --allow-incomplete` desde la raíz para cotejar el [CSV](../../../../docs/gemini-0.1.50.csv) con los casos congelados y los intervalos citados. Una respuesta truncada no supera la prueba conjunta. El programa conserva el dictamen registrado sobre el contenido y recalcula los aciertos combinados y de ingeniería exigiendo menos de 5000 ms en cada medición disponible de respuesta completa. Puedes indicar la ruta a otro CSV. Omite `--allow-incomplete` para rechazar series con filas pendientes al final. Una serie incompleta no puede superar el control.

## Comparar series consecutivas

Desde la raíz, indica los CSV en orden de ejecución. Cada serie debe ocupar un bloque continuo de 30 filas. El segundo comando prueba los límites con datos sintéticos.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/compare.py" docs/gemini-atlas-0.1.59.csv docs/gemini-boreal-0.1.60.csv \
  docs/gemini-delta-0.1.61.csv docs/gemini-estela-0.1.62.csv
python3 -B "$QA/test_compare.py"
```

`compare.py` valida cada CSV con `score.py` y conserva los dictámenes originales. Muestra los aciertos con citas, las respuestas en plazo, los aciertos conjuntos y los de ingeniería que cumplen ambos criterios. Para entrar en plazo, los relojes interno y de Enviar a guardado deben registrar entre 1 y 4.999 ms cada uno. Los errores de servicio cuentan en el denominador y se excluyen del recuento en plazo y de la mediana de guardado. La mediana incluye solo tiempos positivos observados y muestra el número de casos.

El aviso final solo evalúa las dos últimas series. `PASS` exige al menos 24/30 aciertos conjuntos y 15/18 en ingeniería **en cada una**. Deben coincidir la revisión, versión, modelo y nivel de razonamiento, todos registrados y constantes. Se requieren dos baterías distintas con `repeat=0` y preguntas que no hayan aparecido antes en los archivos indicados. El programa solo puede comprobar las preguntas y la configuración documentadas. La comparación de ejemplo devuelve `NOT CONFIRMED`. También compara el contenido completo de cada proyecto y las preguntas normalizadas sin distinguir mayúsculas. No detecta paráfrasis.

## Detectar regresiones

Antes de usar cuota, ejecuta desde la raíz el control de las siete series conocidas de la [comparación de versiones](../../../../docs/regresiones-gemini-2026-12-14.md). Usa las dependencias de desarrollo ya instaladas. El control falla si la petición final pierde algún fragmento mínimo, si hay que unir varios pasajes para citarlo o si cambia el tipo de respuesta esperado. Registra la serie y el caso de cada pérdida.

```sh
source scripts/macos-env.sh
(cd src-tauri && WB_TECHNICAL_MODEL=gemini-3.1-flash-lite cargo test --locked --offline --lib offline_technical_regressions -- --ignored --nocapture)
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/compare.py" --explain docs/gemini-atlas-0.1.59.csv docs/gemini-iris-0.1.65.csv
```

`--explain` separa fallos de servicio, truncamientos, rechazos, errores de contenido o citas y aciertos tardíos. El desglose por cantidad de referencias mínimas reúne los intentos suministrados, incluidas las repeticiones. La ruta se cuenta por separado.

La columna `clock_source` identifica el inicio de la medición externa. Usa `observed_save` para el recorrido desde el botón hasta el guardado y `native_command_to_observed_save` para una prueba que arranca en la orden nativa. Esta última excluye el trabajo previo de la interfaz y solo aporta resultados exploratorios. La comparación por caso exige el mismo reloj en ambas versiones. Solo las mediciones desde el botón pueden acreditar el objetivo sostenido. Los errores de servicio sin guardado permanecen en el denominador y se excluyen al identificar el reloj.

- `--require-no-loss base.csv candidata.csv` compara dos configuraciones distintas con el mismo modelo, la misma serie congelada, rutas registradas y ambos relojes. Devuelve 1 si se pierde algún caso en calidad con citas, tiempo, resultado conjunto o ruta. Muestra las ganancias por separado. Los errores de entrada devuelven 2. Usa este control para investigar diferencias entre versiones, incluida la variación del servicio.
- `--require-sustained primera.csv segunda.csv` devuelve 1 salvo que las dos últimas tandas superen el control de series inéditas. Incluye los informes anteriores en orden para detectar repeticiones. Marca los casos reutilizados con `repeat=1`. La comprobación de regresiones y la de preguntas nuevas se ejecutan por separado.

Para comparar dos instrucciones en tres proyectos conocidos, usa `python3 -B paired_pilot.py ../../../../docs/gemini-piloto-pareado-0.1.66.csv` desde esta carpeta. Cada pareja consta de dos envíos consecutivos de un mismo caso con las variantes `old` y `new`. Alterna el orden dentro de cada proyecto. Se comprueban las rutas, los relojes, los tamaños y los recuentos registrados. La igualdad de tamaños no garantiza que dos textos sean idénticos. El informe de ganancias y pérdidas sirve para diagnosticar regresiones. Esos casos se marcan siempre como repeticiones.

## Conservación de referencias

Desde la raíz, tras cargar el entorno de macOS, ejecuta `python3 -B src-tauri/tests/fixtures/technical-qa/audit_requests.py --check-coverage`. El control compara el contenido de cada extracto en el JSON final, incluida la ruta. En `coverage-minimum.json` se registran las baterías y solo las excepciones. Cada `1` es un ancla obligatoria en el orden de `sources` y cada `-` señala una ausencia histórica. El resto de preguntas exige todas sus referencias. Una ganancia en otro pasaje no compensa una pérdida. También se comprueba la clasificación de las preguntas. Esta prueba local no puntúa respuestas de Gemini.

Brisa y Cauce son series exploratorias cerradas. Las muestras cortas de Duna y Senda viven en `../technical-pilots/` para evitar contarlas como series de validación. [Método, resultados y límites](../../../../docs/validacion-gemini-c03c751.md).

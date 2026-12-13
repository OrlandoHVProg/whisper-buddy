# Pruebas reproducibles de WhisperBuddy

[English](validation.en.md)

[Recuperación de PDF en entrevistas](pdf-retrieval.md)

[Resultados y límites de la 0.1.50](validacion-mac-0.1.50.md) · [Preparar repositorios y notas aislados](../src-tauri/tests/fixtures/technical-qa/README.es.md)

Ejecuta la batería en un Mac con Apple Silicon. Los guiones generan contenido ficticio. Conserva los artefactos en una carpeta temporal. [Preparar el entorno](DEVELOPMENT.md).

## Compilación y pruebas locales

```sh
npm ci
npm test
npm run build
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
node scripts/fetch-onnxruntime.mjs
(cd src-tauri && cargo test --locked --tests)
python3 docs/licenses/generate_runtime_notices.py --check
```

Rust comprueba captura, límites de voz, persistencia, permisos, transporte de proveedores, citas y exportación. Las pruebas ignoradas declaran el material adicional que necesitan. La transcripción de una llamada depende del motor y de la calidad de sus dos pistas.

## Interfaz con datos ficticios

Instala Google Chrome, `uv`, FFmpeg y las voces de macOS que usa el [generador](call-fixture.md). Los cinco guiones de interfaz usan el canal `chrome` de Playwright. Desde la raíz del repositorio, genera el manifiesto e inicia la vista previa.

```sh
fixture="$(mktemp -d /tmp/whisperbuddy-call.XXXXXX)"
printf 'fixture="%s"\n' "$fixture"
python3 scripts/whisperbuddy-call-fixture.py "$fixture"
npm run preview -- --host 127.0.0.1 --port 5314
```

En otra terminal, desde la raíz del repositorio, pega y ejecuta la asignación `fixture="…"` que imprimió el bloque anterior. Después ejecuta estas pruebas.

```sh
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-ui.py "$fixture/schedule.json" --url http://127.0.0.1:5314 --artifacts "$fixture/ui"
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-ux.py --url http://127.0.0.1:5314 --artifacts "$fixture/ux"
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-summary.py --url http://127.0.0.1:5314 --artifacts "$fixture/summary"
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-meeting-lifecycle.py --url http://127.0.0.1:5314 --artifacts "$fixture/lifecycle"
```

Estas pruebas se ejecutan en Google Chrome y simulan el puente nativo. Verifican el recorrido desde la preparación hasta la reapertura, los recorridos de error, los atajos, las citas y las exportaciones. El registro incluye el tiempo de cada caso.

## Fuentes y permisos

```sh
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-local-context.py --url http://127.0.0.1:5314 --artifacts "$fixture/context"
```

Comprueba que una consulta recupera una nota y código ficticio. Revoca un permiso y repite. Una cita obsoleta tiene que indicar el problema y la actualización debe poder ejecutarse desde el panel de fuentes.

### Recuperación nativa con Markdown y Git

Tras preparar el entorno de compilación, ejecuta el piloto desde la raíz. Crea notas y un repositorio efímeros. Cada consulta usa el índice de Rust cinco veces. El informe indica la posición de la cita esperada y los casos sin permiso. No llama a un modelo.

```sh
work="$(mktemp -d /tmp/whisperbuddy-sources.XXXXXX)"
python3 scripts/test-whisperbuddy-local-context.py --pilot-fixture-dir "$work/mixed"
export WB_LOCAL_CONTEXT_PILOT="$work/mixed/pilot.json"
export WB_LOCAL_CONTEXT_PILOT_RESULT="$work/metrics.json"
(cd src-tauri && cargo test --locked --lib local_context_pilot -- --ignored --test-threads=1)
```

Para medir la ruta de una reunión, repite el piloto en la misma terminal. Esta variante consulta las notas y el código en paralelo, con el plazo compartido de 400 ms y la selección final de cinco referencias. Falla si alguna búsqueda se interrumpe o si se incumplen los límites del piloto original. Usa las preguntas tal como aparecen en el archivo. No abre la interfaz ni genera respuestas.

```sh
(cd src-tauri && WB_LOCAL_CONTEXT_PARALLEL=1 WB_LOCAL_CONTEXT_PILOT_RESULT="$work/parallel.json" \
  cargo test --release --locked --lib local_context_pilot -- --ignored --test-threads=1)
```

Para comprobar también la respuesta, inicia Ollama local con `gemma3:4b` disponible. Ejecuta este bloque en la misma terminal. Usa una carpeta nueva en cada intento. El ejemplo documenta 37 días en Markdown y cambia de dos a tres los intentos en el código local. La prueba abre ambas citas y comprueba la revisión.

```sh
python3 scripts/test-whisperbuddy-local-context.py --fixture-dir "$work/pair" > "$work/pair.json"
export WB_MIXED_CONTEXT_FIXTURE="$work/pair"
(cd src-tauri && cargo test --locked --lib real_ollama_cites_the_note_and_working_checkout -- --ignored --test-threads=1)
```

## Integraciones nativas y paquete

```sh
bash scripts/test-whisperbuddy-integrations.sh
./build-mac.sh --bundles app
codesign --verify --deep --strict src-tauri/target/release/bundle/macos/WhisperBuddy.app
```

El arnés prueba PDFs y OCR de Vision, PNG y un evento EventKit preparado en memoria. Para comprobar los permisos y la captura nativa, abre la aplicación empaquetada y sigue la [prueba ficticia de dos pistas](call-fixture.md) y el [recorrido de integraciones](integrations.md#validación). Para usar Gemini en un ensayo, envía únicamente la pregunta y las fuentes ficticias que hayas autorizado.

## Archivo autoalojado

La batería de Docker usa proyectos y volúmenes desechables para publicación, lectura autenticada, persistencia, copia y restauración. [Comandos del archivo](self-hosted.md#pruebas-reproducibles).

## Resultados de la versión 0.1.40

[Informe de integración y segunda revisión en Mac](validacion-mac-0.1.40.md).

## Resultados de la versión 0.1.41

[Validación de los fallos detectados en 0.1.40](validacion-mac-0.1.41.md) · [Mediciones por consulta de Ollama](validacion-ollama-0.1.41.md).

## Resultados de la versión 0.1.42

[Regresión del resumen y revisión de integraciones](validacion-mac-0.1.42.md).

## Resultados de la versión 0.1.43

[Captura de una ventana elegida en el selector nativo](validacion-mac-0.1.43.md).

## Resultados de la versión 0.1.44

[Borrado de sesiones con índices grandes](validacion-mac-0.1.44.md).

## Resultados de la versión 0.1.45

[Controles de la transcripción y la barra flotante](validacion-mac-0.1.45.md).

## Resultados de la versión 0.1.46

[Instalación, fuentes Markdown y archivo autoalojado](validacion-mac-0.1.46.md).

## Resultados de la versión 0.1.47

[Interfaz en español e inglés](validacion-mac-0.1.47.md).

## Resultados de la versión 0.1.48

[Permisos, audio, latencia, revisión y pruebas de actualización](validacion-mac-0.1.48.md).

## Validación local de la versión 0.1.49

[Recuperación de código, cobertura de citas, Gemini Live y empaquetado](validacion-mac-0.1.49.md).

## Resultados de la versión 0.1.37

| Entorno | Batería | Resultado |
| --- | --- | --- |
| Apple Silicon | TypeScript y Vitest | Compilación correcta. 97 pasaron, 1 omitida |
| Apple Silicon | Rust | 166 pasaron, 18 omitidas |
| Chromium, puente nativo simulado | Reunión ficticia de 50 minutos | 45 casos pasaron. Recorrido completo en 56,7 s |
| Chromium, puente nativo simulado | Ciclo de sesión, resumen y fuentes | 22 casos pasaron |
| Chromium, puente nativo simulado | Entregables y Ajustes | Diálogo estable a 400 y 1280 px. Clave enmascarada y controles de cifrado operativos. Texto al 100 % con el fondo al 32 % |
| Apple Silicon, entradas ficticias | Integraciones nativas | 5 casos pasaron. PDF de texto en 45 ms, OCR en 680 ms |
| Docker Desktop y Chromium | Archivo privado | 11 casos pasaron. Copia en 214 ms y restauración en 3,1 s |
| Mac con la aplicación instalada | DMG firmado, apertura e historial | Firma e integridad SQLite verificadas. La actualización conserva el historial y agrupa las sesiones en la biblioteca |

Los tiempos corresponden al equipo de prueba. El recorrido en Chromium usa audio, permisos y proveedores simulados. Las pruebas nativas de la tabla ejecutan las integraciones con entradas ficticias.

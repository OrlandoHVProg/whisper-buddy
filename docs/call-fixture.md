# Llamada ficticia de 50 minutos

[English](call-fixture.en.md)

La llamada de referencia incluye 34 intervenciones (14 de micrófono y 20 remotas), dos idiomas y diez preguntas. Las dos pistas son WAV mono a 16 kHz. Los silencios preservan la duración y las posiciones del guion. `schedule.json` registra el texto, idioma, pista, inicio y fin de cada intervención sintetizada.

## Generar las pistas

Ejecuta desde la raíz del repositorio en un Mac con Python 3, `ffmpeg` y las voces Daniel, Jorge, Samantha y Mónica de macOS. `say -v '?'` lista las voces instaladas. La generación escribe dos WAV de 96 MB y un manifiesto en un directorio de prueba nuevo.

```sh
fixture="$(mktemp -d /tmp/whisperbuddy-call.XXXXXX)"
python3 scripts/whisperbuddy-call-fixture.py "$fixture"
for track in "$fixture"/*.wav; do
  ffprobe -v error -show_entries stream=codec_name,sample_rate,channels:format=duration -of compact "$track"
done
```

## Reproducir en dos fuentes separadas

El reproductor usa dos salidas de Core Audio elegidas explícitamente y sincroniza ambas pistas al mismo reloj. La comprobación por loopback requiere dos dispositivos virtuales con entrada y salida independientes. Enumera las salidas disponibles con `xcrun swift scripts/whisperbuddy-play-tracks.swift --list`.

En los comandos, sustituye `Virtual Desktop Mic` y `Virtual Desktop Speakers` por los nombres de tus dos dispositivos virtuales. Elige el primero como micrófono en WhisperBuddy y el segundo como entrada remota de loopback. Inicia la captura y ejecuta el reproductor. Su inicio añade un segundo de margen desde el aviso de consola, además del tiempo entre iniciar captura y lanzar el reproductor.

```sh
xcrun swift scripts/whisperbuddy-play-tracks.swift "$fixture" \
  'Virtual Desktop Mic' 'Virtual Desktop Speakers'
```

Para probar primero un fragmento de diez segundos alrededor del acuerdo, añade `178 10` después de los dos dispositivos. Para comprobar el motor nativo de audio del sistema, repite un fragmento seleccionando el mismo dispositivo virtual como salida remota en WhisperBuddy. macOS puede pedir permiso de grabación de audio o micrófono según la fuente.

Si el reproductor de Swift abre los dispositivos y las entradas virtuales reciben silencio, usa la salida AudioToolbox de FFmpeg. El script resuelve los índices por nombre y lanza un reproductor por pista. Comprueba primero un fragmento de 15 segundos que incluya una intervención en cada pista. El reloj impreso es aproximado y las pistas pueden arrancar con unas décimas de diferencia.

```sh
python3 scripts/whisperbuddy-play-tracks.py --list
python3 scripts/whisperbuddy-play-tracks.py "$fixture" \
  'Virtual Desktop Mic' 'Virtual Desktop Speakers' 9 15
python3 scripts/whisperbuddy-play-tracks.py "$fixture" \
  'Virtual Desktop Mic' 'Virtual Desktop Speakers'
```

## Controles y resultados esperados

| Posición en el WAV | Acción | Evidencia esperada |
| --- | --- | --- |
| 03:00 | Suena el acuerdo de conservar datos 30 días. | Intervención de micrófono confirmada y cita alrededor del minuto 3. |
| 16:07–16:12 | La pregunta sobre facturación se corrige y pasa a tratar el formato del endpoint. | La sugerencia final responde sobre CSV y se puede citar la pregunta completa. |
| 22:45 | Se propone cambiar a 90 días. | La propuesta queda pendiente y mantiene su propia cita. |
| 24:40–26:20 | Detén el proveedor de respuestas de prueba y vuelve a iniciarlo. | Persisten los turnos de auditoría y reintentos del intervalo. El proveedor vuelve a responder. |
| 30:28–30:55 | Cambia la fuente remota a la salida de Core Audio con **Aplicar cambios de audio** y vuelve a la entrada virtual original. | La sesión sigue activa. Comprueba el hueco de la pista remota si pierde bloques, la continuidad del micrófono y el retorno de ambas señales. |
| 47:40 | Suena la pregunta de retención sin repetir las cifras. | La respuesta cita los 30 días aprobados y distingue la propuesta posterior. |

Los tiempos de la tabla son posiciones de la pista. Anota el desplazamiento respecto al reloj de captura. Para medir una respuesta automática, resta el fin de la pregunta que consta en el manifiesto, alineado con el reloj de captura. Para la pregunta escrita, toma el tiempo al enviar. Evalúa utilidad y cita antes de contar una sugerencia dentro del objetivo de cinco segundos. Un intervalo de muestras silenciosas indica ausencia de voz. Para acreditar pérdida de una pista, interrumpe su dispositivo o registra el intervalo de cambio de fuente observado por la app.

Para medir la persistencia, abre una segunda terminal tras crear la reunión ficticia y ejecuta el observador en modo de solo lectura. Indica el título exacto y sustituye `inicio_unix` por el número que muestra el reproductor al empezar.

```sh
python3 scripts/whisperbuddy-native-timing.py observe 'WB validación final Aster · 50 min' > /tmp/whisperbuddy-observations.jsonl
python3 scripts/whisperbuddy-native-timing.py align "$fixture/schedule.json" \
  /tmp/whisperbuddy-observations.jsonl --replay-start "$inicio_unix"
```

El resultado detalla cada intervención, la diferencia de posición tras el ajuste y el intervalo entre fin de habla y persistencia. El observador sondea cada 250 ms. El recuento de palabras compara formas escritas y puede marcar como cambio una cifra o sigla reconocida correctamente en otro formato.

Para repetir las consultas sobre el texto que capturó Meet, prepara una carpeta nueva y añade `--pilot-output /ruta/nueva/pilot.json` al comando de alineación. Conserva los identificadores reales y ajusta el reloj al inicio de las pistas. Usa esa carpeta como `WB_PILOT_OUTPUT` al [ejecutar la comprobación de Ollama](validacion-ollama-0.1.41.md#repetición).

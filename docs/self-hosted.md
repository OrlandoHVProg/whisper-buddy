# Archivo privado de WhisperBuddy

[English](self-hosted.en.md)

El Mac conserva la captura, los proveedores y el historial local. El servidor recibe los cuatro Markdown de cada reunión que se decide publicar. Las personas autorizadas pueden consultar las reuniones publicadas, seguir sus citas y descargar los archivos originales. La credencial de lectura da acceso a todas las reuniones de este archivo.

## Arranque

Se requiere Docker Engine o Docker Desktop con Docker Compose v2.20.2 o posterior. El servicio usa una imagen de Python 3.13 fijada por digest que admite ARM64 y AMD64, SQLite y un volumen persistente llamado `meetings`. Los comandos se ejecutan sobre una copia del repositorio.

Desde la raíz del repositorio, configura los dos tokens una vez. Si `deploy/.env` ya existe, conserva sus credenciales para mantener el acceso de quienes ya las tienen.

```sh
cd deploy
test ! -e .env && (
  umask 077
  printf 'WHISPERBUDDY_PORT=8790\nWHISPERBUDDY_PUBLISH_TOKEN=%s\nWHISPERBUDDY_VIEW_TOKEN=%s\n' \
    "$(openssl rand -hex 32)" "$(openssl rand -hex 32)" > .env
)
docker compose up -d --build --wait
curl --fail --silent http://127.0.0.1:8790/health
```

El resultado esperado es `{"status": "ok"}`. Abre `http://127.0.0.1:8790/` e introduce el usuario `viewer` y el valor de `WHISPERBUDDY_VIEW_TOKEN`. Para acceder desde el Mac a un servidor remoto, abre un túnel con `ssh -N -L 8790:127.0.0.1:8790 usuario@servidor` y usa la misma dirección local. Para compartir mediante un proxy, configúralo en el propio servidor con HTTPS, reenvío de `Authorization` y límites de 12 MiB de cuerpo. El puerto de Compose está vinculado a la interfaz local del servidor.

`deploy/.env` está excluido de Git. Conserva una copia protegida de las credenciales fuera del directorio del proyecto y comparte solo el token de lectura. Para rotar una credencial, genera otro valor, actualiza `.env` y ejecuta `docker compose up -d --force-recreate --wait`.

## Publicar y consultar

El contrato de publicación usa `POST /api/meetings` con el token `WHISPERBUDDY_PUBLISH_TOKEN` como `Authorization: Bearer <token>` y un cuerpo `application/json`. Usa el mismo ID en cada publicación de la reunión. El servidor devuelve `201` al crear, `200` al actualizar y `url` con la ruta para abrir la reunión. Al actualizar se reemplazan los cuatro documentos en una sola transacción.

```json
{
  "id": "referencia-50-min",
  "title": "Llamada ficticia",
  "documents": {
    "transcripcion.md": "# Transcripción\n\n<a id=\"turno-3\"></a>\n\n03:00 · Acordamos 30 días.",
    "acta.md": "# Acta\n\nAprobado: 30 días. [03:00](transcripcion.md#turno-3)",
    "tickets.md": "# Retain data for 30 days\n\n[Source](transcripcion.md#turno-3)",
    "brief-claude.md": "# Brief\n\n[Acuerdo](transcripcion.md#turno-3)"
  }
}
```

En la app, guarda el **Token de publicación** en **Ajustes → Publicación**. En una reunión terminada, abre **Revisar y entregar → Preparar entrega → Publicar en servidor privado**. En **Dirección del servidor**, introduce la dirección local del archivo o la URL de tu proxy HTTPS. Revisa la lista de los cuatro archivos y pulsa **Publicar reunión**.

Para importar los cuatro archivos desde un directorio exportado, ejecuta este ejemplo desde `deploy/` y cambia la ruta, el ID y el título. El token se lee del fichero local y no forma parte de los argumentos del proceso.

```sh
python3 - /ruta/a/exportacion referencia-50-min 'Llamada ficticia' <<'PY'
import json
from pathlib import Path
import sys
from urllib.request import Request, urlopen

folder, meeting_id, title = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
settings = dict(line.split('=', 1) for line in Path('.env').read_text().splitlines() if line and not line.startswith('#'))
files = ('transcripcion.md', 'acta.md', 'tickets.md', 'brief-claude.md')
payload = {'id': meeting_id, 'title': title, 'documents': {name: (folder / name).read_text(encoding='utf-8') for name in files}}
port = settings.get('WHISPERBUDDY_PORT', '8790')
request = Request(f'http://127.0.0.1:{port}/api/meetings', data=json.dumps(payload).encode(), headers={
    'Content-Type': 'application/json',
    'Authorization': 'Bearer ' + settings['WHISPERBUDDY_PUBLISH_TOKEN'],
})
with urlopen(request, timeout=15) as response:
    print(response.status, response.read().decode())
PY
```

`GET /api/meetings` lista las reuniones y `GET /api/meetings/<id>` recupera sus cuatro documentos. Ambos admiten el token de lectura o publicación. `DELETE /api/meetings/<id>` requiere el token de publicación y retira la copia del servidor. El borrado no altera el historial del Mac ni las copias de seguridad ya creadas.

## Copia y restauración

Crea una instantánea consistente con el servidor en marcha. La copia contiene los cuatro documentos de cada reunión publicada. Ejecuta el comando desde `deploy/` y guarda el resultado en una carpeta con acceso restringido fuera del repositorio.

```sh
umask 077
snapshot_dir="$HOME/WhisperBuddy Backups"
mkdir -p "$snapshot_dir"
snapshot="$snapshot_dir/whisperbuddy-$(date +%F-%H%M%S).sqlite3"
docker compose exec -T whisperbuddy python storage.py backup > "$snapshot.tmp" && mv "$snapshot.tmp" "$snapshot"
```

Guarda también una copia protegida de `.env` por separado o crea credenciales nuevas al restaurar. Para comprobar una copia sin tocar el servicio en uso, restaura en un proyecto Compose nuevo y arráncalo en otro puerto.

```sh
docker compose -p whisperbuddy-restored build
docker compose -p whisperbuddy-restored run --no-deps --rm -T whisperbuddy \
  python storage.py restore < "$snapshot"
WHISPERBUDDY_PORT=8791 docker compose -p whisperbuddy-restored up -d --wait
```

En `http://127.0.0.1:8791/`, abre una reunión, sigue una cita y descarga los Markdown. La restauración comprueba la versión del esquema y la integridad de SQLite antes de publicar el archivo y exige un volumen de destino vacío. Si repites el ensayo, elige otro nombre de proyecto para obtener un volumen nuevo. Conserva el proyecto y el volumen del servicio original. Al terminar el ensayo, cierra la instancia restaurada con `docker compose -p whisperbuddy-restored down`. Ese comando conserva su volumen para volver a abrirla después.

## Pruebas reproducibles

Desde la raíz, ejecuta `python3 deploy/test_deployment.py`. El programa usa una reunión ficticia, genera credenciales y puertos temporales y arranca dos proyectos Compose con volúmenes propios. Comprueba autenticación, publicación, actualización por ID, descarga, citas, recreación del contenedor, copia en vivo, rechazo de una copia dañada, restauración en otro volumen y retirada de la copia publicada. Imprime el resultado y la duración de cada caso en JSON. Al terminar retira los contenedores y volúmenes de esos dos proyectos.

Para probar la interfaz con Chromium, instala Playwright en un entorno temporal y ejecuta la misma batería con `--browser`. `--screenshots` guarda la evidencia de las vistas de escritorio y móvil.

```sh
archive_qa="$(mktemp -d)"
uv run --python 3.12 --with playwright==1.61.0 python -m playwright install chromium
uv run --python 3.12 --with playwright==1.61.0 python deploy/test_deployment.py \
  --browser --screenshots "$archive_qa" > "$archive_qa/results.jsonl"
cat "$archive_qa/results.jsonl"
```

La batería completa termina con once resultados `passed`, uno por caso. Las capturas `archive-desktop.png` y `archive-mobile.png` se guardan en la carpeta temporal junto con `results.jsonl`. El registro permite comprobar las latencias del entorno donde ejecutaste la prueba.

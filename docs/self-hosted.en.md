# WhisperBuddy private archive

[Español](self-hosted.md)

The Mac handles capture, provider requests, and local history. The server receives the four Markdown files for each meeting you choose to publish. Authorized readers can browse published meetings, follow citations, and download the original files. The read credential grants access to every meeting in the archive.

## Start the archive

Use Docker Engine or Docker Desktop with Docker Compose 2.20.2 or later. The service uses a digest-pinned Python 3.13 image for ARM64 and AMD64, SQLite, and a persistent volume named `meetings`. Run the following commands in a checkout of the repository.

From the repository root, set up the two tokens once. If `deploy/.env` already exists, keep its credentials so existing users retain access.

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

The health check should return `{"status": "ok"}`. Open `http://127.0.0.1:8790/` and sign in as `viewer` with the value of `WHISPERBUDDY_VIEW_TOKEN`. To connect from your Mac to a remote archive, open an SSH tunnel with `ssh -N -L 8790:127.0.0.1:8790 user@server` and use the same local address. To share through a proxy, configure it on the server with HTTPS, `Authorization` header forwarding, and a 12 MiB request body limit. Compose binds the port to the server's loopback interface.

Git excludes `deploy/.env`. Keep a protected copy of the credentials outside the project directory and share only the read token. To rotate a credential, generate a new value, update `.env`, and run `docker compose up -d --force-recreate --wait`.

## Publish and browse meetings

To publish through the API, send a `POST /api/meetings` request with the value of `WHISPERBUDDY_PUBLISH_TOKEN` as `Authorization: Bearer <token>` and an `application/json` body. Keep the same ID each time you publish the meeting. The server returns `201` on create, `200` on update, and a `url` field with the path to open the meeting. An update replaces the four documents in a single transaction. The document filenames stay the same in both interface languages.

```json
{
  "id": "reference-50-min",
  "title": "Sample call",
  "documents": {
    "transcripcion.md": "# Transcript\n\n<a id=\"turno-3\"></a>\n\n03:00 · We agreed on 30 days.",
    "acta.md": "# Minutes\n\nApproved: 30 days. [03:00](transcripcion.md#turno-3)",
    "tickets.md": "# Retain data for 30 days\n\n[Source](transcripcion.md#turno-3)",
    "brief-claude.md": "# Brief\n\n[Agreement](transcripcion.md#turno-3)"
  }
}
```

In WhisperBuddy, set the **Publishing token** under **Settings → Publishing**. In a finished meeting, choose **Review and deliver → Prepare delivery → Publish to private server**. Enter the archive's local address or the HTTPS proxy URL in **Server URL**. Review the list of four files and click **Publish meeting**.

To import the four Markdown files from an exported directory, run this example from `deploy/` and change the path, ID, and title. The script reads the token from the local file and keeps it out of the process arguments.

```sh
python3 - /path/to/export reference-50-min 'Sample call' <<'PY'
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

`GET /api/meetings` lists meetings and `GET /api/meetings/<id>` retrieves the four documents. Both accept the read or publishing token. `DELETE /api/meetings/<id>` requires the publishing token and removes the server copy. This leaves local meeting history and existing backups in place.

## Backup and restore

Create a consistent snapshot while the server is running. It contains the four documents for every published meeting. Run the command from `deploy/` and save the snapshot to a restricted directory outside the repository.

```sh
umask 077
snapshot_dir="$HOME/WhisperBuddy Backups"
mkdir -p "$snapshot_dir"
snapshot="$snapshot_dir/whisperbuddy-$(date +%F-%H%M%S).sqlite3"
docker compose exec -T whisperbuddy python storage.py backup > "$snapshot.tmp" && mv "$snapshot.tmp" "$snapshot"
```

Keep a protected copy of `.env` separately or create new credentials when restoring. To test a backup while leaving the active server available, restore to a fresh Compose project and start it on a different port.

```sh
docker compose -p whisperbuddy-restored build
docker compose -p whisperbuddy-restored run --no-deps --rm -T whisperbuddy \
  python storage.py restore < "$snapshot"
WHISPERBUDDY_PORT=8791 docker compose -p whisperbuddy-restored up -d --wait
```

At `http://127.0.0.1:8791/`, open a meeting, follow a citation, and download the Markdown files. The restore checks the schema version and SQLite integrity before making the archive available and requires an empty destination volume. Use a new project name for each exercise to get a new volume. Keep the original service project and volume. When finished, stop the test instance with `docker compose -p whisperbuddy-restored down`. This retains the restored volume so you can start it again later.

## Reproducible tests

From the repository root, run `python3 deploy/test_deployment.py`. The test uses a sample meeting, generates temporary credentials and ports, and starts two Compose projects with separate volumes. It checks authentication, publishing, update by ID, downloads, citations, container recreation, live backup, rejection of a damaged backup, restore to a new volume, and deletion of the published copy. It prints each result and duration as JSON, then removes the containers and volumes from both test projects.

To test the interface with Chromium, install Playwright in a temporary environment and run the same suite with `--browser`. Use `--screenshots` to capture desktop and mobile evidence.

```sh
archive_qa="$(mktemp -d)"
uv run --python 3.12 --with playwright==1.61.0 python -m playwright install chromium
uv run --python 3.12 --with playwright==1.61.0 python deploy/test_deployment.py \
  --browser --screenshots "$archive_qa" > "$archive_qa/results.jsonl"
cat "$archive_qa/results.jsonl"
```

The full suite should print eleven `passed` results, one per case. The temporary directory contains `archive-desktop.png`, `archive-mobile.png`, and `results.jsonl`. Read the log for timings in your environment.

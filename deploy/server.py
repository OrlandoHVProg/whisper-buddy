"""Private meeting archive for an authenticated, loopback-only deployment."""

import base64
import hmac
import json
import os
import re
from html import escape, unescape
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit

import storage


DOCUMENTS = {
    "transcripcion.md": "Transcripción",
    "acta.md": "Acta",
    "tickets.md": "Tickets",
    "brief-claude.md": "Brief para Claude",
}
MAX_UPLOAD = 12 * 1024 * 1024
MEETING_ID = re.compile(r"[A-Za-z0-9_-]{1,128}")
ANCHOR_ID = r"[A-Za-z0-9_-]{1,128}"
ANCHOR = re.compile(rf'<a id="({ANCHOR_ID})"></a>')
INLINE = re.compile(
    rf"\[(?P<label>(?:\\.|[^\[\]\\\n])+)\]\((?:\./)?(?P<file>[a-z.-]+)(?P<anchor>#{ANCHOR_ID})?\)"
    r"|\*\*(?P<strong>(?:\\.|[^*\\\n])+)\*\*"
    r"|`(?P<code>[^`\n]+)`"
)
ESCAPED = re.compile(r"\\([\\`*_\[\]#|~])")
BASE_DIR = Path(__file__).resolve().parent
ASSETS = {
    "/style.css": ((BASE_DIR / "style.css").read_bytes(), "text/css; charset=utf-8"),
    "/assets/dos-voces.png": ((BASE_DIR / "assets/dos-voces.png").read_bytes(), "image/png"),
    "/assets/instrument-sans.woff2": ((BASE_DIR / "assets/instrument-sans.woff2").read_bytes(), "font/woff2"),
}


def page(title, body):
    return f'''<!doctype html><html lang="es"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{escape(title)} · WhisperBuddy</title><link rel="stylesheet" href="/style.css">
</head><body><header><a class="archive-brand" href="/"><img alt="" width="28" height="28" src="/assets/dos-voces.png"><span>Whisper<span>Buddy</span></span></a></header><main>{body}</main></body></html>'''


def plain(text):
    return escape(unescape(ESCAPED.sub(r"\1", text)))


def inline(text, base):
    parts = []
    start = 0
    for match in INLINE.finditer(text):
        label, filename, anchor, strong, code = match.groups()
        if filename:
            if filename not in DOCUMENTS:
                continue
            formatted = f'<a href="{base}/{filename}{anchor or ""}">{plain(label)}</a>'
        elif strong is not None:
            formatted = f"<strong>{plain(strong)}</strong>"
        else:
            formatted = f"<code>{escape(code)}</code>"
        parts.extend((plain(text[start:match.start()]), formatted))
        start = match.end()
    parts.append(plain(text[start:]))
    return "".join(parts)


def render_document(markdown, base):
    content = []
    fenced = False
    list_type = None
    for line in markdown.splitlines():
        bullet = None if fenced else re.fullmatch(r"(-|\d+\.)\s+(.+)", line)
        next_type = ("ul" if bullet.group(1) == "-" else "ol") if bullet else None
        if next_type != list_type:
            if list_type:
                content.append(f"</{list_type}>")
            if next_type:
                content.append(f"<{next_type}>")
            list_type = next_type
        if bullet:
            content.append(f"<li>{inline(bullet.group(2), base)}</li>")
            continue
        if line.startswith("```"):
            content.append("</code></pre>" if fenced else "<pre><code>")
            fenced = not fenced
            continue
        if fenced:
            content.append(escape(line) + "\n")
            continue
        anchor = ANCHOR.fullmatch(line.strip())
        if anchor:
            content.append(f'<span class="anchor" id="{anchor.group(1)}"></span>')
            continue
        heading = re.fullmatch(r"(#{1,6})\s+(.+)", line)
        if heading:
            level = min(len(heading.group(1)) + 1, 6)
            content.append(f"<h{level}>{inline(heading.group(2), base)}</h{level}>")
        elif line == "---":
            content.append("<hr>")
        elif line.startswith("> "):
            content.append(f"<blockquote>{inline(line[2:], base)}</blockquote>")
        elif line:
            content.append(f'<p>{inline(line, base)}</p>')
    if list_type:
        content.append(f"</{list_type}>")
    if fenced:
        content.append("</code></pre>")
    return '<article aria-label="Contenido del documento">' + "".join(content) + "</article>"


def valid_meeting(meeting):
    if not isinstance(meeting, dict) or set(meeting) != {"id", "title", "documents"}:
        return False
    meeting_id, title, documents = meeting["id"], meeting["title"], meeting["documents"]
    return (
        isinstance(meeting_id, str) and MEETING_ID.fullmatch(meeting_id)
        and isinstance(title, str) and 0 < len(title.strip()) <= 300
        and isinstance(documents, dict) and documents.keys() == DOCUMENTS.keys()
        and all(isinstance(text, str) for text in documents.values())
    )


class ArchiveServer(ThreadingHTTPServer):
    request_queue_size = 32

    def __init__(self, address, publish_token, view_token):
        super().__init__(address, Request)
        self.publisher = b"Bearer " + publish_token
        self.viewer = b"Bearer " + view_token
        self.browser = b"Basic " + base64.b64encode(b"viewer:" + view_token)

    def get_request(self):
        connection, address = super().get_request()
        connection.settimeout(15)
        return connection, address


class Request(BaseHTTPRequestHandler):
    server_version = "WhisperBuddy"
    sys_version = ""

    def log_request(self, code="-", size="-"):
        self.log_message("%s %s", self.command, code)

    def reply(self, status, contents, content_type, headers=None):
        if isinstance(contents, str):
            contents = contents.encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(contents)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Security-Policy", "default-src 'none'; style-src 'self'; img-src 'self'; font-src 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        for key, value in (headers or {}).items():
            self.send_header(key, value)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(contents)

    def json_reply(self, status, data, headers=None):
        self.reply(status, json.dumps(data, ensure_ascii=False), "application/json; charset=utf-8", headers)

    def html_reply(self, title, body):
        self.reply(HTTPStatus.OK, page(title, body), "text/html; charset=utf-8")

    def authorize(self, api, write=False):
        credential = self.headers.get("Authorization", "").encode("utf-8")
        options = (self.server.publisher,) if write else (self.server.viewer, self.server.publisher)
        if not api:
            options = (self.server.browser,)
        if any(hmac.compare_digest(credential, option) for option in options):
            return True
        challenge = "Bearer" if api else 'Basic realm="WhisperBuddy", charset="UTF-8"'
        self.json_reply(HTTPStatus.UNAUTHORIZED, {"error": "Autenticación requerida"}, {"WWW-Authenticate": challenge})
        return False

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        url = urlsplit(self.path)
        if url.path == "/health":
            self.json_reply(HTTPStatus.OK, {"status": "ok"})
            return
        asset = ASSETS.get(url.path)
        if asset is not None:
            self.reply(HTTPStatus.OK, *asset)
            return
        api = url.path.startswith("/api/")
        if not self.authorize(api):
            return
        if url.path == "/":
            rows = storage.meetings()
            items = "".join(
                f'<li><a href="/meetings/{meeting_id}">{escape(title)}</a><time datetime="{updated}">{updated[:10]}</time></li>'
                for meeting_id, title, updated in rows
            )
            self.html_reply("Reuniones", '<h1>Reuniones</h1>' + (
                f'<ul class="meetings">{items}</ul>' if items else '<p>El archivo está vacío.</p>'
            ))
            return
        if url.path == "/api/meetings":
            self.json_reply(HTTPStatus.OK, {"meetings": [
                {"id": meeting_id, "title": title, "updatedAt": updated, "url": f"/meetings/{meeting_id}"}
                for meeting_id, title, updated in storage.meetings()
            ]})
            return
        parts = url.path.split("/")[1:]
        if not api and len(parts) in (2, 3) and parts[0] == "meetings" and MEETING_ID.fullmatch(parts[1]):
            self.show_meeting(parts[1], parts[2] if len(parts) == 3 else "acta.md", url.query == "download")
            return
        if api and len(parts) == 3 and parts[1] == "meetings" and MEETING_ID.fullmatch(parts[2]):
            record = storage.meeting(parts[2])
            if record is not None:
                title, documents = record
                self.json_reply(HTTPStatus.OK, {"id": parts[2], "title": title, "documents": documents})
                return
        self.not_found()

    def show_meeting(self, meeting_id, filename, download):
        if filename not in DOCUMENTS:
            self.not_found()
            return
        record = storage.meeting(meeting_id)
        if record is None:
            self.not_found()
            return
        title, documents = record
        document = documents[filename]
        if download:
            self.reply(HTTPStatus.OK, document, "text/markdown; charset=utf-8", {
                "Content-Disposition": f'attachment; filename="{filename}"',
            })
            return
        base = f"/meetings/{meeting_id}"
        navigation = []
        for name, label in DOCUMENTS.items():
            current = ' aria-current="page"' if name == filename else ""
            navigation.append(f'<a href="{base}/{name}"{current}>{label}</a>')
        links = "".join(navigation)
        body = f'''<h1>{escape(title)}</h1><nav aria-label="Documentos">{links}</nav>
<a class="download" href="{base}/{filename}?download">Descargar Markdown</a>
{render_document(document, base)}'''
        self.html_reply(title, body)

    def do_POST(self):
        if urlsplit(self.path).path != "/api/meetings":
            self.not_found()
            return
        if not self.authorize(api=True, write=True):
            return
        if self.headers.get_content_type() != "application/json":
            self.json_reply(HTTPStatus.UNSUPPORTED_MEDIA_TYPE, {"error": "Usa application/json"})
            return
        try:
            size = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            size = 0
        if not 0 < size <= MAX_UPLOAD:
            status = HTTPStatus.REQUEST_ENTITY_TOO_LARGE if size > MAX_UPLOAD else HTTPStatus.BAD_REQUEST
            self.json_reply(status, {"error": "Longitud inválida. El máximo es 12 MiB"})
            return
        try:
            payload = self.rfile.read(size)
            if len(payload) != size:
                raise ValueError("El cuerpo está incompleto")
            meeting = json.loads(payload.decode("utf-8"))
            if not valid_meeting(meeting):
                raise ValueError("Se requieren id, title y los cuatro documentos Markdown")
            meeting["title"] = meeting["title"].strip()
            json.dumps(meeting, ensure_ascii=False).encode("utf-8")
        except (ValueError, RecursionError):
            self.json_reply(HTTPStatus.BAD_REQUEST, {"error": "La reunión no tiene un formato válido"})
            return
        except TimeoutError:
            self.json_reply(HTTPStatus.REQUEST_TIMEOUT, {"error": "La carga excedió el tiempo de espera"})
            return
        created = storage.publish(meeting)
        url = f'/meetings/{meeting["id"]}'
        status = HTTPStatus.CREATED if created else HTTPStatus.OK
        self.json_reply(status, {"id": meeting["id"], "url": url}, {"Location": url})

    def do_DELETE(self):
        parts = urlsplit(self.path).path.split("/")
        if len(parts) != 4 or parts[1:3] != ["api", "meetings"] or not MEETING_ID.fullmatch(parts[3]):
            self.not_found()
            return
        if not self.authorize(api=True, write=True):
            return
        if storage.remove(parts[3]):
            self.json_reply(HTTPStatus.OK, {"id": parts[3]})
        else:
            self.not_found()

    def not_found(self):
        self.json_reply(HTTPStatus.NOT_FOUND, {"error": "No encontrado"})


def main():
    publish_token = os.environ.get("WHISPERBUDDY_PUBLISH_TOKEN", "").encode("utf-8")
    view_token = os.environ.get("WHISPERBUDDY_VIEW_TOKEN", "").encode("utf-8")
    if any(not re.fullmatch(rb"[A-Za-z0-9_-]{32,128}", token) for token in (publish_token, view_token)) or publish_token == view_token:
        raise SystemExit("Configura dos tokens distintos de 32 a 128 caracteres ASCII seguros")
    storage.initialize()
    with ArchiveServer(("0.0.0.0", 8790), publish_token, view_token) as archive:
        print("WhisperBuddy archive listening on port 8790", flush=True)
        archive.serve_forever()


if __name__ == "__main__":
    main()

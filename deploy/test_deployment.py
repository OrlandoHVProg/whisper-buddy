"""Run the private archive acceptance checks on two disposable Compose volumes."""

import base64
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
from time import perf_counter
from urllib.error import HTTPError
from urllib.request import ProxyHandler, Request, build_opener


HERE = Path(__file__).resolve().parent
SERVICE = "whisperbuddy"
OPENER = build_opener(ProxyHandler({}))
MEETING = {
    "id": "referencia-50-min",
    "title": "Llamada ficticia · 50 min",
    "documents": {
        "transcripcion.md": '# Transcripción\n\n<a id="turno-3"></a>\n\n**03:00** · Acordamos 30 días.\n\n22:00 · Propuesta de 90 días.\n\n<em>Etiqueta literal</em>\n',
        "acta.md": "# Acta\n\n- Aprobado: 30 días. [03:00](transcripcion.md#turno-3)\n",
        "tickets.md": "# Retain data for 30 days\n\n[Source](transcripcion.md#turno-3)\n",
        "brief-claude.md": "# Brief\n\nPropuesta pendiente: 90 días. [Acuerdo original](transcripcion.md#turno-3)\n",
    },
}


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


class Deployment:
    def __init__(self, environment, label):
        self.port = free_port()
        self.url = f"http://127.0.0.1:{self.port}"
        self.project = f"whisperbuddy-test-{secrets.token_hex(4)}-{label}"
        self.env = {**environment, "WHISPERBUDDY_PORT": str(self.port)}

    def compose(self, *args, data=None):
        result = subprocess.run(
            ["docker", "compose", "-f", str(HERE / "compose.yaml"), "-p", self.project, *args],
            env=self.env, input=data, capture_output=True, timeout=240, check=False,
        )
        if result.returncode:
            raise RuntimeError(result.stderr.decode("utf-8", errors="replace"))
        return result.stdout

    def request(self, route, expected, method="GET", body=None, auth=None, headers=None):
        headers = dict(headers or {})
        if auth is not None:
            headers["Authorization"] = auth
        if body is not None:
            headers.setdefault("Content-Type", "application/json")
            body = json.dumps(body).encode("utf-8")
        request = Request(self.url + route, method=method, headers=headers, data=body)
        try:
            response = OPENER.open(request, timeout=10)
        except HTTPError as error:
            response = error
        with response:
            assert response.status == expected, (route, response.status, expected)
            return response.read().decode("utf-8"), response.headers


def evidence(case, start, **details):
    print(json.dumps({"case": case, "result": "passed", "ms": round((perf_counter() - start) * 1000, 2), **details}, ensure_ascii=False), flush=True)


def verify_browser(deployment, token, screenshot_dir):
    from playwright.sync_api import sync_playwright

    started = perf_counter()
    with sync_playwright() as playwright, playwright.chromium.launch(headless=True) as browser:
        for name, viewport in (("desktop", {"width": 1280, "height": 840}), ("mobile", {"width": 390, "height": 844})):
            page = browser.new_page(
                viewport=viewport,
                color_scheme="dark" if name == "desktop" else "light",
                http_credentials={"username": "viewer", "password": token, "origin": deployment.url},
            )
            page.goto(deployment.url, wait_until="networkidle")
            assert page.locator(".archive-brand img").evaluate("image => image.complete && image.naturalWidth === 32")
            assert page.evaluate('async () => (await document.fonts.load(\'16px "Instrument Sans"\')).length === 1')
            page.get_by_role("link", name=MEETING["title"]).click()
            citation_start = perf_counter()
            page.get_by_role("link", name="03:00").click()
            assert page.url.endswith("/transcripcion.md#turno-3")
            assert page.locator(".anchor:target + *").inner_text() == "03:00 · Acordamos 30 días."
            assert page.locator(".anchor:target + * strong").inner_text() == "03:00"
            assert page.get_by_text("<em>Etiqueta literal</em>", exact=True).is_visible()
            assert page.evaluate("document.documentElement.scrollWidth === innerWidth")
            if screenshot_dir:
                page.screenshot(path=screenshot_dir / f"archive-{name}.png")
            evidence(f"browser-citation-{name}", citation_start, anchor="turno-3")
            with page.expect_download() as info:
                page.get_by_role("link", name="Descargar Markdown").click()
            assert info.value.suggested_filename == "transcripcion.md"
            page.close()
    evidence("browser-auth-navigation-download", started, viewports=2)


def verify(run_browser, screenshot_dir):
    pub_token, view_token = secrets.token_hex(32), secrets.token_hex(32)
    publisher = "Bearer " + pub_token
    viewer = "Bearer " + view_token
    browser = "Basic " + base64.b64encode(f"viewer:{view_token}".encode()).decode()
    environment = {**os.environ, "WHISPERBUDDY_PUBLISH_TOKEN": pub_token, "WHISPERBUDDY_VIEW_TOKEN": view_token}
    original = Deployment(environment, "source")
    restored = Deployment(environment, "restored")
    route = f'/api/meetings/{MEETING["id"]}'
    try:
        started = perf_counter()
        original.compose("up", "-d", "--build", "--wait")
        evidence("compose-build-start", started)

        started = perf_counter()
        _, challenge = original.request("/", 401)
        assert challenge["WWW-Authenticate"].startswith("Basic ")
        _, challenge = original.request("/api/meetings", 401)
        assert challenge["WWW-Authenticate"] == "Bearer"
        original.request("/api/meetings", 401, method="POST", body=MEETING, auth=viewer)
        original.request("/api/meetings", 401, auth="Bearer invalid-token")
        assert original.request("/", 200, auth=browser)[0].find("El archivo está vacío.") != -1
        evidence("auth-private-and-read-only", started, denied=4, admitted=1)

        started = perf_counter()
        original.request("/api/meetings", 400, method="POST", body={"id": "invalid"}, auth=publisher)
        body, location = original.request("/api/meetings", 201, method="POST", body=MEETING, auth=publisher)
        relative_url = json.loads(body)["url"]
        assert relative_url == location["Location"]
        assert json.loads(original.request(route, 200, auth=viewer)[0]) == MEETING
        evidence("publish-and-read", started, documents=len(MEETING["documents"]))

        started = perf_counter()
        original.request("/api/meetings", 200, method="POST", body=MEETING, auth=publisher)
        assert len(json.loads(original.request("/api/meetings", 200, auth=viewer)[0])["meetings"]) == 1
        assert 'href="' + relative_url + '/transcripcion.md#turno-3"' in original.request(relative_url, 200, auth=browser)[0]
        assert 'id="turno-3"' in original.request(relative_url + "/transcripcion.md", 200, auth=browser)[0]
        assert original.request(relative_url + "/transcripcion.md?download", 200, auth=browser)[0] == MEETING["documents"]["transcripcion.md"]
        evidence("idempotence-links-download", started)

        if run_browser:
            verify_browser(original, view_token, screenshot_dir)

        started = perf_counter()
        original.compose("up", "-d", "--force-recreate", "--wait")
        assert json.loads(original.request(route, 200, auth=viewer)[0]) == MEETING
        evidence("persistence-after-recreate", started)

        started = perf_counter()
        snapshot = original.compose("exec", "-T", SERVICE, "python", "storage.py", "backup")
        assert snapshot.startswith(b"SQLite format 3\x00")
        evidence("sqlite-live-backup", started, bytes=len(snapshot))

        started = perf_counter()
        restored.compose("build")
        try:
            restored.compose("run", "--no-deps", "--rm", "-T", SERVICE, "python", "storage.py", "restore", data=b"not a SQLite snapshot")
        except RuntimeError as error:
            assert "not a database" in str(error)
        else:
            raise AssertionError("Expected the restore to reject a damaged snapshot")
        restored.compose("run", "--no-deps", "--rm", "-T", SERVICE, "python", "storage.py", "restore", data=snapshot)
        restored.compose("up", "-d", "--wait")
        assert json.loads(restored.request(route, 200, auth=viewer)[0]) == MEETING
        evidence("restore-in-new-volume", started, documents=len(MEETING["documents"]), damaged_snapshot_rejected=True)

        started = perf_counter()
        restored.request(route, 401, method="DELETE", auth=viewer)
        restored.request(route, 200, method="DELETE", auth=publisher)
        restored.request(route, 404, auth=viewer)
        original.request(route, 200, auth=viewer)
        evidence("remove-shared-copy", started)
    finally:
        for deployment in (original, restored):
            deployment.compose("down", "--volumes")


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", action="store_true", help="also run Chromium checks using Playwright")
    parser.add_argument("--screenshots", type=Path, help="save browser evidence to this directory")
    args = parser.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    verify(args.browser, args.screenshots)

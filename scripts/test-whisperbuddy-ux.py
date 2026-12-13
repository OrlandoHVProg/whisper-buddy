#!/usr/bin/env python3
"""Exercise keyboard focus, feedback, and layout at the macOS minimum window size."""

import argparse
import json
import re
import runpy
from pathlib import Path
from time import perf_counter

from playwright.sync_api import expect, sync_playwright


LONG_TITLE = "Planificación de requisitos · " + "interoperabilidad-" * 10
PAUSED_TITLE = "Entrevista pausada de prueba"
LIBRARY_ERROR = "Error simulado al leer reuniones."
COPY_ERROR = "Portapapeles simulado no disponible."
EXPORT_ERROR = "Carpeta de destino simulada sin permiso."
PUBLISH_ERROR = "Servidor privado simulado no disponible."
PRIVATE_URL = "http://localhost:8080/private/synthetic-link"

MOCK_UX = r"""
({libraryError, copyError, exportError, publishError, privateUrl, loadLibrary}) => {
  const bridge = window.__TAURI_INTERNALS__;
  const invoke = bridge.invoke.bind(bridge);
  const transform = bridge.transformCallback.bind(bridge);
  const callbacks = new Map();
  const modelProgress = new Set();
  const controls = window.uxFixture = { copyError: false, exportError: false, publishError: false, copied: "" };
  controls.deletedAudio = [];
  controls.probes = [];
  controls.stops = 0;
  bridge.transformCallback = (callback, once) => {
    const id = transform(callback, once);
    callbacks.set(id, callback);
    return id;
  };
  Object.defineProperty(navigator, "clipboard", { value: { async writeText(text) {
    if (controls.copyError) throw new Error(copyError);
    controls.copied = text;
  } } });
  bridge.invoke = async (name, args) => {
    if (name === "wb_probe_audio") {
      controls.probes.push(args.options);
      return new Promise(resolve => { controls.finishProbe = resolve; });
    }
    if (name === "wb_stop_audio_probe") {
      controls.stops++;
      controls.finishProbe(null);
      return;
    }
    if (name === "wb_recording_info") return controls.deletedAudio.includes(args.meetingId)
      ? {files:0, bytes:0} : {files:2, bytes:19000000};
    if (name === "wb_delete_recordings") {
      controls.deletedAudio.push(args.meetingId);
      return;
    }
    if (name === "plugin:event|listen" && args.event === "model_download_progress") {
      modelProgress.add(args.handler);
    }
    if (name === "download_local_stt_model") {
      for (const id of modelProgress) callbacks.get(id)?.({event: "model_download_progress", id,
        payload: {engine: args.engine, model_id: args.modelId, percent: 42, status: "downloading"}});
      return;
    }
    if (name === "wb_list_meetings" && loadLibrary && !controls.initialListCompleted) {
      await new Promise((resolve) => { controls.releaseLibrary = resolve; });
      controls.initialListCompleted = true;
      throw new Error(libraryError);
    }
    if (name === "wb_publish") {
      if (controls.publishError) throw new Error(publishError);
      return privateUrl;
    }
    if (name === "wb_export" && controls.exportError) throw new Error(exportError);
    return invoke(name, args);
  };
}
"""


def fixture_data():
    started = 1794571200000
    finished = {
        "id": "ux-history", "title": LONG_TITLE, "createdAt": "2026-11-13T12:00:00Z",
        "endedAt": "2026-11-13T13:00:00Z", "profile": "meeting", "language": "auto",
    }
    paused = {
        "id": "ux-paused", "title": PAUSED_TITLE, "createdAt": "2026-11-14T12:00:00Z",
        "captureStartedMs": started, "profile": "interview", "language": "auto",
    }
    turn = {
        "id": "ux-turn", "startMs": 30000, "endMs": 32000, "channel": "mic",
        "speaker": "InterlocutorDeNombreMuyLargoSinEspacios", "language": "es",
        "text": "Conservar datos durante 30 días.", "originalText": "Texto original.",
        "status": "agreed", "summary": "Retención de 30 días.", "reviewed": True, "includeInTickets": True,
    }
    return {
        "meetings": [finished, paused], "segments": {"ux-history": [turn], "ux-paused": []},
        "gaps": {"ux-history": [], "ux-paused": []}, "documents": [], "screenshots": {},
        "whisperInstalled": False,
    }


def open_app(browser, mock, url, load_library=False):
    page = browser.new_page(locale="es-ES", viewport={"width": 760, "height": 580})
    config = {"libraryError": LIBRARY_ERROR, "copyError": COPY_ERROR, "exportError": EXPORT_ERROR, "publishError": PUBLISH_ERROR,
              "privateUrl": PRIVATE_URL, "loadLibrary": load_library}
    page.add_init_script(
        f"sessionStorage.setItem('wb-fixture', JSON.stringify({json.dumps(fixture_data())}));"
        f"({mock})({{turns: [], controls: []}});"
        f"({MOCK_UX})({json.dumps(config)});"
    )
    page.goto(url, wait_until="networkidle")
    return page


def fits_window(page):
    assert page.evaluate("""() => {
      const root = document.documentElement;
      return root.scrollWidth <= innerWidth + 1 && root.scrollHeight <= innerHeight + 1;
    }""")
    dialog = page.locator("dialog[open]")
    if dialog.count():
        assert dialog.evaluate("element => element.scrollWidth <= element.clientWidth + 1")


def screenshot(page, artifacts, name):
    if artifacts:
        artifacts.mkdir(parents=True, exist_ok=True)
        page.screenshot(path=artifacts / f"{name}.png")


def check_library(browser, mock, url, artifacts, results, check):
    page = open_app(browser, mock, url, load_library=True)
    try:
        start = perf_counter()
        expect(page.get_by_role("status").filter(has_text=re.compile(r"Cargando", re.I))).to_be_visible()
        expect(page.get_by_text("Aún no hay reuniones", exact=True)).not_to_be_visible()
        screenshot(page, artifacts, "library-loading")
        page.wait_for_function("typeof uxFixture.releaseLibrary === 'function'")
        page.evaluate("uxFixture.releaseLibrary()")
        expect(page.get_by_role("alert").filter(has_text=LIBRARY_ERROR).first).to_be_visible()
        screenshot(page, artifacts, "library-error")
        page.get_by_role("button", name="Volver a intentar", exact=True).click()
        paused = page.get_by_role("button", name=re.compile(PAUSED_TITLE))
        expect(paused).to_contain_text(re.compile(r"Pausad[ao]"))
        check(results, "Historial en carga, error recuperable y estado de sesión pausada", start)

        start = perf_counter()
        search = page.get_by_label("Buscar reuniones", exact=True)
        search.fill("planificacion")
        expect(page.get_by_role("button", name=re.compile("Planificación de requisitos"))).to_be_visible()
        expect(paused).not_to_be_visible()
        search.fill("consulta sin coincidencia")
        expect(page.get_by_text("Sin reuniones que coincidan", exact=True)).to_be_visible()
        screenshot(page, artifacts, "library-no-results")
        page.get_by_role("button", name=re.compile(r"^(Limpiar|Borrar) búsqueda$")).first.click()
        expect(search).to_have_value("")
        expect(search).to_be_focused()
        expect(paused).to_be_visible()
        fits_window(page)
        screenshot(page, artifacts, "library-minimum")
        paused.click()
        expect(page.get_by_role("button", name="Reanudar", exact=True)).to_be_visible()
        assert not page.evaluate("fixture.calls.some(({name}) => name === 'wb_start_capture')")
        check(results, "Filtrado sin tildes, limpieza de búsqueda y reapertura sin capturar", start)
    finally:
        page.close()


def check_record(browser, mock, url, artifacts, results, check):
    page = open_app(browser, mock, url)
    try:
        start = perf_counter()
        page.get_by_role("button", name=re.compile("Planificación de requisitos")).click()
        expect(page.get_by_role("heading", name=LONG_TITLE)).to_be_visible()
        exports = page.get_by_role("button", name="Revisar y entregar", exact=True)
        expect(exports).to_be_enabled()
        fits_window(page)
        screenshot(page, artifacts, "history-minimum")
        review = page.get_by_role("button", name="Revisar intervención 00:30")
        review.focus()
        review.press("Enter")
        dialog = page.get_by_role("dialog", name=re.compile("Revisar intervención"))
        expect(dialog).to_be_visible()
        expect(dialog.get_by_role("textbox", name="Texto", exact=True)).to_be_focused()
        expect(dialog.get_by_role("button", name="Guardar corrección")).to_be_in_viewport(ratio=1)
        expect(dialog.get_by_label("Clasificación")).to_be_visible()
        fits_window(page)
        screenshot(page, artifacts, "review-minimum")
        page.keyboard.press("Escape")
        expect(dialog).not_to_be_visible()
        expect(review).to_be_focused()
        check(results, "Reunión con título largo y regreso de foco desde revisión", start)

        start = perf_counter()
        exports.focus()
        exports.press("Enter")
        page.get_by_role("button", name="Preparar entrega", exact=True).click()
        dialog = page.get_by_role("dialog", name="Entregables de la reunión")
        dialog.get_by_role("tab", name="Acta", exact=True).click()
        selected = dialog.get_by_role("heading", name="Acuerdos", exact=True)
        expect(selected).to_be_visible()
        page.evaluate("uxFixture.copyError = true")
        dialog.get_by_role("button", name=re.compile(r"^Copiar(?: Markdown)?$")).click()
        expect(dialog.get_by_role("alert").filter(has_text=COPY_ERROR)).to_be_visible()
        expect(selected).to_be_visible()
        page.evaluate("uxFixture.copyError = false")
        dialog.get_by_role("button", name=re.compile(r"^Copiar(?: Markdown)?$")).click()
        expect(dialog.get_by_role("status").filter(has_text=re.compile(r"copiad[oa]", re.I))).to_be_visible()
        assert "## Acuerdos" in page.evaluate("uxFixture.copied")
        screenshot(page, artifacts, "exports-minimum")
        dialog.get_by_role("tab", name="Tickets", exact=True).click()
        dialog.get_by_role("button", name="Copiar ticket con citas").click()
        copied = page.evaluate("uxFixture.copied")
        assert "Conservar datos durante 30 días." in copied and "transcripcion.md" not in copied
        dialog.get_by_role("tab", name="Acta", exact=True).click()
        page.evaluate("uxFixture.exportError = true")
        dialog.get_by_role("button", name="Guardar los cuatro").click()
        expect(dialog.get_by_role("alert").filter(has_text=EXPORT_ERROR)).to_be_visible()
        expect(selected).to_be_visible()
        check(results, "Copia y guardado Markdown conservan el entregable ante errores", start)

        start = perf_counter()
        dialog.get_by_role("button", name="Publicar en servidor privado").click()
        share = page.get_by_role("dialog", name="Publicar en servidor privado")
        expect(share.get_by_text(re.compile(r"credencial de lectura.*resto del archivo", re.I))).to_be_visible()
        page.evaluate("uxFixture.publishError = true")
        share.get_by_role("button", name="Publicar reunión").click()
        expect(share.get_by_role("alert").filter(has_text=PUBLISH_ERROR)).to_be_visible()
        screenshot(page, artifacts, "publish-error-minimum")
        page.evaluate("uxFixture.publishError = false")
        share.get_by_role("button", name="Publicar reunión").click()
        expect(share.get_by_role("textbox", name="Enlace de la reunión")).to_have_value(PRIVATE_URL)
        share.get_by_role("button", name="Volver a entregables").click()
        expect(selected).to_be_visible()
        page.keyboard.press("Escape")
        expect(dialog).not_to_be_visible()
        expect(exports).to_be_focused()
        check(results, "Publicación con error, reintento y vuelta al mismo entregable", start)
    finally:
        page.close()


def check_audio_probe(browser, mock, url, artifacts, results, check):
    page = open_app(browser, mock, url)
    try:
        start = perf_counter()
        page.get_by_role("button", name="Ajustes", exact=True).click()
        settings = page.get_by_role("dialog", name="Ajustes")
        probe = settings.get_by_role("button", name="Probar audio durante 10 s", exact=True)
        stop = settings.get_by_role("button", name="Detener prueba", exact=True)
        mic = settings.get_by_role("combobox", name="Micrófono", exact=True)
        probe.click()
        expect(stop).to_be_enabled()
        expect(mic).to_be_disabled()
        page.wait_for_function("uxFixture.probes.length === 1")
        screenshot(page, artifacts, "audio-probe")
        stop.click()
        expect(probe).to_be_enabled()
        expect(mic).to_be_enabled()
        assert page.evaluate("uxFixture.stops") == 1
        probe.click()
        page.wait_for_function("uxFixture.probes.length === 2")
        page.evaluate("uxFixture.finishProbe(['audible','quiet'])")
        expect(settings.get_by_role("status").filter(has_text="Micrófono · con sonido. Audio remoto · nivel bajo o silencio.")).to_be_visible()
        expect(probe).to_be_enabled()
        screenshot(page, artifacts, "audio-probe-results")
        assert page.evaluate("uxFixture.probes.every(options => !options.retainAudio)")
        assert not page.evaluate("fixture.calls.some(({name}) => ['wb_create_meeting','wb_start_capture','wb_ask'].includes(name))")
        check(results, "Detener y repetir la prueba local sin crear una reunión ni llamar al asistente", start)
    finally:
        page.close()


def check_recording_removal(browser, mock, url, artifacts, results, check):
    page = open_app(browser, mock, url)
    try:
        start = perf_counter()
        button = lambda name: page.get_by_role("button", name=name, exact=True)
        settings = page.get_by_role("dialog", name="Ajustes")
        delete = button("Borrar solo el audio")
        confirm = button("Confirmar borrado de audio")
        page.get_by_role("button", name=re.compile("Planificación de requisitos")).click()
        button("Ajustes").click()
        session = settings.get_by_role("tabpanel", name="Esta reunión")
        expect(session).to_be_visible()
        expect(session.get_by_text("Permisos de Gemini")).to_be_visible()
        expect(session.get_by_text("Sin archivos ni fuentes")).to_be_visible()
        expect(session.get_by_text("Micrófono")).not_to_be_attached()
        page.keyboard.press("Tab")
        expect(session).to_be_focused()
        expect(settings.get_by_role("tab", name="Publicación")).to_be_in_viewport(ratio=1)
        expect(settings.get_by_role("button", name="Actualizaciones")).to_be_in_viewport(ratio=1)
        audio = settings.get_by_role("tab", name="Audio", exact=True)
        audio.click()
        delete.press("Enter")
        expect(button("Cancelar")).to_be_focused()
        page.keyboard.press("Enter")
        expect(delete).to_be_focused()
        delete.click()
        expect(confirm).to_be_visible()
        page.keyboard.press("Escape")
        expect(settings).not_to_be_visible()
        button("Ajustes").click()
        audio.click()
        expect(delete).to_be_visible()
        expect(confirm).not_to_be_attached()
        delete.click()
        button("Cerrar").click()
        button("Reuniones").click()
        page.get_by_role("button", name=re.compile(PAUSED_TITLE)).click()
        button("Ajustes").click()
        expect(session.get_by_text("MacBook Pro Microphone")).to_be_visible()
        expect(session.get_by_text("gemma3:4b")).to_be_visible()
        assert session.evaluate("el => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight")
        screenshot(page, artifacts, "settings-session")
        audio.click()
        expect(delete).to_be_visible()
        expect(confirm).not_to_be_attached()
        assert page.evaluate("uxFixture.deletedAudio") == []
        delete.click()
        expect(button("Cancelar")).to_be_focused()
        screenshot(page, artifacts, "recording-removal")
        confirm.click()
        expect(settings.get_by_text("Audio eliminado. Conservas la transcripción.")).to_be_visible()
        assert page.evaluate("uxFixture.deletedAudio") == ["ux-paused"]
        check(results, "Cerrar Ajustes o cambiar de sesión descarta la confirmación de borrado de audio", start)
    finally:
        page.close()


def check_settings(browser, mock, url, artifacts, results, check):
    page = open_app(browser, mock, url)
    try:
        start = perf_counter()
        trigger = page.get_by_role("button", name="Ajustes", exact=True)
        trigger.focus()
        trigger.press("Enter")
        settings = page.get_by_role("dialog", name="Ajustes")
        expect(settings.get_by_role("heading", name=re.compile(r"Audio|Captura", re.I)).first).to_be_visible()
        tabs = settings.get_by_role("tablist")
        expect(tabs.get_by_role("tab")).to_have_count(5)
        audio = tabs.get_by_role("tab", name="Audio", exact=True)
        expect(audio).to_be_focused()
        expect(audio).to_have_accessible_description("Salida del sistema")
        audio.press("Shift+Tab")
        expect(settings.get_by_role("button", name="Cerrar", exact=True)).to_be_focused()
        page.keyboard.press("Tab")
        expect(audio).to_be_focused()
        audio.press("Tab")
        mic = settings.get_by_role("combobox", name="Micrófono", exact=True)
        expect(mic).to_be_focused()
        assert mic.evaluate("el => el.getBoundingClientRect().height >= 36")
        mic.press("Shift+Tab")
        expect(audio).to_be_focused()
        audio.press("ArrowDown")
        expect(tabs.get_by_role("tab", name="Transcripción", selected=True)).to_be_focused()
        page.keyboard.press("ArrowDown")
        expect(tabs.get_by_role("tab", name="Asistencia", selected=True)).to_be_focused()
        provider = settings.get_by_role("combobox", name="Configurar proveedor", exact=True)
        model = settings.get_by_label("Modelo de respuestas", exact=True)
        gemini_key = settings.get_by_label("Clave de Gemini", exact=True)
        provider.select_option("gemini_flash")
        expect(settings.get_by_role("button", name="Activar almacenamiento local cifrado")).to_be_in_viewport(ratio=1)
        assert settings.get_by_role("tabpanel").evaluate("el => el.scrollWidth <= el.clientWidth && el.scrollTop === 0")
        provider.select_option("ollama")
        expect(settings.get_by_text("Modelo para nuevas reuniones", exact=True)).to_be_visible()
        settings.get_by_text("Editar modelo", exact=True).click()
        expect(model).to_be_visible()
        expect(gemini_key).not_to_be_visible()
        for remote_provider in ("gemini_flash", "gemini_live"):
            provider.select_option(remote_provider)
            expect(model).to_be_visible()
            expect(gemini_key).to_be_visible()
            gemini_key.scroll_into_view_if_needed()
            screenshot(page, artifacts, "settings-" + remote_provider)
        provider.select_option("ollama")
        expect(gemini_key).not_to_be_visible()
        check(results, "Selector de proveedor, etiqueta de modelo común y campo de clave contextual", start)

        start = perf_counter()
        tabs.get_by_role("tab", name="Ventana e idioma").click()
        expect(settings.get_by_role("slider", name="Opacidad del fondo flotante")).to_be_in_viewport(ratio=1)
        screenshot(page, artifacts, "settings-window")
        tabs.get_by_role("tab", name="Publicación").click()
        expect(settings.get_by_label("Token de publicación")).to_be_in_viewport(ratio=1)
        screenshot(page, artifacts, "settings-publishing")
        tabs.get_by_role("tab", name="Transcripción").click()
        settings.get_by_role("combobox", name="Modelo de transcripción").select_option("whisper-turbo")
        settings.get_by_role("button", name="Descargar modelo").click()
        progress = settings.get_by_role("progressbar")
        expect(progress).to_be_in_viewport(ratio=1)
        value = progress.get_attribute("value") or progress.get_attribute("aria-valuenow")
        assert value == "42"
        expect(settings.get_by_role("button", name="Cancelar descarga")).to_be_visible()
        fits_window(page)
        screenshot(page, artifacts, "settings-progress-minimum")
        page.keyboard.press("Escape")
        expect(settings).not_to_be_visible()
        expect(trigger).to_be_focused()
        check(results, "Ajustes a 760 × 580, progreso de descarga y retorno de foco", start)
    finally:
        page.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:5173")
    parser.add_argument("--artifacts", type=Path)
    args = parser.parse_args()
    harness = runpy.run_path(str(Path(__file__).with_name("test-whisperbuddy-ui.py")))
    results = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="chrome", headless=True)
        try:
            for run in (check_library, check_record, check_settings, check_audio_probe, check_recording_removal):
                run(browser, harness["MOCK"], args.url, args.artifacts, results, harness["check"])
        finally:
            browser.close()
    if args.artifacts:
        output = {"environment": "Chromium real / IPC Tauri simulado", "results": results}
        (args.artifacts / "ux-minimum.json").write_text(json.dumps(output, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()

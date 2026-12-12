#!/usr/bin/env python3
"""Check the review and export of a completed meeting in Chromium with simulated IPC."""

import argparse
import json
from pathlib import Path
import runpy
from time import perf_counter

from playwright.sync_api import expect, sync_playwright


CURRENT = "Aster · recopilación de acuerdos"
ARCHIVED = "Cobre · cierre anterior"
CURRENT_ID = "summary-current"
ARCHIVED_ID = "summary-archived"
EXPORT_ERROR = "El destino simulado no permite guardar."
PROVIDER_ERROR = "Proveedor simulado sin conexión."
DRAFT = """# Aster · recopilación de acuerdos

## Acuerdos

- Conservar los recibos 30 días. [03:00](#wb-segment-aster-decision)

## Propuestas pendientes

- Ampliar la retención a 90 días. [48:10](#wb-segment-aster-proposal)
"""
REVIEWED = DRAFT.replace("Conservar los recibos 30 días.", "Lucía confirmó 30 días para conservar los recibos.")
ARCHIVED_DRAFT = "# Cobre · cierre anterior\n\nEntrega confirmada para el viernes.\n"
FALLBACK_DRAFT = "# Cobre · borrador de respaldo\n\nEntrega confirmada para el viernes.\n"

MOCK_SUMMARY = r"""
({draft, archivedDraft, fallbackDraft, currentId, archivedId, exportError, providerError}) => {
  const {state, calls} = window.fixture;
  const bridge = window.__TAURI_INTERNALS__;
  const invoke = bridge.invoke.bind(bridge);
  const drafts = JSON.parse(localStorage.getItem("wb-summary-fixture") ?? "{}");
  const controls = window.summaryFixture = {cancel: false, exportError: false, providerError: false, fallback: false};
  const formats = {
    pdf: "/fixtures/Resumen de Aster.pdf",
    markdown: "/fixtures/Resumen de Aster.md",
    obsidian: "/fixtures/Notas/Reuniones/Resumen de Aster.md",
  };
  const commands = {
    wb_summary_draft: ({meetingId}) => {
      const current = drafts[meetingId] ?? {markdown: null, previous: null};
      const revision = "r" + (state.revisions?.[meetingId] ?? 1);
      return {...current, revision, needsReview: !!current.markdown && current.approvedRevision !== revision};
    },
    wb_save_summary_draft: ({meetingId, markdown, preservePrevious, reviewRevision}) => {
      const current = drafts[meetingId];
      const previous = preservePrevious && markdown !== current?.markdown ? current?.markdown : current?.previous;
      drafts[meetingId] = {markdown, previous: previous ?? null, approvedRevision: reviewRevision};
      localStorage.setItem("wb-summary-fixture", JSON.stringify(drafts));
    },
    wb_generate_summary: ({meetingId, provider, allowRemote}) => {
      if (!state.meetings.find((meeting) => meeting.id === meetingId)?.endedAt) {
        throw new Error("La reunión todavía está en curso.");
      }
      if (provider === "gemini_flash" && !allowRemote) throw new Error("Falta autorizar el envío.");
      if (controls.providerError) throw new Error(providerError);
      if (controls.fallback) return {markdown:fallbackDraft, blocks:4, fallbackBlocks:2, suggested:1, synthesisFallback:true};
      if (meetingId === currentId) return {markdown: draft, blocks:0, fallbackBlocks:0, suggested:0};
      if (meetingId === archivedId) return {markdown: archivedDraft, blocks:0, fallbackBlocks:0, suggested:0};
      throw new Error("Reunión inesperada en la prueba.");
    },
    wb_export_summary: ({meetingId, format, markdown}) => {
      if (!formats[format] || markdown !== drafts[meetingId]?.markdown) throw new Error("Exportación inesperada en la prueba.");
      if (controls.cancel) return null;
      if (controls.exportError) throw new Error(exportError);
      return formats[format];
    },
  };
  bridge.invoke = async (name, args) => {
    if (!(name in commands)) return invoke(name, args);
    calls.push({name, args: structuredClone(args)});
    return commands[name](args);
  };
}
"""


def fixture_data():
    common = {"profile": "meeting", "language": "auto", "createdAt": "2026-11-13T12:00:00Z"}
    return {
        "meetings": [
            {"id": CURRENT_ID, "title": CURRENT, **common},
            {"id": ARCHIVED_ID, "title": ARCHIVED, "endedAt": "2026-11-13T12:50:00Z", **common},
        ],
        "segments": {
            CURRENT_ID: [
                {"id": "aster-decision", "startMs": 180000, "endMs": 184000, "channel": "mic", "language": "es",
                 "text": "Acordamos conservar los recibos 30 días.", "status": "agreed", "reviewed": True},
                {"id": "aster-proposal", "startMs": 2890000, "endMs": 2895000, "channel": "system", "language": "en",
                 "text": "Could we increase retention to 90 days?", "status": "proposed", "reviewed": True},
            ],
            ARCHIVED_ID: [
                {"id": "cobre-decision", "startMs": 30000, "endMs": 32000, "channel": "mic", "language": "es",
                 "text": "Acordamos entregar el viernes.", "status": "agreed", "reviewed": True},
            ],
        },
        "gaps": {CURRENT_ID: [], ARCHIVED_ID: []},
        "documents": [], "screenshots": {}, "ultraInstalled": True,
    }


def exercise(page, url, results, check, artifacts):
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_default_timeout(8000)
    page.goto(url, wait_until="networkidle")
    dialog = page.get_by_role("dialog", name="Revisar y entregar")
    summary = page.get_by_role("button", name="Revisar y entregar", exact=True)
    draft_tab = dialog.get_by_role("button", name="Resumen", exact=True)
    generate = dialog.get_by_role("button", name="Generar borrador", exact=True)
    provider = dialog.get_by_role("combobox", name="Procesar con", exact=True)
    consent = dialog.get_by_role("checkbox", name="Enviar toda la transcripción a Gemini para este resumen", exact=True)
    editor = dialog.get_by_role("textbox", name="Resumen en Markdown")
    close = dialog.get_by_role("button", name="Cerrar", exact=True)

    def meeting(title):
        page.locator(".library-entry").filter(has=page.get_by_text(title, exact=True)).get_by_role("button", name=title).click()
        expect(page.get_by_role("heading", name=title, exact=True)).to_be_visible()

    def calls(command):
        return page.evaluate("command => fixture.calls.filter(({name}) => name === command).map(({args}) => args)", command)

    def edit_view():
        if not editor.is_visible():
            dialog.get_by_text("Editar", exact=True).click()
        return editor

    def check_width():
        assert dialog.evaluate("el => el.scrollWidth <= el.clientWidth + 1")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 1")

    start = perf_counter()
    meeting(CURRENT)
    expect(summary).to_have_count(0)
    page.get_by_role("button", name="Iniciar captura", exact=True).click()
    toolbar = page.get_by_role("group", name="Controles de la reunión")
    expect(toolbar).to_be_visible()
    expect(summary).to_have_count(0)
    toolbar.get_by_role("button", name="Terminar", exact=True).click()
    toolbar.get_by_role("button", name="Confirmar fin", exact=True).click()
    expect(summary).to_be_visible()
    expect(dialog).not_to_be_visible()
    assert calls("wb_end_capture") == [{"meetingId": CURRENT_ID}]
    assert not calls("wb_generate_summary")
    summary.press("Enter")
    expect(dialog).to_be_visible()
    expect(dialog.get_by_role("button", name="Preparar entrega")).to_be_enabled()
    expect(dialog.get_by_role("button", name="Asuntos", pressed=True)).to_be_visible()
    if artifacts:
        page.screenshot(path=artifacts / "topics-minimum.png")
    draft_tab.click()
    expect(provider).to_have_value("ollama")
    provider.select_option("local")
    expect(consent).not_to_be_visible()
    assert not calls("wb_generate_summary")
    check_width()
    check(results, "Finalizar habilita Resumen y deja la generación por decisión del usuario", start)

    start = perf_counter()
    generate.click()
    expect(edit_view()).to_have_value(DRAFT)
    request, = calls("wb_generate_summary")
    assert request["meetingId"] == CURRENT_ID and request["provider"] == "local" and not request["allowRemote"]
    edit_view().fill(REVIEWED)
    dialog.get_by_text("Vista previa", exact=True).click()
    expect(dialog.get_by_role("heading", name="Acuerdos", exact=True)).to_be_visible()
    expect(dialog.get_by_role("heading", name="Propuestas pendientes", exact=True)).to_be_visible()
    expect(dialog.get_by_text("Lucía confirmó 30 días para conservar los recibos.", exact=False)).to_be_visible()
    check_width()
    if artifacts:
        page.screenshot(path=artifacts / "summary-review-minimum.png")
    check(results, "El borrador local se revisa y previsualiza con los acuerdos y propuestas separados", start)

    start = perf_counter()
    unsafe_markdown = "\n[Enlace externo](https://example.invalid) ![Imagen externa](https://example.invalid/image.png)\n"
    edit_view().fill(REVIEWED + unsafe_markdown)
    dialog.get_by_text("Vista previa", exact=True).click()
    expect(dialog.get_by_text("Enlace externo", exact=True)).to_be_visible()
    expect(dialog.get_by_role("link", name="Enlace externo")).to_have_count(0)
    expect(dialog.get_by_role("img", name="Imagen externa")).to_have_count(0)
    dialog.get_by_role("button", name="03:00", exact=True).click()
    return_to_summary = page.get_by_role("button", name="Volver al resumen", exact=True)
    expect(return_to_summary).to_be_visible()
    if artifacts:
        page.screenshot(path=artifacts / "summary-citation.png")
    return_to_summary.click()
    expect(dialog.get_by_role("button", name="03:00", exact=True)).to_be_focused()
    reviewed = dialog.get_by_role("button", name="Marcar como revisado")
    reviewed.click()
    expect(reviewed).not_to_be_visible()
    dialog.get_by_role("button", name="03:00", exact=True).click()
    page.get_by_role("button", name="Corregir la decisión").click()
    correction = page.get_by_role("dialog", name="Revisar intervención · 03:00")
    correction.get_by_role("textbox", name="Texto", exact=True).fill("Acordamos conservar los recibos 15 días.")
    correction.get_by_role("button", name="Guardar corrección").click()
    expect(correction).not_to_be_visible()
    assert not calls("wb_review_segment")[-1]["review"]["confirm"]
    expect(reviewed).to_be_visible()
    expect(edit_view()).to_have_value(REVIEWED + unsafe_markdown)
    edit_view().fill(REVIEWED)
    check(results, "Una cita verificable abre la intervención y guarda la edición. La vista previa neutraliza enlaces e imágenes externas", start)

    start = perf_counter()
    dialog.get_by_text("Exportar", exact=True).click()
    pdf = dialog.get_by_role("button", name="Guardar PDF", exact=True)
    page.evaluate("summaryFixture.cancel = true")
    pdf.click()
    expect(pdf).to_be_enabled()
    expect(dialog.get_by_text("Guardado en", exact=False)).not_to_be_visible()
    expect(edit_view()).to_have_value(REVIEWED)
    page.evaluate("summaryFixture.cancel = false; summaryFixture.exportError = true")
    pdf.click()
    expect(dialog.get_by_role("alert")).to_contain_text(EXPORT_ERROR)
    expect(edit_view()).to_have_value(REVIEWED)
    page.evaluate("summaryFixture.exportError = false")
    destinations = [
        ("Guardar PDF", "pdf", "/fixtures/Resumen de Aster.pdf"),
        ("Guardar Markdown", "markdown", "/fixtures/Resumen de Aster.md"),
        ("Guardar nota en carpeta", "obsidian", "/fixtures/Notas/Reuniones/Resumen de Aster.md"),
    ]
    for label, _, destination in destinations:
        save = dialog.get_by_role("button", name=label, exact=True)
        save.click()
        expect(save).to_be_enabled()
        expect(dialog.get_by_role("alert")).not_to_be_visible()
        expect(dialog.get_by_role("status")).to_have_text(f"Guardado en {destination}")
    assert calls("wb_export_summary") == [
        {"meetingId": CURRENT_ID, "format": format_name, "markdown": REVIEWED}
        for format_name in ["pdf", "pdf"] + [format_name for _, format_name, _ in destinations]
    ]
    check(results, "Los tres destinos reciben el borrador revisado. Cancelar y reintentar conserva la edición", start)

    start = perf_counter()
    edit_view().fill(REVIEWED + "\nSeguimiento de Lucía.\n")
    close.click()
    expect(dialog).not_to_be_visible()
    expect(summary).to_be_focused()
    page.reload(wait_until="networkidle")
    meeting(CURRENT)
    summary.click()
    draft_tab.click()
    expect(edit_view()).to_have_value(REVIEWED + "\nSeguimiento de Lucía.\n")
    assert not calls("wb_generate_summary")
    close.click()
    page.get_by_role("button", name="Reuniones", exact=True).click()
    meeting(ARCHIVED)
    summary.click()
    draft_tab.click()
    expect(provider).to_have_value("ollama")
    provider.select_option("local")
    generate.click()
    expect(edit_view()).to_have_value(ARCHIVED_DRAFT)
    assert calls("wb_generate_summary")[-1]["meetingId"] == ARCHIVED_ID
    check(results, "La edición sobrevive a la reapertura y cada reunión conserva su borrador", start)

    start = perf_counter()
    dialog.get_by_role("button", name="Regenerar", exact=True).click()
    provider.select_option("ollama")
    expect(consent).not_to_be_visible()
    provider.select_option("gemini_flash")
    expect(consent).not_to_be_checked()
    expect(generate).to_be_disabled()
    assert len(calls("wb_generate_summary")) == 1
    page.evaluate("summaryFixture.providerError = true")
    consent.check()
    generate.click()
    expect(dialog.get_by_role("alert")).to_contain_text(PROVIDER_ERROR)
    expect(dialog.get_by_role("alert")).to_be_in_viewport(ratio=1)
    if artifacts:
        page.screenshot(path=artifacts / "summary-provider-error.png")
    expect(consent).not_to_be_checked()
    assert calls("wb_generate_summary")[-1]["allowRemote"] is True
    close.click()
    expect(dialog).not_to_be_visible()
    summary.click()
    draft_tab.click()
    expect(edit_view()).to_have_value(ARCHIVED_DRAFT)
    dialog.get_by_role("button", name="Regenerar", exact=True).click()
    provider.select_option("gemini_flash")
    expect(consent).not_to_be_checked()
    page.evaluate("summaryFixture.providerError = false")
    consent.check()
    generate.click()
    expect(edit_view()).to_have_value(ARCHIVED_DRAFT)
    requests = calls("wb_generate_summary")
    assert len(requests) == 3
    assert all(args["meetingId"] == ARCHIVED_ID and args["allowRemote"] is True for args in requests[-2:])
    assert all(args["provider"] == "gemini_flash" for args in requests[-2:])
    check(results, "El envío remoto exige consentimiento y se puede reintentar sin perder el borrador", start)

    start = perf_counter()
    edit_view().fill(ARCHIVED_DRAFT + "\nSeguimiento revisado.\n")
    dialog.get_by_role("button", name="Regenerar", exact=True).click()
    provider.select_option("ollama")
    page.evaluate("summaryFixture.fallback = true")
    generate.click()
    compare = page.get_by_role("dialog", name="Comparar borradores")
    expect(compare).to_contain_text("Seguimiento revisado.")
    if artifacts:
        page.screenshot(path=artifacts / "compare-drafts.png")
    compare.get_by_role("button", name="Usar nuevo borrador").click()
    expect(dialog.get_by_role("status")).to_have_text("Borrador listo. 1 punto por revisar.")
    expect(dialog.get_by_role("alert")).to_have_count(0)
    fallback = dialog.get_by_text("2 de 4 bloques", exact=False)
    expect(fallback).not_to_be_visible()
    dialog.get_by_text("Detalles del procesamiento", exact=True).click()
    expect(fallback).to_be_visible()
    expect(dialog.get_by_text("La síntesis se hizo con el respaldo local.")).to_be_visible()
    expect(edit_view()).to_have_value(FALLBACK_DRAFT)
    close.click()
    page.reload(wait_until="networkidle")
    meeting(ARCHIVED)
    summary.click()
    draft_tab.click()
    expect(edit_view()).to_have_value(FALLBACK_DRAFT)
    restore = dialog.get_by_role("button", name="Restaurar anterior", exact=True)
    restore.click()
    expect(dialog.get_by_role("status")).to_have_text("Borrador anterior restaurado.")
    expect(edit_view()).to_have_value(ARCHIVED_DRAFT + "\nSeguimiento revisado.\n")
    close.click()
    summary.click()
    draft_tab.click()
    expect(edit_view()).to_have_value(ARCHIVED_DRAFT + "\nSeguimiento revisado.\n")
    check(results, "Una regeneración parcial separa el respaldo del estado y conserva la revisión anterior tras reabrir", start)
    assert not errors, errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:5173")
    parser.add_argument("--artifacts", type=Path)
    args = parser.parse_args()
    if args.artifacts:
        args.artifacts.mkdir(parents=True, exist_ok=True)
    base = runpy.run_path(str(Path(__file__).with_name("test-whisperbuddy-ui.py")))
    config = {"draft": DRAFT, "archivedDraft": ARCHIVED_DRAFT, "fallbackDraft": FALLBACK_DRAFT, "currentId": CURRENT_ID, "archivedId": ARCHIVED_ID,
              "exportError": EXPORT_ERROR, "providerError": PROVIDER_ERROR}
    results = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="chrome", headless=True)
        try:
            page = browser.new_page(locale="es-ES", viewport={"width": 760, "height": 580})
            page.add_init_script(
                f"if (!sessionStorage.getItem('wb-fixture')) sessionStorage.setItem('wb-fixture', JSON.stringify({json.dumps(fixture_data())}));"
                f"({base['MOCK']})({{turns:[], controls:[]}});"
                f"({MOCK_SUMMARY})({json.dumps(config, ensure_ascii=False)})"
            )
            exercise(page, args.url, results, base["check"], args.artifacts)
        finally:
            browser.close()
    if args.artifacts:
        report = {"environment": "Chromium real / puente Tauri y modelos simulados", "results": results}
        (args.artifacts / "summary-ui.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Check meeting history and capture privacy in Chromium with a simulated Tauri bridge."""

import argparse
import json
from pathlib import Path
import re
import runpy
from time import perf_counter

from playwright.sync_api import expect, sync_playwright


ORIGINAL = "Proyecto Aster · reunión inicial"
SECOND = "Proyecto Aster · nueva sesión"
FOLLOW_UP = "Proyecto Aster · seguimiento"
CONTROL = "Proyecto distinto · reunión de control"
BRIEF = "Revisar retención y próximos pasos de Proyecto Aster."
QUESTION = "¿Qué fecha acordamos para la entrega de Aster?"
TURN = "Acordamos entregar el 23 de noviembre."

LIFECYCLE_MOCK = r"""
({original, control, brief, question, turn}) => {
  const {state, calls} = window.fixture;
  const bridge = window.__TAURI_INTERNALS__;
  const invoke = bridge.invoke;
  const links = JSON.parse(sessionStorage.getItem("wb-lifecycle-local-fixtures") ?? "[]");
  let calendarEvents;
  const meeting = (id) => state.meetings.find((item) => item.id === id);
  const persist = () => {
    sessionStorage.setItem("wb-fixture", JSON.stringify(state));
    sessionStorage.setItem("wb-lifecycle-local-fixtures", JSON.stringify(links));
  };
  const createdAt = "2026-11-14T12:00:00Z";
  const endedAt = "2026-11-14T12:30:00Z";
  const originalId = "aster-source";
  const controlId = "other-control";
  const sharedSource = {id:"profile-shared", label:"Biblioteca del perfil", path:"/fixtures/Perfil",
    kind:"obsidian", scope:{kind:"profile", id:"meeting"}, allowGemini:false, wholeFiles:false, files:1};
  const localSource = {id:"aster-repo", label:"aster-repo", path:"/fixtures/aster-repo",
    kind:"git", scope:{kind:"meeting", id:originalId}, allowGemini:true, wholeFiles:true, files:1};
  const privateSource = {id:"aster-private", label:"Nota privada de Aster", path:"/fixtures/aster-private.md",
    kind:"obsidian", scope:{kind:"meeting", id:originalId}, allowGemini:false, wholeFiles:false, files:1};
  const sourceTurn = {id:"aster-decision", startMs:198000, endMs:202000, channel:"mic", language:"es",
    speaker:"Lucía", text:turn, originalText:turn, reviewed:true, status:"agreed"};

  if (!sessionStorage.getItem("wb-lifecycle-seeded")) {
    state.meetings.push(
      {id:originalId, title:original, brief, language:"en", profile:"meeting", createdAt, endedAt, calendarEvent:"prior-calendar"},
      {id:controlId, title:control, language:"auto", profile:"meeting", createdAt, endedAt},
    );
    state.segments[originalId] = [sourceTurn];
    state.segments[controlId] = [];
    state.gaps[originalId] = [];
    state.gaps[controlId] = [];
    state.whisperTurboInstalled = true;
    state.documents.push(
      {id:"original-pdf", name:"Criterios de Aster.pdf", meetingId:originalId, pages:[{page:1,text:"Criterios de prueba.",ocr:false}], pageCount:1, ocrPages:0},
      {id:"excluded-pdf", name:"Borrador de Aster.pdf", meetingId:originalId, pages:[{page:1,text:"Borrador.",ocr:false}], pageCount:1, ocrPages:0},
      {id:"profile-pdf", name:"Guía del perfil.pdf", profile:"meeting", pages:[{page:1,text:"Documento compartido.",ocr:false}], pageCount:1, ocrPages:0},
    );
    links.push(localSource, privateSource, sharedSource);
    persist();
    sessionStorage.setItem("wb-lifecycle-seeded", "true");
  }

  bridge.invoke = async (name, args) => {
    if (name === "wb_calendar_events" && calendarEvents) {
      calls.push({name, args:structuredClone(args)});
      return {access:"granted", events:structuredClone(calendarEvents)};
    }
    if (name === "wb_get_window_privacy") {
      return JSON.parse(localStorage.getItem("wb-lifecycle-window-privacy") ?? "true");
    }
    if (name === "wb_set_window_privacy") {
      calls.push({name, args:structuredClone(args)});
      if (sessionStorage.getItem("wb-fail-window-privacy")) {
        sessionStorage.removeItem("wb-fail-window-privacy");
        throw new Error("Error simulado al guardar la privacidad.");
      }
      localStorage.setItem("wb-lifecycle-window-privacy", JSON.stringify(args.enabled));
      return;
    }
    if (name === "wb_create_meeting") {
      calls.push({name, args:structuredClone(args)});
      const {sourceMeetingId, reuseDocumentIds, usePreviousContext, allowPreviousContextInGemini, ...metadata} = args;
      if (sourceMeetingId && !meeting(sourceMeetingId)) throw new Error("La reunión de origen se ha borrado.");
      const selectedDocs = [...new Set(reuseDocumentIds ?? [])].map((id) =>
        state.documents.find((doc) => doc.id === id && doc.meetingId === sourceMeetingId));
      if (selectedDocs.some((document) => !document)) throw new Error("Referencia no disponible en la reunión de origen.");
      const event = metadata.calendarEvent && JSON.parse(metadata.calendarEvent);
      if (event?.occurrenceKey && state.meetings.some(({calendarOccurrence}) => calendarOccurrence === event.occurrenceKey)) {
        throw new Error("Ya hay una sesión para este evento. Ábrela desde Calendario");
      }
      const parent = meeting(sourceMeetingId);
      const series = event?.seriesKey && state.meetings.find(({calendarSeries}) => calendarSeries === event.seriesKey);
      const created = {id:crypto.randomUUID(), createdAt, ...metadata, previousMeetingId:sourceMeetingId,
        seriesId:series?.seriesId ?? (parent && (parent.seriesId ?? parent.id)) ?? event?.seriesKey,
        seriesTitle:series?.seriesTitle ?? (parent && (parent.seriesTitle ?? parent.title)) ?? (event?.seriesKey && event.title),
        calendarOccurrence:event?.occurrenceKey, calendarSeries:event?.seriesKey,
        usePreviousContext:!!usePreviousContext, allowPreviousContextInGemini:!!allowPreviousContextInGemini};
      state.meetings.unshift(created);
      state.segments[created.id] = [];
      state.gaps[created.id] = [];
      for (const doc of selectedDocs) {
        state.documents.push({...structuredClone(doc), id:crypto.randomUUID(), meetingId:created.id});
      }
      persist();
      return structuredClone(created);
    }
    if (name === "wb_delete_meeting") {
      calls.push({name, args:structuredClone(args)});
      const {meetingId} = args;
      const failure = sessionStorage.getItem("wb-delete-fail");
      sessionStorage.removeItem("wb-delete-fail");
      if (failure === "before") throw new Error("No se pudo borrar la reunión");
      state.meetings = state.meetings.filter((item) => item.id !== meetingId);
      state.documents = state.documents.filter((doc) => doc.meetingId !== meetingId);
      delete state.segments[meetingId];
      delete state.gaps[meetingId];
      delete state.screenshots[meetingId];
      for (let i = links.length - 1; i >= 0; i--) {
        if (links[i].scope.kind === "meeting" && links[i].scope.id === meetingId) links.splice(i, 1);
      }
      for (const child of state.meetings) {
        if (child.previousMeetingId === meetingId) child.previousMeetingId = null;
      }
      persist();
      if (failure === "after") throw new Error("La reunión ya se borró del historial. Sus archivos se limpiarán al abrir la app.");
      return;
    }
    if (name === "wb_local_context_list") {
      calls.push({name, args:structuredClone(args)});
      const {meetingId, profile} = args;
      return structuredClone(links.filter(({scope}) => scope.kind === "meeting" ? scope.id === meetingId
        : scope.id === (profile ?? meeting(meetingId)?.profile)));
    }
    if (name === "wb_local_context_unlink") {
      calls.push({name, args:structuredClone(args)});
      const index = links.findIndex(({id}) => id === args.sourceId);
      if (index >= 0) links.splice(index, 1);
      persist();
      return;
    }
    if (name === "wb_local_context_link") {
      calls.push({name, args:structuredClone(args)});
      const {source} = args;
      const original = [localSource, privateSource].find(({path}) => source.path === path);
      if (!original) throw new Error("Ruta de fixture inesperada.");
      const link = {...original, id:crypto.randomUUID(), ...source,
        scope:source.meetingId ? {kind:"meeting", id:source.meetingId} : {kind:"profile", id:source.profile}};
      links.push(link);
      persist();
      return structuredClone(link);
    }
    if (name === "wb_ask" && args.ask.question === question) {
      calls.push({name, args:structuredClone(args)});
      const {meetingId, provider} = args.ask;
      const current = meeting(meetingId);
      const previous = meeting(current?.previousMeetingId);
      const cloud = provider === "gemini_flash" || provider === "gemini_live";
      const canUsePrevious = previous && current.usePreviousContext && (!cloud || current.allowPreviousContextInGemini);
      const sources = canUsePrevious ? [{
        kind:"transcript", id:sourceTurn.id, text:sourceTurn.text, startMs:sourceTurn.startMs,
        speaker:sourceTurn.speaker, meetingId:previous.id, meetingTitle:previous.title,
      }] : [];
      return {text:canUsePrevious ? turn : "Sin contexto anterior autorizado.",
        sources, provider, model:"simulado", elapsedMs:30};
    }
    return invoke(name, args);
  };
  window.lifecycleFixture = {links, setCalendarEvents: (events) => { calendarEvents = events; }};
}
"""


def run(page, url, results, check, capture):
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_default_timeout(8000)
    page.goto(url, wait_until="networkidle")
    library_heading = page.get_by_role("heading", name="Reuniones", exact=True)
    expect(library_heading).to_have_class("visually-hidden")
    meeting_count = page.locator(".library-tools").get_by_role("status")
    expect(meeting_count).to_have_text("2 reuniones")

    def row(title):
        return page.locator(".library-entry").filter(
            has=page.get_by_role("button", name=re.compile(re.escape(title) + r" · "))
        )

    def button(name):
        return page.get_by_role("button", name=name, exact=True)

    def series_toggle(title):
        return page.locator(".library-list button[aria-expanded][aria-controls]").and_(
            page.get_by_role("button", name=re.compile(r"^" + re.escape(title)))
        )

    def session_action(title, name):
        row(title).get_by_role("button", name=name, exact=True).click()

    def home():
        button("Reuniones").click()
        expect(library_heading).to_be_focused()

    def setup_from_original():
        session_action(ORIGINAL, "Preparar otra sesión")
        setup = page.get_by_role("dialog", name="Preparar otra sesión")
        expect(setup.get_by_label("Contexto o preparación")).to_have_value(BRIEF)
        expect(setup.get_by_label("Nombre", exact=True)).to_have_value(re.compile("Proyecto Aster"))
        expect(setup.get_by_text("Criterios de Aster.pdf", exact=True)).to_be_visible()
        expect(setup.get_by_text("Borrador de Aster.pdf", exact=True)).to_be_visible()
        expect(setup.get_by_role("button", name="Cambiar evento")).to_have_count(0)
        context = setup.get_by_label("Usar la conversación anterior como contexto")
        expect(context).not_to_be_checked()
        return setup

    def create(setup, title):
        setup.get_by_label("Nombre", exact=True).fill(title)
        setup.get_by_role("button", name="Continuar").click()
        expect(setup.get_by_label("Idioma de transcripción")).to_have_value("en")
        setup.get_by_label("Proveedor de respuestas").select_option("ollama")
        setup.get_by_role("button", name="Crear reunión", exact=True).click()
        expect(page.get_by_role("heading", name=title, exact=True)).to_be_visible()
        return page.evaluate(
            "fixture.calls.filter(({name}) => name === 'wb_create_meeting').at(-1).args"
        )

    def ask():
        page.get_by_label("Pregunta para el asistente").fill(QUESTION)
        button("Enviar pregunta").click()

    def loaded_icon(selector, size=128):
        icon = page.locator(selector).first
        expect(icon).to_be_visible()
        source, width, height = icon.evaluate(
            "async (image) => { await image.decode(); return [image.src, image.naturalWidth, image.naturalHeight]; }"
        )
        assert width == height == size, (source, width, height)
        return source

    start = perf_counter()
    brand = loaded_icon("img.brand-icon")
    search = page.get_by_role("searchbox", name="Buscar reuniones")
    search.fill("ninguna reunión coincide con este texto de prueba")
    expect(page.get_by_text("Sin reuniones que coincidan", exact=True)).to_be_visible()
    expect(meeting_count).to_have_text("0 reuniones")
    button("Limpiar búsqueda").click()
    expect(search).to_have_value("")
    expect(meeting_count).to_have_text("2 reuniones")
    expect(search).to_be_focused()
    expect(page.locator("img.library-row-icon")).to_have_count(0)
    favicon = page.locator("link[rel=icon]")
    expect(favicon).to_have_attribute("type", "image/png")
    assert favicon.evaluate("""async (link) => {
      const image = new Image();
      image.src = link.href;
      await image.decode();
      return image.naturalWidth === 32 && image.naturalHeight === 32;
    }""")
    check(results, "Dos voces identifica el historial y el favicon, y la búsqueda vacía permite volver a la lista", start)

    start = perf_counter()
    add_session = row(ORIGINAL).get_by_role("button", name="Preparar otra sesión", exact=True)
    delete_session = row(ORIGINAL).get_by_role("button", name="Borrar la sesión", exact=True)
    expect(add_session).to_be_visible()
    expect(add_session).to_have_attribute("title", "Preparar otra sesión")
    expect(delete_session).to_have_attribute("title", "Borrar la sesión")
    expect(page.get_by_role("button", name="Acciones de la sesión", exact=True)).to_have_count(0)
    delete_session.press("Enter")
    confirmation = page.get_by_role("dialog")
    expect(confirmation).to_contain_text(ORIGINAL)
    expect(confirmation.get_by_role("button", name="Cancelar", exact=True)).to_be_focused()
    capture("delete-confirmation")
    confirmation.get_by_role("button", name="Cancelar", exact=True).click()
    expect(row(ORIGINAL)).to_be_visible()
    assert page.evaluate("fixture.calls.every(({name}) => name !== 'wb_delete_meeting')")
    check(results, "Cancelar el borrado conserva la reunión y evita llamar al backend", start)

    start = perf_counter()
    reuse = setup_from_original()
    profile_pdf = reuse.get_by_label("Incluir en la sesión · Guía del perfil.pdf", exact=True)
    grant = reuse.get_by_label("Compartir con Gemini · Guía del perfil.pdf", exact=True)
    expect(profile_pdf).to_be_checked()
    expect(grant).not_to_be_checked()
    capture("new-session")
    scope = reuse.locator(".setup-pdf-status")
    expect(scope).to_have_text("Sin permiso para Gemini")
    grant.check()
    expect(scope).to_contain_text("Gemini tiene permiso para 1 de")
    expect(grant).to_have_accessible_description(re.compile("nombre del archivo y el número de página"))
    profile_pdf.uncheck()
    expect(scope).to_have_text("Sin permiso para Gemini")
    expect(grant).to_have_count(0)
    profile_pdf.check()
    expect(grant).not_to_be_checked()
    profile_pdf.uncheck()
    reuse.get_by_role("button", name="Retirar Borrador de Aster.pdf", exact=True).click()
    reuse.get_by_label("Contexto o preparación").fill(BRIEF + " Actualizar responsables.")
    created = create(reuse, SECOND)
    assert created["sourceMeetingId"] == "aster-source", created
    assert created["reuseDocumentIds"] == ["original-pdf"], created
    assert created["excludedDocumentIds"] == ["profile-pdf"], created
    assert created["excludedSourceIds"] == [], created
    assert not created.get("geminiDocumentIds"), created
    assert created["brief"] == BRIEF + " Actualizar responsables.", created
    assert not created.get("usePreviousContext"), created
    assert not created.get("allowPreviousContextInGemini"), created
    assert not created.get("calendarEvent"), created
    page.wait_for_function("""(title) => {
      const current = fixture.state.meetings.find((item) => item.title === title);
      return lifecycleFixture.links.filter(({scope}) => scope.id === current?.id).length === 2;
    }""", arg=SECOND)
    draft = page.evaluate("""(title) => {
      const meeting = fixture.state.meetings.find((item) => item.title === title);
      return {
        links:lifecycleFixture.links.filter(({scope}) => scope.id === meeting.id),
        segments:fixture.state.segments[meeting.id],
      };
    }""", SECOND)
    assert {item["path"] for item in draft["links"]} == {"/fixtures/aster-repo", "/fixtures/aster-private.md"}, draft
    assert not any(item["allowGemini"] or item["wholeFiles"] for item in draft["links"]), draft
    assert draft["segments"] == [], draft
    ask()
    expect(page.get_by_text("Sin contexto anterior autorizado.", exact=True)).to_be_visible()
    check(results, "Reutilizar el brief y las referencias seleccionadas en una sesión nueva", start)

    start = perf_counter()
    home()
    aster = series_toggle(ORIGINAL)
    expect(aster).to_have_attribute("aria-expanded", "false")
    aster.click()
    reuse = setup_from_original()
    reuse.get_by_label("Usar la conversación anterior como contexto").check()
    expect(reuse.get_by_label("Permitir el envío a la nube para la conversación anterior")).not_to_be_checked()
    previous_permissions = reuse.get_by_role("button", name="Aplicar permisos de la sesión anterior")
    repo_permission = reuse.get_by_label("Permitir el envío a la nube para aster-repo", exact=True)
    note_permission = reuse.get_by_label("Permitir el envío a la nube para aster-private.md", exact=True)
    expect(repo_permission).not_to_be_checked()
    expect(note_permission).not_to_be_checked()
    repo_files = reuse.get_by_label("Enviar archivos completos de aster-repo", exact=True)
    expect(reuse.get_by_text("Envío de archivos completos permitido en la sesión anterior", exact=True)).to_have_count(1)
    # Excerpts allowed by hand are still less than the previous session had.
    repo_permission.check()
    expect(repo_files).not_to_be_checked()
    expect(previous_permissions).to_be_enabled()
    previous_permissions.click()
    expect(repo_permission).to_be_checked()
    expect(repo_files).to_be_checked()
    expect(previous_permissions).to_be_disabled()
    expect(note_permission).not_to_be_checked()
    repo_scope = reuse.get_by_label("Alcance de aster-repo", exact=True)
    repo_scope.select_option("profile")
    expect(repo_permission).not_to_be_checked()
    expect(previous_permissions).to_have_count(0)
    repo_scope.select_option("meeting")
    previous_permissions.click()
    repo_permission.uncheck()
    expect(repo_permission).not_to_be_checked()
    previous_permissions.click()
    reuse.get_by_role("button", name="Continuar", exact=True).click()
    reuse.get_by_label("Proveedor de respuestas").select_option("gemini_flash")
    expect(reuse.get_by_text("3 fuentes enlazadas · 1 con permiso para Gemini", exact=True)).to_be_visible()
    expect(reuse.get_by_text("De las fuentes con «Archivos completos», también archivos enteros.")).to_be_visible()
    reuse.get_by_role("button", name="Revisar fuentes locales").click()
    expect(reuse.locator(".local-sources-setup > summary")).to_be_focused()
    expect(repo_permission).to_be_checked()
    expect(note_permission).not_to_be_checked()
    created = create(reuse, FOLLOW_UP)
    assert created["usePreviousContext"], created
    assert not created.get("allowPreviousContextInGemini"), created
    page.wait_for_function("""(title) => {
      const current = fixture.state.meetings.find((item) => item.title === title);
      return lifecycleFixture.links.filter(({scope}) => scope.id === current?.id).length === 2;
    }""", arg=FOLLOW_UP)
    cloud_grants = page.evaluate("""(title) => {
      const current = fixture.state.meetings.find((item) => item.title === title);
      return lifecycleFixture.links.filter(({scope, allowGemini, wholeFiles}) => scope.id === current.id && allowGemini && wholeFiles).map(({path}) => path);
    }""", FOLLOW_UP)
    assert cloud_grants == ["/fixtures/aster-repo"], cloud_grants
    check(results, "La reutilización solo copia permisos explícitos al alcance de la reunión y permite revisarlos", start)

    start = perf_counter()
    provider = page.locator(".provider-select").get_by_role("combobox")
    provider.select_option("gemini_flash")
    ask()
    expect(page.get_by_text("Sin contexto anterior autorizado.", exact=True)).to_be_visible()
    expect(page.locator(".citations").get_by_role("button", name=re.compile(re.escape(ORIGINAL)))).to_have_count(0)
    provider.select_option("ollama")
    ask()
    expect(page.get_by_text(TURN, exact=True)).to_be_visible()
    page.locator(".citations").get_by_role("button", name=re.compile(re.escape(ORIGINAL))).click()
    citation = page.get_by_role("dialog", name=re.compile(re.escape(ORIGINAL) + r" · 03:18 · Lucía"))
    expect(citation).to_contain_text(TURN)
    capture("previous-session-citation")
    citation.get_by_role("button", name="Cerrar", exact=True).click()
    check(results, "Activar el seguimiento local abre una cita anterior y mantiene Gemini desactivado", start)

    start = perf_counter()
    home()
    expect(aster).to_contain_text("3 sesiones")
    expect(aster).to_have_attribute("aria-expanded", "true")
    controlled_id = aster.get_attribute("aria-controls")
    assert controlled_id, "El botón debe identificar la lista de sesiones"
    sessions = page.locator(f'[id="{controlled_id}"]')
    expect(sessions.locator(".library-entry")).to_have_count(3)
    expect(meeting_count).to_have_text("2 reuniones")
    expect(row(CONTROL)).to_be_visible()
    title_edges = page.evaluate("""[...document.querySelectorAll('.library-series')].map((series) =>
      series.querySelector('.library-row-title').getBoundingClientRect().left)""")
    assert len(title_edges) == 2 and title_edges[0] == title_edges[1], title_edges
    capture("meeting-series")

    # The scrollbar can appear when a meeting unfolds, so its width is always reserved.
    assert page.locator(".library").evaluate("(item) => getComputedStyle(item).scrollbarGutter") == "stable"
    scope = page.get_by_role("combobox", name="Buscar en", exact=True)
    scope.click()
    expect(page.locator("select:open")).to_have_count(1)
    capture("library-scope-list")
    page.keyboard.press("Escape")
    expect(page.locator("select:open")).to_have_count(0)
    scope.press("Space")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("Enter")
    expect(scope).to_have_value("decisions")
    expect(scope).to_be_focused()
    scope.select_option("meetings")
    expect(aster).to_be_visible()

    aster.press("Space")
    expect(aster).to_be_focused()
    expect(aster).to_have_attribute("aria-expanded", "false")
    expect(aster).to_contain_text("3 sesiones · Última:")
    heights = page.evaluate("[...document.querySelectorAll('.library-series')].map((series) => series.getBoundingClientRect().height)")
    assert max(heights) - min(heights) <= 2, heights
    capture("meeting-series-folded")
    expect(sessions).not_to_be_visible()
    expect(row(SECOND)).not_to_be_visible()
    expect(row(CONTROL)).to_be_visible()
    page.reload(wait_until="networkidle")
    expect(aster).to_have_attribute("aria-expanded", "false")

    search.fill("Proyecto Aster")
    expect(meeting_count).to_have_text("1 reunión")
    expect(aster).to_have_attribute("aria-expanded", "true")
    expect(sessions).to_be_visible()
    expect(row(FOLLOW_UP)).to_be_visible()
    expect(row(CONTROL)).to_have_count(0)
    capture("filtered-meetings")
    search.fill(SECOND)
    expect(meeting_count).to_have_text("1 reunión")
    expect(aster).to_contain_text("1 de 3 sesiones")
    expect(row(SECOND)).to_be_visible()
    expect(row(FOLLOW_UP)).not_to_be_visible()
    search.fill(CONTROL)
    expect(meeting_count).to_have_text("1 reunión")
    expect(row(CONTROL)).to_be_visible()
    expect(aster).to_have_count(0)
    search.fill("")
    expect(meeting_count).to_have_text("2 reuniones")
    expect(aster).to_have_attribute("aria-expanded", "false")
    expect(sessions).not_to_be_visible()

    aster.press("Enter")
    expect(aster).to_have_attribute("aria-expanded", "true")
    expect(row(FOLLOW_UP)).to_be_visible()
    search.fill(CONTROL)
    expect(aster).to_have_count(0)
    search.fill("")
    expect(aster).to_have_attribute("aria-expanded", "true")
    expect(row(FOLLOW_UP)).to_be_visible()
    check(results, "Las reuniones se pliegan por teclado, conservan el estado y muestran las coincidencias de búsqueda", start)

    start = perf_counter()
    session_action(ORIGINAL, "Borrar la sesión")
    confirmation = page.get_by_role("dialog")
    expect(confirmation).to_contain_text(ORIGINAL)
    confirmation.get_by_role("button", name="Borrar sesión", exact=True).click()
    expect(row(ORIGINAL)).to_have_count(0)
    expect(row(CONTROL)).to_be_visible()
    expect(row(SECOND)).to_be_visible()
    expect(row(FOLLOW_UP)).to_be_visible()
    remaining = series_toggle(ORIGINAL)
    expect(remaining).to_contain_text("2 sesiones")
    expect(meeting_count).to_have_text("2 reuniones")
    page.reload(wait_until="networkidle")
    expect(row(ORIGINAL)).to_have_count(0)
    expect(remaining).to_have_attribute("aria-expanded", "true")
    row(FOLLOW_UP).get_by_role("button", name=re.compile(re.escape(FOLLOW_UP))).click()
    expect(page.get_by_role("heading", name=FOLLOW_UP, exact=True)).to_be_visible()
    ask()
    expect(page.get_by_text("Sin contexto anterior autorizado.", exact=True)).to_be_visible()
    preserved = page.evaluate("""(title) => {
      const followup = fixture.state.meetings.find((item) => item.title === title);
      return {
        profileDocs:fixture.state.documents.filter(({profile}) => profile === "meeting").map(({name}) => name),
        copiedDocs:fixture.state.documents.filter(({meetingId}) => meetingId === followup.id).map(({name}) => name),
        sharedSources:lifecycleFixture.links.filter(({scope}) => scope.kind === "profile").map(({label}) => label),
        originExists:!!fixture.state.segments["aster-source"],
      };
    }""", FOLLOW_UP)
    assert preserved["profileDocs"] == ["Guía del perfil.pdf"], preserved
    assert "Criterios de Aster.pdf" in preserved["copiedDocs"], preserved
    assert preserved["sharedSources"] == ["Biblioteca del perfil"], preserved
    assert not preserved["originExists"], preserved
    check(results, "Borrar la reunión de origen conserva el seguimiento y los documentos copiados", start)

    start = perf_counter()
    page.get_by_text("Fuentes y adjuntos", exact=False).click()
    page.get_by_role("button", name=re.compile("^Fuentes locales")).click()
    sources_dialog = page.get_by_role("dialog", name="Fuentes locales")
    shared = sources_dialog.locator(".local-source").filter(has_text="Biblioteca del perfil")
    shared_path = shared.get_by_text("Markdown · /fixtures/Perfil", exact=True)
    expect(shared_path).not_to_be_visible()
    expect(shared.get_by_text("Perfil", exact=True)).to_be_visible()
    expect(shared.get_by_label("Permitir el envío a la nube para Biblioteca del perfil")).not_to_be_checked()
    shared.get_by_label("Detalles de Biblioteca del perfil").press("Space")
    expect(shared_path).to_be_visible()
    expect(shared.get_by_text("Pendiente de indexar", exact=True)).to_be_visible()
    remove_shared = shared.get_by_role("button", name="Retirar Biblioteca del perfil")
    remove_shared.click()
    scope_confirmation = page.get_by_role("dialog", name="Retirar fuente compartida")
    expect(scope_confirmation).to_contain_text("sesiones del perfil")
    expect(scope_confirmation.get_by_role("button", name="Cancelar")).to_be_focused()
    page.keyboard.press("Escape")
    expect(scope_confirmation).not_to_be_visible()
    expect(sources_dialog).to_be_visible()
    expect(remove_shared).to_be_focused()
    assert not page.evaluate("fixture.calls.some(({name}) => name === 'wb_local_context_unlink')")
    remove_shared.click()
    scope_confirmation.get_by_role("button", name="Retirar fuente").click()
    expect(shared).to_have_count(0)
    expect(sources_dialog.get_by_label("Alcance de las nuevas fuentes")).to_be_focused()
    sources_dialog.get_by_role("button", name="Cerrar", exact=True).click()
    check(results, "Ruta e índice van en Detalles y retirar una fuente compartida requiere confirmar su alcance", start)

    start = perf_counter()
    button("Iniciar captura").click()
    assert loaded_icon("img.live-brand") == brand
    button("Modo compacto").click()
    expect(page.locator(".workspace.compact-mode")).to_be_visible()
    assert loaded_icon("img.live-brand") == brand
    check(results, "Dos voces se carga en la barra de captura y en el modo flotante", start)

    def privacy_settings(scope):
        scope.get_by_role("button", name="Ajustes", exact=True).click()
        dialog = page.get_by_role("dialog", name="Ajustes")
        dialog.get_by_role("tab", name="Ventana e idioma").click()
        toggle = dialog.get_by_role("switch", name="Ocultar al compartir pantalla", exact=True)
        expect(toggle).to_be_enabled()
        return dialog, toggle

    start = perf_counter()
    button("Vista").click()
    settings, privacy = privacy_settings(page.locator(".live-toolbar"))
    expect(privacy).to_be_checked()
    privacy.click()
    expect(privacy).to_be_enabled()
    expect(privacy).not_to_be_checked()
    expect(settings.get_by_text("La ventana puede aparecer en capturas y al compartir pantalla.", exact=True)).to_have_count(0)
    assert page.evaluate("""() => fixture.calls
        .filter(({name}) => name === 'wb_set_window_privacy')
        .map(({args}) => args.enabled)""") == [False]
    settings.get_by_role("button", name="Cerrar", exact=True).click()
    expect(button("Terminar")).to_be_visible()
    assert page.evaluate("fixture.calls.every(({name}) => !['wb_pause_capture', 'wb_end_capture'].includes(name))")
    button("Terminar").click()
    # The first press only arms the control, so a slip next to Pause ends nothing.
    expect(button("Confirmar fin")).to_be_visible()
    assert page.evaluate("fixture.calls.every(({name}) => name !== 'wb_end_capture')")
    button("Confirmar fin").click()
    expect(button("Terminar")).not_to_be_visible()
    assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_end_capture').length") == 1

    page.reload(wait_until="networkidle")
    settings, privacy = privacy_settings(page)
    expect(privacy).not_to_be_checked()
    privacy.click()
    expect(privacy).to_be_enabled()
    expect(privacy).to_be_checked()
    assert page.evaluate("""() => fixture.calls
        .filter(({name}) => name === 'wb_set_window_privacy')
        .map(({args}) => args.enabled)""") == [True]

    page.reload(wait_until="networkidle")
    settings, privacy = privacy_settings(page)
    expect(privacy).to_be_checked()
    check(results, "Privacidad activa por defecto, modificable en directo y persistente en ambos estados", start)

    start = perf_counter()
    page.evaluate("sessionStorage.setItem('wb-fail-window-privacy', '1')")
    privacy.click()
    expect(settings.get_by_role("alert")).to_contain_text("Error simulado al guardar la privacidad.")
    expect(privacy).to_be_enabled()
    expect(privacy).to_be_checked()
    assert page.evaluate("localStorage.getItem('wb-lifecycle-window-privacy')") == "true"
    check(results, "Un error al cambiar la privacidad conserva el estado anterior y se muestra en Ajustes", start)

    start = perf_counter()
    settings.get_by_role("button", name="Cerrar", exact=True).click()
    session_action(CONTROL, "Borrar la sesión")
    confirmation = page.get_by_role("dialog", name="Borrar sesión")
    confirm_delete = confirmation.get_by_role("button", name="Borrar sesión", exact=True)
    page.evaluate("sessionStorage.setItem('wb-delete-fail', 'before')")
    confirm_delete.click()
    expect(confirmation.get_by_role("alert")).to_have_text("No se pudo borrar la reunión")
    expect(confirm_delete).to_be_enabled()
    page.evaluate("sessionStorage.setItem('wb-delete-fail', 'after')")
    confirm_delete.click()
    expect(confirmation).to_have_count(0)
    expect(row(CONTROL)).to_have_count(0)
    expect(row(FOLLOW_UP)).to_be_visible()
    expect(page.get_by_text("Sus archivos se limpiarán al abrir la app.", exact=False)).to_be_visible()
    check(results, "El diálogo distingue un borrado fallido de una limpieza pendiente", start)

    assert not errors, errors


def run_preparation(page, url, results, check, capture):
    page.set_default_timeout(8000)
    page.goto(url, wait_until="networkidle")
    library = page.get_by_role("navigation", name="Sesiones guardadas")
    new = page.get_by_role("button", name="Nueva reunión", exact=True)
    library_calendar = page.get_by_role("button", name="Elegir del calendario", exact=True)
    setup = page.get_by_role("dialog", name="Preparar reunión")
    calendar = page.get_by_role("dialog", name="Calendario de macOS")
    confirmation = page.get_by_role("dialog", name="¿Descartar preparación?")
    keep = confirmation.get_by_role("button", name="Seguir editando")
    discard = confirmation.get_by_role("button", name="Descartar preparación", exact=True)
    title = setup.get_by_label("Nombre", exact=True)
    brief_field = setup.get_by_label("Contexto o preparación")

    start = perf_counter()
    new.click()
    expect(title).to_be_focused()
    title.press("Escape")
    expect(setup).not_to_be_visible()
    expect(confirmation).not_to_be_visible()
    new.click()
    title.fill("Preparación de prueba")
    brief_field.fill("Acordar criterios y validar la implementación")
    setup.get_by_role("button", name="Añadir PDF").click()
    expect(setup.get_by_text("requirements.pdf", exact=True)).to_be_visible()
    pdf_permission = setup.get_by_label("Compartir con Gemini · requirements.pdf", exact=True)
    pdf_permission.check()
    setup.get_by_role("radio", name="Entrevista").check()
    expect(pdf_permission).not_to_be_checked()
    setup.get_by_role("radio", name="Reunión").check()
    setup.get_by_role("button", name="Cancelar", exact=True).click()
    expect(keep).to_be_focused()
    capture("leave-setup")
    keep.click()
    expect(brief_field).to_have_value("Acordar criterios y validar la implementación")
    expect(setup.get_by_text("requirements.pdf", exact=True)).to_be_visible()
    setup.get_by_role("button", name="Continuar").press("Enter")
    expect(setup.get_by_role("heading", name="Configurar la sesión")).to_be_focused()
    assert setup.locator("[data-step-motion]").count() == 0
    provider = setup.get_by_label("Proveedor de respuestas", exact=True)
    provider.select_option("gemini_flash")
    setup.get_by_text("Editar modelo", exact=True).click()
    custom_model = setup.get_by_label("Modelo de respuestas", exact=True)
    custom_model.fill("invalid/name")
    expect(setup.get_by_role("button", name="Crear reunión", exact=True)).to_be_disabled()
    custom_model.fill("custom-flash")
    provider.select_option("ollama")
    provider.select_option("gemini_flash")
    expect(custom_model).to_have_value("custom-flash")
    language = setup.get_by_label("Idioma de transcripción")
    language.select_option("es")
    language.press("Escape")
    expect(keep).to_be_focused()
    keep.click()
    expect(language).to_be_focused()
    expect(language).to_have_value("es")
    footer = setup.locator(".session-setup-footer")
    footer_position = footer.bounding_box()
    page.evaluate("""() => {
      window.setupAnimations = [];
      document.addEventListener('animationstart', event => {
        if (event.animationName === 'session-step-enter') window.setupAnimations.push(event.target.dataset.stepMotion);
      });
    }""")
    setup.get_by_role("button", name="Atrás").click()
    page.wait_for_function("window.setupAnimations.join() === 'back'")
    assert footer.bounding_box() == footer_position
    expect(title).to_have_value("Preparación de prueba")
    expect(setup.get_by_text("requirements.pdf", exact=True)).to_be_visible()
    page.emulate_media(reduced_motion="reduce")
    setup.get_by_role("button", name="Continuar").click()
    expect(setup.get_by_role("heading", name="Configurar la sesión")).to_be_focused()
    expect(setup.locator(".session-setup-body")).to_have_css("animation-name", "none")
    assert footer.bounding_box() == footer_position
    page.emulate_media(reduced_motion="no-preference")
    setup.get_by_role("button", name="Cerrar").click()
    discard.click()
    expect(setup).not_to_be_visible()
    new.click()
    expect(title).to_have_value("")
    expect(brief_field).to_have_value("")
    expect(setup.get_by_text("requirements.pdf", exact=True)).to_have_count(0)
    check(results, "Una preparación editada conserva campos y PDF con Escape, Cancelar y Cerrar", start)

    start = perf_counter()
    title.fill("Preparar sin el calendario")
    opener = setup.get_by_role("button", name="Elegir del calendario")
    page.evaluate("fixture.setCalendar('denied')")
    opener.click()
    expect(calendar.get_by_role("alert")).to_be_visible()
    calendar.get_by_role("button", name="Volver a la preparación").click()
    expect(opener).to_be_focused()
    expect(title).to_have_value("Preparar sin el calendario")
    setup.get_by_role("button", name="Cerrar").click()
    discard.click()
    library_calendar.click()
    expect(calendar.get_by_role("alert")).to_be_visible()
    calendar.get_by_role("button", name="Preparar sin evento").click()
    expect(title).to_be_focused()
    expect(title).to_have_value("")
    title.press("Escape")
    check(results, "Calendario denegado ofrece preparación manual y restaura el foco de origen", start)

    def calendar_day(id_, calendar_name, shift, key):
        start_ms = 1_798_366_800_000 + shift * 86_400_000
        return {"id": id_, "title": "Seguimiento semanal", "calendar": calendar_name, "allDay": False,
                "startMs": start_ms, "endMs": start_ms + 900_000,
                "seriesKey": key, "occurrenceKey": f"{key}/time/{start_ms}"}

    first = calendar_day("primer-dia", "Calendario de trabajo", 0, "trabajo/serie")
    second = calendar_day("segundo-dia", "Calendario de trabajo", 1, "trabajo/serie")
    unrelated = calendar_day("misma-descripcion", "Calendario privado ficticio", 2, "privado/serie")
    start = perf_counter()
    page.evaluate("events => lifecycleFixture.setCalendarEvents(events)", [first])
    library_calendar.click()
    calendar.get_by_role("button", name=re.compile("Seguimiento semanal")).click()
    expect(title).to_have_value("Seguimiento semanal")
    brief_field.fill("Conservar las referencias")
    setup.get_by_role("button", name="Añadir PDF").click()
    expect(setup.get_by_text("requirements.pdf", exact=True)).to_be_visible()
    setup.get_by_role("button", name="Continuar").click()
    setup.get_by_role("button", name="Crear reunión", exact=True).click()
    expect(page.get_by_role("heading", name="Seguimiento semanal", exact=True)).to_be_visible()
    page.get_by_role("button", name="Reuniones", exact=True).click()
    page.evaluate("events => lifecycleFixture.setCalendarEvents(events)", [first, second, unrelated])
    library_calendar.click()
    opens_saved = calendar.get_by_role("button", name=re.compile("Abrir sesión de esta fecha"))
    expect(opens_saved).to_have_count(1)
    opens_saved.click()
    assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_create_meeting').length") == 1
    page.get_by_role("button", name="Reuniones", exact=True).click()
    library_calendar.click()
    personal = calendar.get_by_role("button", name=re.compile("Calendario privado ficticio"))
    expect(personal).not_to_contain_text("Preparar otra sesión")
    expect(personal).not_to_contain_text("Abrir sesión de esta fecha")
    calendar.get_by_role("button", name=re.compile("Preparar otra sesión")).click()
    reuse = page.get_by_role("dialog", name="Preparar otra sesión")
    expect(reuse.get_by_label("Contexto o preparación")).to_have_value("Conservar las referencias")
    expect(reuse.get_by_text("requirements.pdf", exact=True)).to_be_visible()
    reuse.get_by_role("button", name="Continuar").click()
    reuse.get_by_role("button", name="Crear reunión", exact=True).click()
    expect(page.get_by_role("heading", name="Seguimiento semanal", exact=True)).to_be_visible()
    saved = page.evaluate("""fixture.state.meetings.filter(({calendarSeries}) => calendarSeries === 'trabajo/serie')""")
    assert len(saved) == 2 and saved[0]["seriesId"] == saved[1]["seriesId"], saved
    assert {item["calendarOccurrence"] for item in saved} == {first["occurrenceKey"], second["occurrenceKey"]}, saved
    assert not saved[0]["usePreviousContext"] and not saved[0]["allowPreviousContextInGemini"], saved
    page.get_by_role("button", name="Reuniones", exact=True).click()
    expect(library.get_by_role("button", name=re.compile("Seguimiento semanal.*2 sesiones"))).to_be_visible()
    check(results, "Dos ocurrencias comparten grupo y fuentes, y el mismo título en otro calendario no se confunde", start)

    start = perf_counter()
    page.evaluate("fixture.setModelDownloaded('large-v3-turbo-q5_0', false)")
    page.reload(wait_until="networkidle")
    new.click()
    title.fill("Modelo pendiente de descargar")
    setup.get_by_role("button", name="Continuar").click()
    setup.get_by_label("Idioma de transcripción").select_option("es")
    setup.get_by_label("Transcripción local").select_option("whisper-turbo")
    setup.get_by_role("button", name="Crear reunión", exact=True).click()
    expect(page.get_by_role("heading", name="Modelo pendiente de descargar", exact=True)).to_be_visible()
    capture = page.get_by_role("button", name="Iniciar captura", exact=True)
    expect(capture).to_be_disabled()
    page.get_by_role("button", name="Descargar Whisper Turbo", exact=True).click()
    expect(capture).to_be_enabled()
    expect(page.get_by_role("dialog", name="Ajustes")).to_have_count(0)
    assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_start_capture').length") == 0
    capture.click()
    page.wait_for_function("fixture.calls.some(({name}) => name === 'wb_start_capture')")
    check(results, "El modelo ausente se descarga en la reunión y las pistas solo se abren al pulsar Iniciar captura", start)


def run_setup_pdf(page, url, results, check, capture):
    """Ask whether Gemini may read the notes, and grant only one of two same-name files added from the second step."""
    start = perf_counter()
    page.set_default_timeout(8000)
    page.set_viewport_size({"width": 760, "height": 580})
    page.goto(url, wait_until="networkidle")
    page.get_by_role("button", name="Nueva reunión", exact=True).click()
    setup = page.get_by_role("dialog", name="Preparar reunión")
    setup.get_by_role("radio", name="Entrevista").check()
    setup.get_by_label("Nombre", exact=True).fill("Entrevista de prueba")
    setup.locator("summary").filter(has_text="Fuentes locales").click()
    setup.get_by_role("button", name="Añadir carpeta de notas Markdown", exact=True).click()
    share = setup.get_by_label(re.compile("Permitir el envío a la nube para .*exports"))
    setup.get_by_role("button", name="Continuar").press("Enter")
    ahead = setup.get_by_role("radiogroup", name="¿Puede Gemini leer tus notas antes de empezar?", exact=True)
    entire = ahead.get_by_role("radio", name="Sí, enteras", exact=True)
    excerpts = ahead.get_by_role("radio", name="No, solo extractos", exact=True)
    reader = setup.get_by_label("Modelo que lee las notas", exact=True)
    expect(ahead).to_have_count(0)
    expect(reader).to_have_count(0)
    setup.get_by_label("Proveedor de respuestas", exact=True).select_option("gemini_flash")
    # Without notes that Gemini may receive there is nothing to ask.
    expect(reader).to_be_visible()
    expect(ahead).to_have_count(0)
    setup.get_by_role("button", name="Atrás").click()
    share.check()
    setup.get_by_role("button", name="Continuar").press("Enter")
    expect(entire).not_to_be_checked()
    expect(excerpts).not_to_be_checked()
    # Nothing is chosen for the person, and the interview is not created without an answer.
    setup.get_by_role("button", name="Crear reunión", exact=True).click()
    expect(ahead.get_by_role("alert")).to_have_text("Elige una respuesta para crear la entrevista.")
    expect(entire).to_be_focused()
    capture("setup-read-ahead-missing")
    assert not page.evaluate("fixture.calls.some(c => c.name === 'wb_create_meeting')")
    excerpts.check()
    expect(ahead.get_by_role("alert")).to_have_count(0)
    entire.check()
    expect(excerpts).not_to_be_checked()
    expect(reader).to_have_value("gemini-3.5-flash-lite")
    reader.select_option("gemini-4-hydrogen")
    ahead.scroll_into_view_if_needed()
    capture("setup-read-ahead")
    setup.get_by_text("Adjuntar documentos PDF", exact=True).click()
    add = setup.get_by_role("button", name="Añadir PDF")

    def attach(folder):
        page.evaluate("folder => fixture.setSetupPdf('/fixtures/' + folder + '/docs/CV.pdf')", folder)
        add.click()
        expect(add).to_be_focused()

    attach("alpha")
    grant = setup.get_by_label("Compartir con Gemini · CV.pdf", exact=True)
    expect(grant).to_be_in_viewport(ratio=1)
    expect(grant).not_to_be_checked()
    grant.check()
    attach("beta")
    first = setup.get_by_label("Compartir con Gemini · CV.pdf (1 de 2)", exact=True)
    second = setup.get_by_label("Compartir con Gemini · CV.pdf (2 de 2)", exact=True)
    expect(first).to_be_checked()
    expect(second).not_to_be_checked()
    expect(second).to_be_in_viewport(ratio=1)
    assert "/fixtures/" not in setup.locator(".session-document-list").inner_html()
    capture("setup-pdf-duplicate-names")
    setup.get_by_role("button", name="Retirar CV.pdf (1 de 2)", exact=True).click()
    expect(grant).not_to_be_checked()
    attach("alpha")
    expect(first).not_to_be_checked()
    expect(second).not_to_be_checked()
    second.check()
    setup.get_by_role("button", name="Crear reunión", exact=True).click()
    page.wait_for_function("fixture.calls.some(c => c.name === 'wb_set_document_consent')")
    created = page.evaluate("fixture.calls.findLast(c => c.name === 'wb_create_meeting').args.options")
    assert created["readAhead"] is True and created["notesModel"] == "gemini-4-hydrogen", created
    documents, granted = page.evaluate("""() => {
      const current = fixture.state.meetings.find(m => m.title === 'Entrevista de prueba');
      return [fixture.state.documents.filter(doc => doc.meetingId === current.id).map(doc => doc.id),
              current.geminiDocumentIds];
    }""")
    assert len(documents) == 2 and granted == [documents[1]], (documents, granted)
    check(results, "PDF homónimos del segundo paso mantienen permisos separados sin mostrar rutas", start)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:5173")
    parser.add_argument("--artifacts", type=Path)
    args = parser.parse_args()
    testing = runpy.run_path(str(Path(__file__).with_name("test-whisperbuddy-ui.py")))
    params = {"original": ORIGINAL, "control": CONTROL, "brief": BRIEF,
              "question": QUESTION, "turn": TURN}
    if args.artifacts:
        args.artifacts.mkdir(parents=True, exist_ok=True)
    results = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="chrome", headless=True)
        try:
            for verify in (run, run_preparation, run_setup_pdf):
                page = browser.new_page(locale="es-ES", viewport={"width": 1280, "height": 900})
                def capture(name):
                    if args.artifacts:
                        page.screenshot(path=args.artifacts / f"{name}.png")

                page.add_init_script(
                    f"({testing['MOCK']})({{turns:[], controls:[]}});"
                    f"({LIFECYCLE_MOCK})({json.dumps(params, ensure_ascii=False)});"
                )
                try:
                    verify(page, args.url, results, testing["check"], capture)
                finally:
                    page.close()
        finally:
            browser.close()
    if args.artifacts:
        evidence = {"environment": "Chromium real / puente Tauri y modelos simulados",
                    "results": results}
        (args.artifacts / "meeting-lifecycle-ui.json").write_text(
            json.dumps(evidence, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()

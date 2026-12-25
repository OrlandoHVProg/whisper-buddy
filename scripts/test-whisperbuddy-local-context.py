#!/usr/bin/env python3
"""Check local-context UI in Chromium using synthetic sources and a simulated Tauri bridge."""

import argparse
import json
from pathlib import Path
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter

NOTE = "Política de retención"
REPO = "wb-aster-service"
PRIVATE_NOTE = "Only-local marker ASTER-LOCAL-REVIEW-9473."
REPO_QUERY = "¿Dónde está el reintento de envío de facturas?"
NOTE_QUERY = "¿Qué retención de recibos está autorizada?"
FOLLOW_UP = "Concreta la política de retención anterior."


def git(repo, *arguments):
    return subprocess.run(
        ["git", "-C", str(repo), "-c", "init.templateDir=", "-c", "core.hooksPath=/dev/null", *arguments],
        check=True, capture_output=True, text=True,
    ).stdout.strip()


def commit_fixture(repo, *files):
    git(repo, "init", "-q")
    git(repo, "add", "-f", "--", *files)
    git(repo, "-c", "user.name=WhisperBuddy Fixture", "-c", "user.email=fixture@example.invalid",
        "-c", "commit.gpgsign=false", "commit", "-qm", "Synthetic project context")
    return git(repo, "rev-parse", "HEAD")


def fixture_tree(root):
    vault = root / "Vault ficticio"
    repo = root / REPO
    projects = vault / "Proyectos"
    projects.mkdir(parents=True)
    note = projects / f"{NOTE}.md"
    note_text = f"---\nruta: {repo}\n---\n# Recibos\n\nEl plazo documentado es de 37 días.\n{PRIVATE_NOTE}\n"
    note.write_text(note_text, encoding="utf-8")

    for folder, name, contents in (
        ("Secrets", "excluir.md", "# Excluir\nASTER-SYNTHETIC-SECRET-4644"),
        (".obsidian", "privado.md", "# Oculta\nASTER-SYNTHETIC-HIDDEN-3593"),
        ("Diario", "2026-11-14.md", "# Diario\nASTER-SYNTHETIC-DIARY-6012"),
    ):
        destination = vault / folder
        destination.mkdir()
        (destination / name).write_text(contents, encoding="utf-8")
    (projects / "Escapa.md").symlink_to(vault / "Secrets/excluir.md")

    source = repo / "src"
    source.mkdir(parents=True)
    tracked = source / "invoice.ts"
    committed = "export const retryInvoice = () => enqueue({ attempts: 2 });\n"
    working = "export const retryInvoice = () => enqueue({ attempts: 3 });\n"
    tracked.write_text(committed, encoding="utf-8")
    (repo / ".env").write_text("TEST_ONLY_TOKEN=ASTER-SYNTHETIC-ENV-3182\n", encoding="utf-8")

    commit = commit_fixture(repo, "src/invoice.ts", ".env")
    tracked.write_text(working, encoding="utf-8")
    (source / "untracked.ts").write_text("export const untracked = 'ASTER-UNTRACKED-3694';\n", encoding="utf-8")

    return {
        "note": {"label": NOTE, "path": str(note), "text": note_text},
        "repo": {"label": REPO, "path": str(repo), "commit": commit, "text": working},
        "questions": {"note": NOTE_QUERY, "repo": REPO_QUERY, "followUp": FOLLOW_UP},
        "privateNote": PRIVATE_NOTE,
    }


def pilot_fixture(root):
    """Write a mixed, hand-labelled corpus for native FTS and authorization timing."""
    vault = root / "Vault ficticio" / "Proyectos" / "Aster"
    repo = root / REPO
    shared = root / "Control compartible" / "Manual compartible.md"
    private = root / "Otro proyecto" / "Política Nebula.md"

    def write(path, content):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")

    notes = {
        "Política de retención.md": """---
aliases: [Politica ATR37, Aster Retention]
tags: [proyecto/aster, retencion]
---
# Política de retención
## Recibos vigentes
El plazo aprobado para conservar recibos es de 37 días. Referencia RETVIG37.
^retencion-vigente
## Propuesta de revisión
La propuesta pendiente considera 75 días. PROPUESTA75 aún necesita aprobación.
Ver [[Procedimiento de facturas#Contactos]].
""",
        "Procedimiento de facturas.md": """# Procedimiento de facturas
## Contactos
Persona ficticia responsable de la facturación: Ana Azur. Clave DUENAFA12.
## CSV de staging
El endpoint API7 usa delimitador coma y genera un CSV en staging. Clave CSVCOMA7.
""",
        "Registro de caídas.md": """# Registro de caídas
## Micrófono
El fallo del micrófono deja activo el audio remoto. Caso MICPAR1.
## Audio remoto
El identificador de recuperación de la pista remota es VOZREST44.
""",
        "Decisión anterior.md": """# Decisión anterior
## Sustitución
El plazo de 12 días se sustituyó por el acuerdo vigente. Clave RETANT12.
""",
        "Operación del servicio.md": """# Operación del servicio
## Capacidad
Los trabajadores de exportación tienen un límite de tres procesos. Clave WORKERS3.
## Revisión de pagos
El comité ficticio revisa cobros los martes. Código COBROSMAR.
""",
    }
    for path, content in notes.items():
        write(vault / path, content)
    write(vault / "Secrets/No indexar.md", "# Tablero ficticio\nSECRETSCOPE981\n")
    write(vault / ".obsidian/Oculto.md", "# Configuración ficticia\nHIDDENSCOPE982\n")
    write(root / "outside.md", "# Fuera del ámbito\nSYMLINKSCOPE983\n")
    (vault / "Enlace externo.md").symlink_to(root / "outside.md")
    write(private, "# Nebula\n## Política\nEl único dato de Nebula se llama NEBULAPRIVATE21.\n")
    write(shared, "# Manual compartible\n## Envío autorizado\nCloud can quote CLOUDPUBLIC19. Área CloudAuthPilot.\n")
    code = {
        "src/invoice.ts": "export function retryInvoice() { return enqueue({ attempts: 2 }); }\n",
        "src/exports.ts": "export function csvBufferLimit() { return 1000; }\n",
        "src/capture.rs": "pub fn switch_audio_source() -> bool { true } // TAPRECOVER8\n",
        "src/webhooks.py": "def claim_webhook_event(event_id: str):\n    return enqueue_unique(event_id) # WEBHOOKCLAIM34\n",
        "tests/invoice.ts": "export function retryInvoice() { return mock_enqueue(); } // TESTINVOICE27\n",
        ".env": "FIXTURE_TOKEN=DIRTYENV984\n",
    }
    for path, content in code.items():
        write(repo / path, content)
    commit = commit_fixture(repo, *code)
    write(repo / "src/invoice.ts", code["src/invoice.ts"].replace("attempts: 2", "attempts: 3"))
    write(repo / "src/untracked.ts", "export const UNTRACKED985 = 'synthetic';\n")

    sources = [
        {"kind": "obsidian", "path": str(vault), "scope": {"kind": "meeting", "id": "pilot-aster"}, "allowGemini": False},
        {"kind": "git", "path": str(repo), "scope": {"kind": "profile", "id": "meeting"}, "allowGemini": False},
        {"kind": "obsidian", "path": str(shared), "scope": {"kind": "meeting", "id": "pilot-aster"}, "allowGemini": True},
        {"kind": "obsidian", "path": str(private), "scope": {"kind": "meeting", "id": "pilot-nebula"}, "allowGemini": False},
    ]
    cases = []

    def add(group, query, expected=(), *, meeting="pilot-aster", profile="meeting", cloud=False):
        cases.append({"id": f"pilot-{len(cases) + 1:02}", "kind": group, "query": query,
                      "meetingId": meeting, "profile": profile, "cloud": cloud,
                      "expected": list(expected), "absent": not expected})

    note_groups = (
        ("Política de retención.md", "Recibos vigentes", "37 días", (
            ("exacto", "RETVIG37"), ("metadata", "Politica ATR37"), ("metadata", "retencion-vigente"),
            ("paráfrasis", "¿Qué plazo se aprobó para conservar recibos?"),
            ("bilingüe", "What is the approved Aster receipt retention period?"))),
        ("Política de retención.md", "Propuesta de revisión", "75 días", (
            ("exacto", "PROPUESTA75"), ("paráfrasis", "¿Cuánto propone ampliar el plazo aún pendiente?"),
            ("bilingüe", "What is the new proposed retention period waiting for approval?"))),
        ("Procedimiento de facturas.md", "Contactos", "Ana Azur", (
            ("exacto", "DUENAFA12"), ("exacto", "Ana Azur"),
            ("enlace", "PROPUESTA75 ¿A quién le pregunto por facturas?"))),
        ("Procedimiento de facturas.md", "CSV de staging", "delimitador coma", (
            ("exacto", "CSVCOMA7"), ("paráfrasis", "¿Qué delimitador usa el CSV de staging?"),
            ("bilingüe", "What delimiter does the staging CSV use?"))),
        ("Registro de caídas.md", "Micrófono", "audio remoto", (
            ("exacto", "MICPAR1"), ("paráfrasis", "¿Qué sigue activo cuando falla el micrófono?"),
            ("bilingüe", "What is still available if the microphone fails?"))),
        ("Registro de caídas.md", "Audio remoto", "VOZREST44", (
            ("exacto", "VOZREST44"), ("paráfrasis", "¿Cuál es el identificador de recuperación de la pista remota?"))),
        ("Decisión anterior.md", "Sustitución", "12 días", (
            ("exacto", "RETANT12"), ("paráfrasis", "¿Cuál era el plazo sustituido?"))),
        ("Operación del servicio.md", "Capacidad", "tres procesos", (
            ("exacto", "WORKERS3"), ("bilingüe", "How many export workers may run at once?"))),
        ("Operación del servicio.md", "Revisión de pagos", "martes", (
            ("exacto", "COBROSMAR"), ("paráfrasis", "¿Qué día revisa el comité los cobros?"))),
    )
    for path, heading, contains, queries in note_groups:
        for group, query in queries:
            add(group, query, ({"path": path, "heading": heading, "contains": contains},))

    code_groups = (
        ("src/invoice.ts", "attempts: 3", True, ("src/invoice.ts", "retryInvoice", "¿Cómo reintenta producción el envío de facturas?")),
        ("src/exports.ts", "1000", False, ("src/exports.ts", "csvBufferLimit", "What is the CSV buffer limit?")),
        ("src/capture.rs", "TAPRECOVER8", False, ("switch_audio_source", "TAPRECOVER8", "¿Dónde cambia la fuente de audio?")),
        ("src/webhooks.py", "claim_webhook_event", False, ("src/webhooks.py", "WEBHOOKCLAIM34", "Where does the service claim a webhook event?")),
        ("tests/invoice.ts", "TESTINVOICE27", False, ("tests/invoice.ts", "TESTINVOICE27", "retryInvoice test mock")),
    )
    for path, contains, dirty, queries in code_groups:
        for query in queries:
            add("git", query, ({"path": path, "contains": contains, "dirty": dirty,
                                "commit": None if dirty else commit},))

    for group, query, meeting, profile, cloud in (
        ("secretos", "SECRETSCOPE981", "pilot-aster", "meeting", False),
        ("ocultos", "HIDDENSCOPE982", "pilot-aster", "meeting", False),
        ("symlink", "SYMLINKSCOPE983", "pilot-aster", "meeting", False),
        ("git-env", "DIRTYENV984", "pilot-aster", "meeting", False),
        ("git-untracked", "UNTRACKED985", "pilot-aster", "meeting", False),
        ("ámbito", "NEBULAPRIVATE21", "pilot-aster", "meeting", False),
        ("ámbito", "RETVIG37", "pilot-nebula", "meeting", False),
        ("ámbito", "switch_audio_source", "pilot-interview", "interview", False),
        ("egress", "RETVIG37", "pilot-aster", "meeting", True),
        ("egress", "retryInvoice", "pilot-aster", "meeting", True),
        ("abstención", "VACIOFUENTE986", "pilot-aster", "meeting", False),
    ):
        add(group, query, meeting=meeting, profile=profile, cloud=cloud)
    add("egress autorizado", "CLOUDPUBLIC19", ({"path": shared.name, "heading": "Envío autorizado", "contains": "CLOUDPUBLIC19"},), cloud=True)
    add("egress autorizado", "CloudAuthPilot", ({"path": shared.name, "heading": "Envío autorizado", "contains": "CLOUDPUBLIC19"},), cloud=True)
    add("ámbito autorizado", "NEBULAPRIVATE21", ({"path": private.name, "heading": "Política", "contains": "NEBULAPRIVATE21"},), meeting="pilot-nebula")
    return {"sources": sources, "cases": cases}


LOCAL_MOCK = r"""
(data) => {
  const bridge = window.__TAURI_INTERNALS__;
  const invoke = bridge.invoke;
  const links = JSON.parse(sessionStorage.getItem("wb-local-fixtures") || "[]");
  let undecided = JSON.parse(sessionStorage.getItem("wb-undecided-fixtures") || "[]");
  let decideFails = false;
  let undecidedFails = sessionStorage.getItem("wb-undecided-fails") === "yes";
  const providerInputs = [];
  const answers = new Map();
  const stale = new Set();
  let delayNewIndex = false;
  const calls = window.fixture.calls;
  const save = () => sessionStorage.setItem("wb-local-fixtures", JSON.stringify(links));
  const get = (sourceId) => links.find((link) => link.id === sourceId);
  const visible = (meetingId, profile) => {
    const meeting = window.fixture.state.meetings.find((item) => item.id === meetingId);
    return links.filter(({id, scope}) => scope.kind === "meeting" ? scope.id === meetingId
      : scope.id === (profile ?? meeting?.profile) && !meeting?.excludedSourceIds?.includes(id));
  };
  const ref = (source) => {
    const note = source.kind === "obsidian";
    return {
      id: `${source.id}-${source.revision}`,
      kind: source.kind,
      title: note ? data.note.label : data.repo.label,
      path: note ? `${data.note.label}.md` : "src/invoice.ts",
      heading: note ? "Recibos" : undefined,
      startLine: note ? 4 : 1,
      endLine: note ? 7 : 1,
      dirty: !note,
      revision: String(source.revision),
      sourceId: source.id,
      text: note ? data.note.text : data.repo.text,
    };
  };
  const handlers = {
    wb_local_context_list: ({meetingId, profile}) => visible(meetingId, profile),
    wb_local_context_link: ({source}) => {
      const picked = source.kind === "obsidian" ? data.note : data.repo;
      if (source.path !== picked.path) throw new Error("Ruta no autorizada por el selector de prueba");
      const scope = source.meetingId ? {kind:"meeting", id:source.meetingId}
        : {kind:"profile", id:source.profile};
      const current = window.fixture.state.meetings.find(({id}) => id === source.currentMeetingId);
      const known = links.find((link) => link.path === source.path && link.scope.kind === "profile" && link.scope.id === scope.id);
      if (scope.kind === "profile" && current?.excludedSourceIds?.includes(known?.id)) {
        current.excludedSourceIds = current.excludedSourceIds.filter((id) => id !== known.id);
        return known;
      }
      const row = {id:crypto.randomUUID(), ...source, label:picked.label, scope, files:1,
        updatedAt:"2026-11-14T08:00:00Z", revision:1};
      if (delayNewIndex) {
        delayNewIndex = false;
        Object.assign(row, {files:0, updatedAt:undefined, indexing:true});
      }
      links.push(row);
      save();
      return row;
    },
    wb_local_context_update: ({sourceId, allowGemini, wholeFiles}) => {
      const link = get(sourceId);
      Object.assign(link, {allowGemini, wholeFiles});
      save();
      return link;
    },
    wb_local_context_undecided: () => {
      if (undecidedFails) throw new Error("El índice de prueba está ocupado");
      return undecided;
    },
    wb_local_context_decide: ({choices}) => {
      if (decideFails) throw new Error("No se pudo guardar el permiso de prueba");
      undecided = undecided.filter(({id}) => !choices.some((choice) => choice.id === id));
      sessionStorage.setItem("wb-undecided-fixtures", JSON.stringify(undecided));
    },
    wb_local_context_reindex: ({sourceId}) => {
      const link = get(sourceId);
      link.revision += 1;
      stale.delete(sourceId);
      save();
      return link;
    },
    wb_local_context_unlink: ({sourceId}) => {
      const index = links.findIndex((link) => link.id === sourceId);
      if (index !== -1) links.splice(index, 1);
      save();
    },
    wb_local_context_resolve: ({meetingId, citationId}) => {
      const source = visible(meetingId).find((item) => ref(item).id === citationId);
      if (!source || stale.has(source.id)) throw new Error("La fuente cambió o ya no está autorizada.");
      return {...ref(source), changed:false};
    },
    wb_local_context_open: () => {},
    wb_local_context_suggest_repo: ({path}) => path === data.note.path ? {path:data.repo.path, label:data.repo.label} : null,
  };
  bridge.invoke = async (name, args) => {
    if (name === "plugin:dialog|open" && (args.options.directory || args.options.filters?.some((filter) => filter.extensions.includes("md")))) {
      calls.push({name, args});
      return args.options.directory ? data.repo.path : data.note.path;
    }
    if (name in handlers) {
      calls.push({name, args:args && JSON.parse(JSON.stringify(args))});
      return structuredClone(handlers[name](args ?? {}));
    }
    if (name === "wb_ask" && Object.values(data.questions).includes(args.ask.question)) {
      calls.push({name, args:JSON.parse(JSON.stringify(args))});
      const {meetingId, requestId, provider, question, previousReplyId} = args.ask;
      const cloud = provider === "gemini_flash" || provider === "gemini_live";
      const kind = question === data.questions.repo ? "git" : "obsidian";
      const selected = visible(meetingId).filter((source) => source.kind === kind && !stale.has(source.id)
        && (!cloud || source.allowGemini));
      const previous = answers.get(previousReplyId);
      const safePrevious = previous?.meetingId === meetingId && (!cloud || previous.sources.every((source) => get(source.sourceId)?.allowGemini));
      const sources = selected.map(ref);
      providerInputs.push({provider, requestId, question, sources, previous:safePrevious ? previous.text : undefined});
      const text = !sources.length ? "La búsqueda no encontró una fuente autorizada." : kind === "obsidian"
        ? `Se documentaron 37 días. ${data.privateNote}` : "El checkout de trabajo establece 3 reintentos.";
      answers.set(requestId, {meetingId, text, sources});
      return {text, sources, proposal:!!sources.length, provider, model:"simulado", elapsedMs:30};
    }
    if (name === "wb_search" && args.query === "ASTER-LOCAL-REVIEW-9473") {
      calls.push({name, args});
      return { sources: visible(args.meetingId).filter((item) => item.kind === "obsidian" && !stale.has(item.id)).map(ref) };
    }
    return invoke(name, args);
  };
  window.localFixture = {links, providerInputs, markStale: (id) => stale.add(id),
    delayIndex: () => { delayNewIndex = true; },
    failDecision: (fails) => { decideFails = fails; },
    failUndecided: (fails) => { undecidedFails = fails; sessionStorage.setItem("wb-undecided-fails", fails ? "yes" : "no"); },
    askAbout: (sources) => sessionStorage.setItem("wb-undecided-fixtures", JSON.stringify(sources)),
    finishIndex: () => {
      const indexing = links.find((link) => link.indexing);
      Object.assign(indexing, {files:1, updatedAt:"2026-11-14T08:00:00Z", indexing:false});
      save();
    },
  };
}
"""


def run(page, url, artifacts, check):
    from playwright.sync_api import expect

    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_default_timeout(8000)
    page.goto(url, wait_until="networkidle")
    page.get_by_role("heading", name="Reuniones", exact=True).wait_for()
    results = []

    def capture(name):
        if artifacts:
            artifacts.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=artifacts / name, full_page=True)

    def button(name, scope=page):
        return scope.get_by_role("button", name=name, exact=isinstance(name, str))

    def setup(title, interview=False):
        button("Nueva reunión").click()
        if interview:
            page.get_by_role("radio", name=re.compile("Entrevista")).check()
        page.get_by_label("Nombre", exact=True).fill(title)

    def create(title):
        button("Continuar").click()
        expect(page.get_by_label("Proveedor de respuestas", exact=True)).to_have_value("ollama")
        button("Crear reunión").click()
        expect(page.get_by_role("heading", name=title, exact=True)).to_be_visible()

    def ask(question, expected):
        field = page.get_by_label("Pregunta para el asistente", exact=True)
        field.fill(question)
        field.press("Enter")
        card = page.locator(".suggestion").filter(has=page.get_by_role("heading", name=question, exact=True)).first
        expect(card.get_by_text(expected, exact=True)).to_be_visible()
        return card, page.evaluate("localFixture.providerInputs.at(-1)")

    def details(label):
        summary = page.locator("summary").filter(has_text=label)
        if not summary.evaluate("(el) => el.parentElement.open"):
            summary.click()

    def close_dialog():
        button("Cerrar", page.get_by_role("dialog")).click()

    def expect_source_count(count):
        summary = page.locator(".documents > summary").filter(has_text="Fuentes y adjuntos")
        expect(summary.locator("span")).to_have_text(str(count))

    def manage_sources():
        details("Fuentes y adjuntos")
        button(re.compile(r"^Fuentes locales(?:\s*\d+)?$")).click()
        expect(page.get_by_role("dialog", name="Fuentes locales")).to_be_visible()

    no_match = "La búsqueda no encontró una fuente autorizada."
    vault_reply = f"Se documentaron 37 días. {PRIVATE_NOTE}"
    repo_reply = "El checkout de trabajo establece 3 reintentos."
    start = perf_counter()
    setup("Contexto autorizado Aster")
    details("Fuentes locales")
    button("Añadir nota Markdown").click()
    expect(button("Autorizar repositorio")).to_be_visible()
    expect(page.get_by_label(re.compile(r"Alcance de .*wb-aster-service"))).to_have_count(0)
    button("Autorizar repositorio").click()
    note_access = page.get_by_label(re.compile(r"Permitir el envío a la nube para .*retención"))
    repo_access = page.get_by_label(re.compile(r"Permitir el envío a la nube para .*wb-aster-service"))
    expect(note_access).not_to_be_checked()
    expect(repo_access).not_to_be_checked()
    expect(page.get_by_label(re.compile(r"Alcance de .*retención"))).to_have_value("meeting")
    page.get_by_label(re.compile(r"Alcance de .*wb-aster-service")).select_option("profile")
    create("Contexto autorizado Aster")
    page.wait_for_function("localFixture.links.length === 2")
    linked = page.evaluate("localFixture.links")
    assert [item["scope"]["kind"] for item in linked] == ["meeting", "profile"]
    assert all(not item["allowGemini"] and not item["wholeFiles"] for item in linked)
    expect_source_count(2)
    expect(page.locator(".source-access-note")).to_have_text("2 fuentes enlazadas · 2 disponibles para Ollama")
    check(results, "Attachment count includes a meeting note and inherited profile repository with local-only defaults", start)

    start = perf_counter()
    local_note, note_input = ask(NOTE_QUERY, vault_reply)
    note_quote = button(re.compile(r"Política de retención.*Recibos"), local_note)
    note_quote.click()
    expect(page.get_by_role("dialog").get_by_text("El plazo documentado es de 37 días.", exact=False)).to_be_visible()
    button("Abrir archivo original", page.get_by_role("dialog")).click()
    assert page.evaluate("fixture.calls.some(({name}) => name === 'wb_local_context_open')")
    close_dialog()
    local_repo, repo_input = ask(REPO_QUERY, repo_reply)
    git_label = f"{REPO}:src/invoice.ts · línea 1 · Cambios locales"
    git_quote = button(git_label, local_repo)
    git_quote.click()
    expect(page.get_by_role("dialog").get_by_text("attempts: 3", exact=False)).to_be_visible()
    capture("local-context-citation.png")
    close_dialog()
    assert note_input["sources"][0]["heading"] == "Recibos"
    assert repo_input["sources"][0]["dirty"] is True
    assert "commit" not in repo_input["sources"][0]
    meeting_search = page.get_by_label("Buscar en la reunión", exact=True)
    meeting_search.fill("ASTER-LOCAL-REVIEW-9473")
    button(re.compile(r"Política de retención.*Recibos"), page.locator(".search-results")).click()
    expect(page.get_by_role("dialog").get_by_text("El plazo documentado es de 37 días.", exact=False)).to_be_visible()
    close_dialog()
    meeting_search.clear()
    check(results, "Ollama proposals open a Markdown heading and Git working-copy lines in local previews", start)

    start = perf_counter()
    _, previous = ask(NOTE_QUERY, vault_reply)
    provider = page.locator(".provider-select select")
    provider.select_option("gemini_flash")
    expect(page.locator(".source-access-note")).to_have_text("2 fuentes enlazadas · 0 disponibles para Gemini")
    _, blocked = ask(FOLLOW_UP, no_match)
    assert blocked["provider"] == "gemini_flash" and blocked["sources"] == []
    assert blocked.get("previous") is None
    request = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_ask').at(-1).args.ask")
    assert "previousReply" not in request, "Provider IPC must carry an opaque request ID, never verbatim history"
    assert request.get("previousReplyId") in (None, previous["requestId"])
    assert "ASTER-LOCAL-REVIEW" not in json.dumps(request)

    manage_sources()
    note_row = page.get_by_role("dialog").locator(".local-source").filter(has=note_access)
    note_files = page.get_by_label(re.compile(r"Enviar archivos completos de .*retención"))
    access = lambda: page.evaluate("localFixture.links.filter(({kind}) => kind === 'obsidian').map(({allowGemini, wholeFiles}) => [allowGemini, wholeFiles])[0]")
    expect(note_row).to_contain_text("No sale de este Mac.")
    expect(note_files).to_have_count(0)
    note_access.check()
    expect(note_access).to_be_checked()
    # Allowing excerpts is never allowing whole files.
    expect(note_files).not_to_be_checked()
    expect(note_row).to_contain_text("Gemini recibe extractos relacionados con cada pregunta. Un archivo corto puede ir entero.")
    # What it allows is said before it is allowed.
    expect(note_files).to_have_accessible_description(re.compile("Con «Archivos completos» suele responder mejor y puede recibir archivos enteros de esta fuente en cada pregunta"))
    capture("local-context-excerpts.png")
    assert access() == [True, False]
    note_files.check()
    expect(note_files).to_be_checked()
    expect(note_row).to_contain_text("Gemini puede recibir archivos enteros de esta fuente en cada pregunta")
    capture("local-context-whole-files.png")
    assert access() == [True, True]
    note_access.uncheck()
    expect(note_files).to_have_count(0)
    assert access() == [False, False]
    note_access.check()
    expect(note_files).not_to_be_checked()
    expect(page.get_by_role("dialog").get_by_role("status").filter(has_text="1 disponible para Gemini")).to_be_visible()
    close_dialog()
    expect(page.locator(".source-access-note")).to_have_text("2 fuentes enlazadas · 1 disponible para Gemini")
    _, shared = ask(FOLLOW_UP, vault_reply)
    assert shared["provider"] == "gemini_flash" and len(shared["sources"]) == 1
    assert shared["sources"][0]["kind"] == "obsidian"
    _, still_local = ask(REPO_QUERY, no_match)
    assert still_local["sources"] == []
    manage_sources()
    note_access.uncheck()
    expect(note_access).not_to_be_checked()
    capture("local-context-ui.png")
    close_dialog()
    _, revoked = ask(FOLLOW_UP, no_match)
    assert revoked["sources"] == [] and revoked.get("previous") is None
    expect(page.locator(".source-access-note")).to_have_text("2 fuentes enlazadas · 0 disponibles para Gemini")
    provider.select_option("ollama")
    check(results, "Provider switch passes no raw private history and UI controls authorize or revoke each source independently", start)

    start = perf_counter()
    local_repo, live_repo_input = ask(REPO_QUERY, repo_reply)
    git_quote = button(git_label, local_repo)
    repo_source_id = live_repo_input["sources"][0]["sourceId"]
    page.evaluate("(id) => localFixture.markStale(id)", repo_source_id)
    git_quote.click()
    expect(page.get_by_role("alert").filter(has_text="La fuente cambió o ya no está autorizada.")).to_be_visible()
    manage_sources()
    button(re.compile(r"Reindexar .*wb-aster-service")).click()
    page.wait_for_function("(id) => localFixture.links.find((link) => link.id === id).revision === 2", arg=repo_source_id)
    close_dialog()
    repo_after, updated_repo = ask(REPO_QUERY, repo_reply)
    assert updated_repo["sources"][0]["id"] != repo_input["sources"][0]["id"]
    button(git_label, repo_after).click()
    expect(page.get_by_role("dialog")).to_be_visible()
    close_dialog()
    manage_sources()
    button(re.compile(r"Retirar .*retención")).click()
    expect(note_access).to_have_count(0)
    close_dialog()
    expect_source_count(1)
    _, removed = ask(NOTE_QUERY, no_match)
    assert removed["sources"] == []
    check(results, "Stale citation reports invalidation and unlink updates the count and next lookup", start)

    start = perf_counter()
    button("Reuniones").click()
    setup("Reunión sin fuentes elegidas")
    include = page.get_by_role("checkbox", name=re.compile(r"Incluir .*wb-aster-service.* en esta sesión"))
    expect(include).not_to_be_checked()
    expect(page.get_by_text("Elige las fuentes del perfil que quieras usar en esta sesión.", exact=True)).to_be_visible()
    capture("profile-sources-unselected.png")
    create("Reunión sin fuentes elegidas")
    unused = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_create_meeting').at(-1).args.excludedSourceIds")
    assert unused == page.evaluate("localFixture.links.filter(({scope}) => scope.kind === 'profile').map(({id}) => id)"), unused
    expect_source_count(0)
    ask(REPO_QUERY, no_match)
    # Adding again a profile source that this session left out says which permissions it brings.
    page.evaluate("localFixture.links.filter(({scope}) => scope.kind === 'profile').forEach((link) => Object.assign(link, {allowGemini:true, wholeFiles:true}))")
    manage_sources()
    page.get_by_label("Alcance de las nuevas fuentes", exact=True).select_option("profile")
    button("Añadir repositorio Git", page.get_by_role("dialog")).click()
    expect(page.get_by_role("dialog").get_by_role("status").filter(has_text="ya estaba en el perfil y conserva sus permisos: Gemini puede recibir archivos completos.")).to_be_visible()
    expect(repo_access).to_be_checked()
    repo_access.uncheck()
    expect(page.get_by_role("dialog").get_by_text("ya estaba en el perfil")).to_have_count(0)
    close_dialog()
    expect_source_count(1)
    button("Reuniones").click()
    setup("Segunda reunión del perfil")
    include.check()
    create("Segunda reunión del perfil")
    expect_source_count(1)
    ask(REPO_QUERY, repo_reply)
    ask(NOTE_QUERY, no_match)
    button("Reuniones").click()
    setup("Entrevista de otro perfil", interview=True)
    create("Entrevista de otro perfil")
    expect_source_count(0)
    ask(REPO_QUERY, no_match)
    check(results, "Profile source joins a new session only when chosen and stays out of another profile", start)

    start = perf_counter()
    manage_sources()
    page.evaluate("localFixture.delayIndex()")
    button("Añadir nota Markdown", page.get_by_role("dialog")).click()
    expect(note_access).to_be_visible()
    close_dialog()
    expect_source_count(1)
    expect(page.locator(".source-access-note")).to_have_text("1 fuente enlazada · 0 disponibles para Ollama · Indexando…")
    page.evaluate("localFixture.finishIndex()")
    expect(page.locator(".source-access-note")).to_have_text("1 fuente enlazada · 1 disponible para Ollama")
    check(results, "A new source updates both counts when indexing completes after closing the source panel", start)

    # The notes of an interview have their own reading and never go whole with a question.
    start = perf_counter()
    manage_sources()
    note_access.check()
    expect(note_row).to_contain_text("Gemini recibe extractos relacionados con cada pregunta.")
    expect(note_files).to_have_count(0)
    expect(note_row).not_to_contain_text("Archivos completos")
    close_dialog()
    check(results, "The notes of an interview only offer excerpts", start)

    # Folders linked before whole files had their own permission are asked about once.
    start = perf_counter()
    request = page.get_by_role("dialog", name="¿Enviar archivos completos a Gemini?")
    heading = page.get_by_role("heading", name="Reuniones", exact=True)
    decisions = lambda: page.evaluate("fixture.calls.filter(({name}) => name === 'wb_local_context_decide').map(({args}) => args.choices)")
    reopen = lambda: (page.goto(url, wait_until="networkidle"), heading.wait_for())
    folders = [{"id": f"folder-{number}", "kind": "git" if number % 2 else "obsidian", "label": f"carpeta-{number}",
        "path": f"/demo/proyectos/carpeta-{number}"} for number in range(1, 10)]
    reopen()
    expect(request).to_have_count(0)
    page.evaluate("(folders) => localFixture.askAbout(folders)", folders)
    reopen()
    expect(request).to_be_visible()
    boxes = request.get_by_role("listitem").get_by_role("checkbox")
    every = request.get_by_role("checkbox", name="Todas (9)", exact=True)
    expect(boxes).to_have_count(9)
    assert not any(box.is_checked() for box in boxes.all()), "Nothing is allowed beforehand"
    expect(request).to_contain_text("en cada pregunta pueden salir de este Mac archivos que no menciones")
    expect(button("Guardar", request)).to_be_in_viewport()
    capture("whole-files-request.png")
    # Leaving it for later saves nothing, and it comes back only when the app opens again.
    button("Decidir más tarde", request).click()
    expect(request).to_have_count(0)
    setup("Reunión sin responder")
    page.keyboard.press("Escape")
    button("Descartar preparación").click()
    expect(heading).to_be_visible()
    expect(request).to_have_count(0)
    assert decisions() == []
    reopen()
    every.check()
    assert all(box.is_checked() for box in boxes.all())
    every.uncheck()
    boxes.nth(0).check()
    boxes.nth(2).check()
    assert every.evaluate("(input) => input.indeterminate")
    page.evaluate("localFixture.failDecision(true)")
    button("Guardar", request).click()
    expect(request.get_by_role("alert")).to_have_text("No se pudo guardar el permiso de prueba")
    expect(boxes.nth(2)).to_be_checked()
    page.evaluate("localFixture.failDecision(false)")
    button("Guardar", request).click()
    expect(request).to_have_count(0)
    assert decisions()[-1] == [{"id": folder["id"], "wholeFiles": index in (0, 2)} for index, folder in enumerate(folders)]
    reopen()
    expect(request).to_have_count(0)
    # A busy index is asked again the next time the library is free, with what is pending by then.
    page.evaluate("(folders) => { localFixture.askAbout(folders); localFixture.failUndecided(true); }", folders[:3])
    reopen()
    expect(request).to_have_count(0)
    page.evaluate("localFixture.failUndecided(false)")
    button("Ajustes").click()
    close_dialog()
    expect(boxes).to_have_count(3)
    button("Decidir más tarde", request).click()
    # A folder left out says when another one that is allowed holds the same files.
    nested = [{"id": "notes", "kind": "obsidian", "label": "Notas", "path": "/demo/Notas"},
        {"id": "clients", "kind": "obsidian", "label": "Clientes", "path": "/demo/Notas/Clientes"},
        {"id": "code", "kind": "git", "label": "Notas", "path": "/demo/Notas"},
        {"id": "other", "kind": "obsidian", "label": "Notas2", "path": "/demo/Notas2"}]
    page.evaluate("(folders) => localFixture.askAbout(folders)", nested)
    reopen()
    shared = request.get_by_text("Comparte archivos con «Notas», que sí has marcado. Esos podrán ir enteros.")
    expect(shared).to_have_count(0)
    boxes.nth(1).check()
    expect(request.get_by_text("Comparte archivos con «Clientes», que sí has marcado.")).to_have_count(2)
    boxes.nth(1).uncheck()
    boxes.nth(0).check()
    expect(shared).to_have_count(2)
    expect(request.get_by_role("listitem").nth(3)).not_to_contain_text("Comparte archivos")
    expect(request.get_by_role("checkbox", name="Git · /demo/Notas")).to_have_count(1)
    capture("whole-files-request-shared.png")
    boxes.nth(1).check()
    boxes.nth(2).check()
    expect(shared).to_have_count(0)
    button("Decidir más tarde", request).click()
    # A single folder needs no shortcut, and a small window keeps the actions in view.
    page.set_viewport_size({"width": 520, "height": 480})
    page.evaluate("(folders) => localFixture.askAbout(folders)", folders)
    reopen()
    expect(button("Guardar", request)).to_be_attached()
    assert request.evaluate("(dialog) => dialog.scrollWidth <= dialog.clientWidth")
    capture("whole-files-request-small.png")
    page.evaluate("(folders) => localFixture.askAbout(folders)", folders[:1])
    reopen()
    expect(boxes).to_have_count(1)
    expect(every).to_have_count(0)
    button("Guardar", request).click()
    assert decisions()[-1] == [{"id": "folder-1", "wholeFiles": False}]
    page.set_viewport_size({"width": 1280, "height": 900})
    check(results, "Folders linked earlier are asked about whole files once, with nothing chosen beforehand", start)

    assert not errors, errors
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:5173")
    parser.add_argument("--artifacts", type=Path)
    fixture_options = parser.add_mutually_exclusive_group()
    fixture_options.add_argument("--fixture-dir", type=Path, help="Only write synthetic macOS test inputs to this new directory")
    fixture_options.add_argument("--pilot-fixture-dir", type=Path, help="Write the mixed, hand-labelled native corpus and its gold cases")
    args = parser.parse_args()

    if args.fixture_dir:
        root = args.fixture_dir.resolve()
        root.mkdir(parents=True, exist_ok=False)
        print(json.dumps(fixture_tree(root), ensure_ascii=False, indent=2))
        return
    if args.pilot_fixture_dir:
        root = args.pilot_fixture_dir.resolve()
        root.mkdir(parents=True, exist_ok=False)
        manifest = root / "pilot.json"
        manifest.write_text(json.dumps(pilot_fixture(root), ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(manifest)
        return

    from playwright.sync_api import sync_playwright

    testing = runpy.run_path(str(Path(__file__).with_name("test-whisperbuddy-ui.py")))
    with TemporaryDirectory(prefix="whisperbuddy-local-context-") as tmp:
        data = fixture_tree(Path(tmp))
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(channel="chrome", headless=True)
            try:
                page = browser.new_page(locale="es-ES", viewport={"width": 1280, "height": 900})
                page.add_init_script(f"({testing['MOCK']})({{turns:[], controls:[]}}); ({LOCAL_MOCK})({json.dumps(data, ensure_ascii=False)});")
                results = run(page, args.url, args.artifacts, testing["check"])
            finally:
                browser.close()
    evidence = {"environment": "Chromium real / puente Tauri y modelos simulados", "results": results}
    if args.artifacts:
        args.artifacts.mkdir(parents=True, exist_ok=True)
        (args.artifacts / "local-context-ui.json").write_text(
            json.dumps(evidence, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )


if __name__ == "__main__":
    main()

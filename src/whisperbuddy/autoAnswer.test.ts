import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Caption } from "./api";
import { AutoAnswer, autoAnswerClock, isQuestion } from "./autoAnswer";

const caption = (id: string, text: string, startMs = 0, speaker = "Entrevistadora"): Caption => ({
  id, text, startMs, endMs: startMs + 1_000, channel: "system", speaker,
});

describe("Automatic answer question detection", () => {
  it.each([
    "What's the identifier for the invoice?",
    "¿Quién se encarga de la lista de exportación?",
    "What is the approved staging budget?",
    "¿Podemos activar la integración de Slack?",
    "¿Puedes activar las alertas?",
    "¿El SLA es 99.95% o 99.99%?",
    "¿Podemos lanzar v1.2 hoy?",
    "¿Migramos al servicio v1.2.3 esta semana?",
    "How should we export the billing record?",
    "Actually, I mean the test export endpoint. Which format should it return?",
    "Can we send the invoice by email?",
    "¿Cuántas incidencias contiene el informe de auditoría?",
    "What was the staging retry limit?",
    "¿Qué fecha dimos para la lista de exportación?",
    "What did we agree on about data retention? Is the later suggestion approved?",
    "Walk me through a time you disagreed with your manager.",
    "Cuéntame cómo resolviste ese desacuerdo.",
    "¿Cómo diseñarías el servicio si aumenta la carga?",
    "Okay, could you explain what changed in the migration",
    "Wait a second, how many users can join the trial now?",
    "Hang on, which account owns the invoice?",
    "Just a moment, what happens when the import fails?",
    "Okay, hold on a minute, can we approve the rollout?",
    "Un momento, qué fecha acordamos para las pruebas?",
    "Espera un segundo, quién valida el presupuesto?",
    "Espérate, podemos publicar el informe ahora?",
    "Puedes explicar cómo revisaste los criterios de aceptación",
    "Do you use Redis?",
    "¿Usas Redis en producción?",
    "What if the client retries?",
    "Could you clarify why the score changed after the migration?",
    "Como podemos recuperar los reportes del mes pasado",
    "Que hacemos si vuelve a fallar el trabajo",
    "Cuando podemos activar el entorno de prueba",
    "Qué es la política de reintentos",
    "Que es una cola de mensajes?",
    "Para este caso, ¿la API devuelve el cursor al final?",
    "¿Qué significa eso? Básicamente, quiero saber cuándo se vuelve a calcular el total.",
    "What does that mean? Basically, I was wondering if the retries are ordered.",
    "Cuando hablé con Ana, ¿quién debía aprobar el despliegue? Al final, Ana me dijo que lo pasaría por el comité. ¿Puedes confirmar su fecha?",
    "Después de hablar con Sergio, ¿quién puede aprobar el despliegue?",
  ])("detects a complete actionable question or prompt %s", (text) => {
    expect(isQuestion(text)).toBe(true);
  });

  it.each([
    "Oh, qué bueno. ¿Vas a compartir el informe de...",
    "What would you recommend about...",
    "¿Cómo podemos enviar el",
    "Tell me about…",
    "Is it a...?",
    "???",
    "¿?",
    "Oh, right?",
    "Wait a second, um...",
    "Un momento, por favor.",
    "Hold on, can everyone hear me?",
    "Espera un segundo, me escuchas bien?",
    "Wait a second, how many users can join is still under review.",
    "Un momento, podemos activar la integración el lunes.",
    "Wait a second, she asked how many customers were accepted?",
    "Espera, nos preguntaron quién revisaba los permisos.",
    "Hold on a minute, “Who owns the checklist?”",
    "Espera un momento, ¿quién lo diría?",
    "Wait a second, who would have thought?",
    "Hang on, what does that mean? Basically, it resets the counter.",
    "So, you know?",
    "¿Me explico?",
    "How are you doing?",
    "¿Qué tal todo?",
    "¿Me escuchas?",
    "¿Puedes activar el micrófono?",
    "¿Puedes activar tu cámara?",
    "¿Se corta mi audio?",
    "¿Quién valida?",
    "Can everyone hear me?",
    "How you handled it was great.",
    "Qué bueno verte.",
    "Como ya hablamos, seguimos pendientes.",
    "No sé qué tenemos que hacer.",
    "Podemos activar la integración de Slack.",
    "Hay varios cambios para producción.",
    "Tenemos que revisar la lista.",
    "He asked, “Can we send the invoice by email?”",
    "The checklist is ready, right?",
    "¿Y el presupuesto?",
    "¿Por qué?",
    "Como ejemplos concretos del diseño.",
    "Como que después abrieron otra ventana.",
    "Que durante la tarde lo revisen.",
    "que es todo lo malo.",
    "que son las tareas anteriores.",
    "Entonces cuando pase a producción.",
    "Y sabes que la revisión se queda pendiente, ¿no?",
    "Eso es parte de la propuesta, ¿cierto?",
    "¿Cómo se llama? El catálogo de facturas. ¿Cómo se llama?",
    "¿Qué significa eso? Básicamente, se vuelve a leer el valor guardado.",
    "We use an adapter. What does that do? Basically, it converts older records.",
    "Y qué más, tenía que ordenar los pagos pendientes, ¿verdad?",
    "Ella preguntó: «¿Dónde se publica el informe mensual?»",
    "Entonces, justo hablar con Ana, ¿y quién va a aprobar el cambio? ¿Quién decide? Al final, Ana me dice que el equipo va a tener un proceso para revisarlo.",
    "I spoke with Alex: who owns the rollout? Who approves it? In the end, Alex told me that the review team owns the decision.",
  ])("ignores filler, quotation, short ungrounded follow-up or incomplete speech %s", (text) => {
    expect(isQuestion(text)).toBe(false);
  });
});

describe("Automatic answer turn handling", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  function detector() {
    const ask = vi.fn();
    const cancel = vi.fn();
    return { ask, cancel, auto: new AutoAnswer(ask, cancel) };
  }

  function liveQuestion() {
    const { auto, ask } = detector();
    const remote = caption("live", "Which plan did we approve?");
    const origin = Date.now() - remote.endMs - 250;
    auto.liveLevel(8);
    for (let i = 0; i < 6; i++) {
      vi.advanceTimersByTime(150);
      auto.liveLevel(19);
    }
    return { auto, ask, remote, origin };
  }

  it.each(["gemini_live", "gemini_flash"] as const)("credits observed quiet and keeps a cancellation window for %s", (provider) => {
    const { auto, ask, remote, origin } = liveQuestion();
    auto.feed(remote, true, autoAnswerClock(provider, origin));
    vi.advanceTimersByTime(150);
    auto.liveLevel(16);
    vi.advanceTimersByTime(69);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(remote.text, remote.id);
  });

  it.each(["demo", "ollama"] as const)("keeps the existing local delay on %s", (provider) => {
    const { auto, ask, remote, origin } = liveQuestion();
    auto.feed(remote, true, autoAnswerClock(provider, origin));
    vi.advanceTimersByTime(150);
    auto.liveLevel(16);
    vi.advanceTimersByTime(849);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(remote.text, remote.id);
  });

  it("withdraws a Flash question when the speaker starts correcting it during grace", () => {
    const { auto, ask, remote, origin } = liveQuestion();
    auto.feed(remote, true, autoAnswerClock("gemini_flash", origin));
    vi.advanceTimersByTime(150);
    auto.liveLevel(12);
    auto.feed(caption("correction", "Actually, wait", 2_300), false);
    vi.advanceTimersByTime(1_200);
    expect(ask).not.toHaveBeenCalled();
  });

  it("only credits the measured quiet interval after the end of the turn", () => {
    const { auto, ask, remote, origin } = liveQuestion();
    auto.feed(remote, true, origin + 600); // Voice ended 550 ms ago.
    for (let i = 0; i < 2; i++) {
      vi.advanceTimersByTime(150);
      auto.liveLevel(31);
    }
    vi.advanceTimersByTime(149);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(remote.text, remote.id);
  });

  it.each(["other provider", "no question mark", "future", "delayed ASR", "unknown end", "stale meter",
    "gap", "reconnected", "new audio", "no fresh level", "clock jump"])("keeps the full delay for %s", (condition) => {
    const { auto, ask, remote, origin } = liveQuestion();
    if (condition === "no question mark") remote.text = "Which plan did we approve";
    if (condition === "unknown end") remote.endMs = remote.startMs;
    if (condition === "stale meter") vi.advanceTimersByTime(350);
    if (condition === "reconnected") { auto.liveLevel(); auto.liveLevel(3); }
    const start = condition === "other provider" ? undefined : condition === "future" ? origin + 2_000
      : condition === "delayed ASR" ? origin - 2_000 : origin;
    auto.feed(remote, true, start);
    vi.advanceTimersByTime(150);
    if (condition !== "no fresh level") auto.liveLevel(15);
    if (condition === "clock jump") vi.setSystemTime(Date.now() + 400);
    if (condition === "gap") auto.liveLevel();
    if (condition === "new audio") auto.liveLevel(540);
    vi.advanceTimersByTime(849);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(remote.text, remote.id);
  });

  it("restarts the full quiet period on a new partial and honors a reset during Live grace", () => {
    const { auto, ask, remote, origin } = liveQuestion();
    auto.feed(remote, true, origin);
    vi.advanceTimersByTime(150);
    auto.liveLevel(15);
    auto.feed(caption("more", "Um, okay", 1_800), false);
    vi.advanceTimersByTime(999);
    expect(ask).not.toHaveBeenCalled();
    auto.reset();
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();
  });

  it("waits for a final remote turn and one second of quiet", () => {
    const { auto, ask } = detector();
    const remote = caption("remote", "How should we export the billing record?");
    auto.feed({ ...remote, id: "mic", channel: "mic" }, true);
    auto.feed(remote, false);
    vi.advanceTimersByTime(1_500);
    expect(ask).not.toHaveBeenCalled();
    auto.feed(remote, true);
    vi.advanceTimersByTime(999);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(remote.text, remote.id);
  });

  it("keeps the original question and turn after a spoken pause request", () => {
    const { auto, ask } = detector();
    const remote = caption("trial", "Wait a second, how many users can join the trial now?");
    auto.feed(remote, true);
    vi.advanceTimersByTime(999);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(remote.text, remote.id);
  });

  it("asks the marked question and anchors it to the full confirmed turn", () => {
    const { auto, ask } = detector();
    const remote = caption("pipeline-question", "Una iteración del pipeline. ¿Por qué están pidiendo eso? Sí, antes.");
    auto.feed(remote, false);
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();
    auto.feed(remote, true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith("¿Por qué están pidiendo eso?", remote.id);
  });

  it.each([
    "Los fragmentos llegan desordenados y el lector solo admite una pasada. ¿Cómo los procesarías?",
    "Un proceso sigue escribiendo mientras otro lee. ¿Qué riesgo hay y cómo lo solucionarías?",
    "Sin conexión, ¿cómo podemos validar el formulario?",
    "Si falla un nodo, ¿cómo lo recuperarías? Sin reiniciar.",
    "No hay espacio para otra copia. ¿Qué recomiendas para reducir el consumo?",
    "The input is larger than memory. How would you process it?",
  ])("keeps the problem and constraints with an engineering request: %s", (text) => {
    const { auto, ask } = detector();
    const remote = caption("problem", text);
    auto.feed(remote, false);
    vi.advanceTimersByTime(1_100);
    expect(ask).not.toHaveBeenCalled();
    auto.feed(remote, true);
    vi.advanceTimersByTime(999);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(text, remote.id);
  });

  it.each([
    ["Bueno, vale, a ver, ¿cómo lo harías?", "¿cómo lo harías?"],
    ["¿Puedes activar tu micrófono? ¿Cómo probarías el algoritmo?", "¿Cómo probarías el algoritmo?"],
    ["Los datos no caben en memoria. ¿Cómo los leerías? Sí, vale.", "Los datos no caben en memoria. ¿Cómo los leerías?"],
    ["Las pruebas se publicaron esta mañana. ¿Quién las revisó?", "¿Quién las revisó?"],
    [`La cadena no se puede codificar: ${"á".repeat(2_000)}. ¿Cómo la convertirías?`, "¿Cómo la convertirías?"],
  ])("keeps the question separate from small talk and acknowledgements: %s", (text, expected) => {
    const { auto, ask } = detector();
    auto.feed(caption("turn", text), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith(expected, "turn");
  });

  it("keeps the same quiet window for a final engineering question and ignores an earlier turn", () => {
    const { auto, ask, remote, origin } = liveQuestion();
    auto.feed(caption("earlier", "Estamos pendientes de revisar el contrato."), true);
    remote.text = "El lector solo admite una pasada. ¿Cómo lo resolverías?";
    auto.feed(remote, true, origin);
    vi.advanceTimersByTime(150);
    auto.liveLevel(16);
    vi.advanceTimersByTime(69);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(remote.text, remote.id);
  });

  it("does not turn a detached relative clause into a new request", () => {
    const { auto, ask } = detector();
    auto.feed(caption("context", "Aquí quedaron las alertas de las últimas ejecuciones."), true);
    auto.feed(caption("relative", "que es todo lo malo.", 1_300), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();
  });

  it("preserves a clarification that changes what the speaker is asking", () => {
    const { auto, ask } = detector();
    const remote = caption("clarification", "¿Qué significa eso? Quiero saber cuándo se vuelve a calcular el total.");
    auto.feed(remote, true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith(remote.text, remote.id);
  });

  it("joins adjacent fragments from the same speaker only after a complete final question", () => {
    const { auto, ask } = detector();
    auto.feed(caption("start", "¿Cómo podemos enviar el…"), true);
    auto.feed(caption("finish", "informe de auditoría?", 1_300), false);
    vi.advanceTimersByTime(1_500);
    expect(ask).not.toHaveBeenCalled();
    auto.feed(caption("finish", "informe de auditoría?", 1_300), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith("¿Cómo podemos enviar el informe de auditoría?", "finish");
  });

  it("ignores a similar fragment from another speaker or after a long gap", () => {
    const { auto, ask } = detector();
    auto.feed(caption("start", "¿Cómo podemos enviar el…"), true);
    auto.feed(caption("another", "informe de auditoría?", 1_300, "Otro invitado"), true);
    auto.feed(caption("second-start", "¿Cómo podemos enviar el…", 7_000), true);
    auto.feed(caption("too-late", "informe de auditoría?", 14_000), true);
    vi.advanceTimersByTime(2_000);
    expect(ask).not.toHaveBeenCalled();
  });

  it("deduplicates final events and nearby repeats without canceling the active answer", () => {
    const { auto, ask, cancel } = detector();
    const first = caption("first", "What's the identifier for the invoice?");
    auto.feed(first, true);
    vi.advanceTimersByTime(1_000);
    auto.feed(first, false);
    auto.feed(first, true);
    auto.feed(caption("repeat", "What's the identifier for the invoice.", 1_300), true);
    vi.advanceTimersByTime(1_000);
    expect(cancel).not.toHaveBeenCalled();
    expect(ask).toHaveBeenCalledExactlyOnceWith(first.text, first.id);
  });

  it("ignores unrelated chatter and replaces an answer after a real correction", () => {
    const { auto, ask, cancel } = detector();
    const first = caption("first", "How should we export the billing record?");
    const revised = caption("correction", "Actually, I mean the test export endpoint. Which format should it return?", 4_000);
    auto.feed(first, true);
    vi.advanceTimersByTime(1_000);
    auto.feed(caption("filler", "Oh, qué bueno.", 1_600), false);
    expect(cancel).not.toHaveBeenCalled();
    auto.feed(revised, false);
    expect(cancel).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith(first.text, first.id);
    auto.feed(revised, true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenLastCalledWith(revised.text, revised.id);
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it("waits again after a filler interim without losing an already complete question", () => {
    const { auto, ask } = detector();
    const first = caption("question", "How should we export the billing record?");
    auto.feed(first, true);
    vi.advanceTimersByTime(800);
    auto.feed(caption("filler", "Oh, okay.", 1_800), false);
    vi.advanceTimersByTime(999);
    expect(ask).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ask).toHaveBeenCalledExactlyOnceWith(first.text, first.id);
  });

  it("uses specific nearby context for a short follow-up and never answers an isolated one", () => {
    const { auto, ask } = detector();
    auto.feed(caption("bare", "¿Por qué?"), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();
    auto.feed(caption("specific", "El equipo aplazó la migración por segunda vez.", 4_000), true);
    auto.feed(caption("follow", "¿Por qué?", 5_700), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith("El equipo aplazó la migración por segunda vez. ¿Por qué?", "follow");
  });

  it("uses a confirmed mic statement as context for a remote follow-up without answering the mic", () => {
    const { auto, ask } = detector();
    const local = caption("local", "We disabled automatic retries after the migration.");
    auto.feed({ ...local, channel: "mic" }, true);
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();
    auto.feed(caption("remote", "Why?", 2_100), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith(`${local.text} Why?`, "remote");
  });

  it.each(["¿Cómo se llama?", "What's it called?"])("grounds a naming follow-up in a completed thought %s", (query) => {
    const { auto, ask } = detector();
    auto.feed(caption("unguarded", query), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();

    const context = caption("context", "The project uses a different authentication library.");
    auto.feed(context, true);
    auto.feed(caption("follow-up", query, 1_300), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith(`${context.text} ${query}`, "follow-up");
  });

  it("does not dispatch a confirmation tag as a follow-up to nearby context", () => {
    const { auto, ask } = detector();
    auto.feed(caption("context", "Queda un paso pendiente para el proceso de facturación."), true);
    auto.feed(caption("tag", "Y ejecutamos las pruebas primero, ¿cierto?", 1_300), true);
    auto.feed(caption("english-tag", "And that finishes the audit, right?", 2_700), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();
  });

  it("drops a pending explanatory question when the same speaker answers it before dispatch", () => {
    const { auto, ask } = detector();
    auto.feed(caption("question", "¿Qué significa eso?"), true);
    vi.advanceTimersByTime(450);
    auto.feed(caption("answer", "Básicamente, se restaura la copia más reciente.", 1_300), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();
  });

  it("preserves a pending question when a later explanation comes from a different speaker", () => {
    const { auto, ask } = detector();
    auto.feed(caption("question", "What does that mean?"), true);
    vi.advanceTimersByTime(450);
    auto.feed(caption("other", "Basically, the rollback restores the previous snapshot.", 1_300, "Otro invitado"), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledExactlyOnceWith("What does that mean?", "question");
  });

  it("withdraws pending or active answers when the speaker takes back a question", () => {
    const { auto, ask, cancel } = detector();
    auto.feed(caption("question", "How should we export the billing record?"), true);
    auto.feed(caption("withdrawn", "Actually, never mind.", 1_300), true);
    vi.advanceTimersByTime(1_000);
    expect(ask).not.toHaveBeenCalled();
    auto.feed(caption("again", "How should we export the billing record?", 12_000), true);
    vi.advanceTimersByTime(1_000);
    auto.feed(caption("cancel", "Perdón, olvídalo.", 13_300), true);
    expect(cancel).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledTimes(1);
  });

  it("cancels generation and discards any queued answer when reset", () => {
    const { auto, ask, cancel } = detector();
    auto.feed(caption("first", "How should we export the billing record?"), true);
    vi.advanceTimersByTime(1_000);
    auto.feed(caption("second", "What was the staging retry limit?", 9_000), true);
    auto.reset();
    vi.advanceTimersByTime(1_000);
    expect(cancel).toHaveBeenCalledTimes(1);
    expect(ask).toHaveBeenCalledTimes(1);
  });

  it("keeps a second independent question for manual review when a live answer is slow", () => {
    const ask = vi.fn(), cancel = vi.fn(), missed = vi.fn();
    const auto = new AutoAnswer(ask, cancel, 1_000, missed);
    auto.feed(caption("first", "What did we agree about invoices?"), true);
    vi.advanceTimersByTime(1_100);
    const second = caption("second", "Who owns the billing endpoint?", 1_600);
    auto.feed(second, false);
    auto.feed(second, true);
    vi.advanceTimersByTime(1_000);
    expect(ask).toHaveBeenCalledTimes(1);
    expect(cancel).not.toHaveBeenCalled();
    expect(missed).toHaveBeenCalledExactlyOnceWith(second.text, second.id);
    auto.settled();
    vi.advanceTimersByTime(5_000);
    expect(ask).toHaveBeenCalledTimes(1);
  });

  it("preserves a displaced question during the quiet period and never auto-sends short prompts", () => {
    const ask = vi.fn(), missed = vi.fn();
    const auto = new AutoAnswer(ask, vi.fn(), 1_000, missed);
    const first = caption("first", "How do we export invoices?");
    auto.feed(first, true);
    auto.feed(caption("second", "Who owns the billing endpoint?", 1_600), true);
    vi.advanceTimersByTime(1_000);
    expect(missed).toHaveBeenCalledWith(first.text, first.id);
    auto.settled();
    auto.feed(caption("short", "¿Quién valida?", 2_900), true);
    expect(missed).toHaveBeenCalledWith("¿Quién valida?", "short");
    vi.advanceTimersByTime(5_000);
    expect(ask).toHaveBeenCalledTimes(1);
  });

  it("offers a manual check for an unpunctuated restatement of a restriction", () => {
    const ask = vi.fn(), missed = vi.fn();
    const auto = new AutoAnswer(ask, vi.fn(), 1_000, missed);
    auto.feed({ ...caption("policy", "No se puede activar el servicio de pagos sin permiso."), channel: "mic" }, true);
    const ambiguous = caption("possible", "Podemos activar el servicio de pagos.", 2_500);
    auto.feed(ambiguous, true);
    auto.feed(caption("other", "Podemos revisar las alertas.", 4_500), true);
    vi.advanceTimersByTime(5_000);
    expect(missed).toHaveBeenCalledExactlyOnceWith(ambiguous.text, ambiguous.id);
    expect(ask).not.toHaveBeenCalled();
  });

  it("cannot dispatch an older question to a different provider or repeat an explicit reply", () => {
    const { ask, auto } = detector();
    auto.feed(caption("private", "What is the revenue target?"), true);
    vi.advanceTimersByTime(800);
    auto.reset();
    auto.feed(caption("new", "When will the reports be ready?", 2_000), true);
    auto.claim("new");
    vi.advanceTimersByTime(1_500);
    expect(ask).not.toHaveBeenCalled();
  });
});

describe("spoken English", () => {
  it.each([
    "Which now depends on the second supplier.",
    "What we have today is a single warehouse.",
    "how the second team reads the form.",
    "When anybody opens that page the badge disappears.",
  ])("does not answer a statement that opens with a question word: %s", (text) => {
    expect(isQuestion(text)).toBe(false);
  });

  it.each([
    "How do we renew the licence",
    "What kind of forms do they sign",
    "What are you looking for?",
    "Isn't there a shorter route?",
    "I mean, we already pay for storage, so why do we need a second copy?",
    "Wh- what what is the renewal date?",
  ])("recognises a question without tidy wording: %s", (text) => {
    expect(isQuestion(text)).toBe(true);
  });
});

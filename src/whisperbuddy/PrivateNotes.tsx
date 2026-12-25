import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { ChevronRight, EyeOff, FileText, LoaderCircle, MessageSquare, SquarePen, Undo2 } from "lucide-react";
import { commands, on, type PrivateDecision, type PrivateDocument, type PrivateMark, type PrivatePage, type PrivateReview, type PrivateSentence } from "./api";
import { Modal } from "./Dialog";
import { useI18n, type Translate } from "./i18n";
import { countHidden, decided, decision, hiddenMarks, hiddenWith, isUnread, otherReader, parts, sameMarks, toggled, withCopies } from "./privateMarks";
import { displaySpeaker } from "./ReviewForm";
import { notesModels } from "./setupPolicy";
import "./privateNotes.css";

/** What the person decided and could not be saved stays until they do something else. */
interface Unsaved { reason: string; made: PrivateDecision[] }
interface State { meetingId?: string; review?: PrivateReview; reading?: boolean; failure?: string; unsaved?: Unsaved }
export type PrivateNotes = ReturnType<typeof usePrivateNotes>;

const errorText = (error: unknown) => error instanceof Error ? error.message : String(error);
const icons = { pdf: FileText, obsidian: FileText, git: FileText, transcript: MessageSquare };

function hiddenLabel(count: number, t: Translate) {
  return count === 1 ? t("1 frase oculta", "1 hidden sentence") : t(`${count} frases ocultas`, `${count} hidden sentences`);
}

function documentName({ kind, name }: PrivateDocument, t: Translate) {
  if (!kind) return t("Contexto o preparación", "Context or preparation");
  if (kind === "transcript") return t(`Sesión anterior: ${name}`, `Previous session: ${name}`);
  return name;
}

/** What is kept back in an interview, loaded while somebody looks at it. `material` is what it depends on. */
export function usePrivateNotes(meetingId: string | undefined, watching: boolean, ...material: unknown[]) {
  const [state, setState] = useState<State>({});
  const current = useRef(meetingId);
  current.current = meetingId;
  const loads = useRef(0);
  const decisions = useRef(0);
  const saving = useRef<Promise<void>>(Promise.resolve());

  const update = useCallback((change: State | ((state: State) => State)) => {
    if (current.current !== meetingId) return;
    setState((previous) => {
      const own = previous.meetingId === meetingId ? previous : { meetingId };
      return { ...own, ...(typeof change === "function" ? change(own) : change) };
    });
  }, [meetingId]);

  const refresh = useCallback(async (failure?: string) => {
    if (!meetingId || current.current !== meetingId) return;
    const load = ++loads.current;
    try {
      let made: number;
      let review: PrivateReview;
      // Something decided while it loads is not in what was loaded.
      do {
        await saving.current;
        made = decisions.current;
        review = await commands.privateNotes(meetingId);
        if (load !== loads.current) return;
      } while (made !== decisions.current);
      update({ review, failure });
    } catch (error) {
      if (load === loads.current) update({ failure: errorText(error) });
    }
  }, [meetingId, update]);

  const read = useCallback(async (again: boolean) => {
    if (!meetingId) return;
    update({ reading: true, failure: undefined, unsaved: undefined });
    const failure = await commands.readPrivateNotes(meetingId, again).then(() => undefined, errorText);
    await refresh(failure);
    update({ reading: false });
  }, [meetingId, refresh, update]);

  const choose = useCallback((made: PrivateDecision[]) => {
    if (!meetingId) return;
    decisions.current++;
    update(({ review }) => ({ review: review && decided(review, made), failure: undefined, unsaved: undefined }));
    saving.current = saving.current.then(() => commands.choosePrivate(meetingId, made)).catch((error) =>
      update(({ unsaved }) => ({ unsaved: { reason: errorText(error), made: [...unsaved?.made ?? [], ...made] } })));
    // What was saved is what counts, whatever is on the screen.
    void saving.current.then(() => refresh());
  }, [meetingId, refresh, update]);

  useEffect(() => {
    if (watching) void refresh();
  }, [watching, refresh, ...material]);

  useEffect(() => {
    if (!watching) return;
    const listener = on<{ meetingId: string }>("wb-private-notes", (event) => {
      if (event.meetingId === meetingId) void refresh();
    });
    listener.catch(() => {});
    return () => { void listener.then((dispose) => dispose(), () => {}); };
  }, [watching, meetingId, refresh]);

  const { review, failure, unsaved, reading } = state.meetingId === meetingId ? state : {} as State;
  return { review, failure, unsaved, reading: Boolean(reading || review?.reading), refresh, read, choose };
}

export function PrivateNotesButton({ notes: { review, reading }, open }: { notes: PrivateNotes; open: () => void }) {
  const { t } = useI18n();
  const count = review?.documents.reduce((total, document) => total + countHidden(document), 0) ?? 0;
  return <button type="button" className="private-open" aria-haspopup="dialog" onClick={open}>
    <EyeOff size={16} aria-hidden="true" />{t("Lo que no se va a contar", "What stays private")}
    <span>{!review ? "" : reading ? t("Leyendo…", "Reading…")
      : review.documents.some(isUnread) ? t("Sin leer", "Not read yet") : hiddenLabel(count, t)}</span>
    <ChevronRight size={16} aria-hidden="true" />
  </button>;
}

export function PrivateNotesDialog({ notes, close }: { notes: PrivateNotes; close: () => void }) {
  const { t } = useI18n();
  const { review, reading, failure, unsaved, read, refresh, choose } = notes;
  const [selected, setSelected] = useState<string>();
  const [onlyHidden, setOnlyHidden] = useState(false);
  const [said, setSaid] = useState<string>();
  const asked = useRef(false);
  const unread = Boolean(review?.documents.some(isUnread));
  const other = review && otherReader(review);
  const pending = unread || Boolean(other);
  const nameOf = (model: string) => notesModels[model] ?? model;

  useLayoutEffect(() => {
    if (!review) return;
    // The document in view and the order of the list do not change when the reading ends.
    setSelected((id) => id ?? (review.documents.find((document) => countHidden(document) > 0) ?? review.documents[0])?.id);
    if (!asked.current && pending && !reading) void read(false);
    asked.current = true;
  }, [review, pending, reading, read]);

  const document = review?.documents.find(({ id }) => id === selected);
  const waiting = unsaved || !reading && (failure || pending);
  return <Modal title={t("Lo que no se va a contar", "What stays private")} className="private-notes-modal" close={close}>
    <div className="private-state" data-state={waiting ? "waiting" : reading ? "reading" : undefined} role="status">
      {reading && !unsaved && <LoaderCircle size={16} aria-hidden="true" />}
      <p>{unsaved ? t(`No se ha podido guardar lo que has marcado. ${unsaved.reason}`, `What you marked could not be saved. ${unsaved.reason}`)
        : reading ? t("Gemini está leyendo las notas. Ya puedes marcar lo que no quieras contar: pulsa una frase o selecciona solo una parte.",
          "Gemini is reading the notes. You can already mark what you don't want to tell: click a sentence or select part of it.")
        : failure ?? (unread ? t("Gemini aún no ha podido leer todas las notas y volverá a intentarlo durante la entrevista. Mientras tanto, marca tú lo que no quieras contar.",
          "Gemini could not read all the notes yet and will try again during the interview. Meanwhile, mark what you don't want to tell.")
        : !review ? t("Abriendo las notas…", "Opening the notes…")
        : other ? t(`${nameOf(review.model)} no está disponible ahora y lo que faltaba lo ha leído ${nameOf(other)}. Repasa lo marcado o vuelve a intentarlo.`,
          `${nameOf(review.model)} is not available now and ${nameOf(other)} read what was left. Go through the marks or try again.`)
        : t("Gemini ha marcado lo que parece solo para ti. Pulsa una frase para ocultarla o volver a contarla, o selecciona solo una parte. Lo que decidas tú manda.",
          "Gemini marked what seems to be only for you. Click a sentence to hide it or tell it again, or select part of it. What you decide comes first."))}</p>
      {waiting && <button type="button" onClick={() => unsaved ? choose(unsaved.made) : void (pending ? read(true) : refresh())}>{t("Reintentar ahora", "Try again now")}</button>}
    </div>
    <div className="private-body">
      {review && <nav className="private-documents" aria-label={t("Documentos", "Documents")}>
        {review.documents.map((item) => {
          const Icon = item.kind ? icons[item.kind] : SquarePen;
          const count = countHidden(item);
          return <button type="button" key={item.id} aria-current={item.id === selected || undefined} onClick={() => { setSelected(item.id); setSaid(undefined); }}>
            <Icon size={16} aria-hidden="true" /><span>{documentName(item, t)}<small>{count ? hiddenLabel(count, t)
              : isUnread(item) ? t("Sin leer", "Not read yet")
              : item.ahead ? t("Se puede contar entero", "All of it can be told") : t("Nada oculto", "Nothing hidden")}</small></span>
          </button>;
        })}
        {review.tooLong.length > 0 && <p>{t("Demasiado largo para revisarlo aquí:", "Too long to review here:")} {review.tooLong.join(", ")}</p>}
      </nav>}
      {document ? <PrivateReader key={document.id} document={document} onlyHidden={onlyHidden} setOnlyHidden={setOnlyHidden} choose={(made, message) => {
        choose(withCopies(review!, made));
        setSaid(message);
      }} /> : review && <p className="private-empty">{t("Cuando añadas un PDF, notas o el contexto de la entrevista, aquí podrás elegir lo que no se cuenta.",
        "Once you add a PDF, notes or the interview context, you can choose here what stays private.")}</p>}
    </div>
    <footer>
      <p role="status">{(!unsaved && said) || t("Se guarda en este Mac y solo para esta entrevista.", "Saved on this Mac, for this interview only.")}</p>
      <button type="button" className="primary" onClick={close}>{t("Listo", "Done")}</button>
    </footer>
  </Modal>;
}

/** One sentence. With `at`, the keyboard stops at the part that holds that position. */
const Line = memo(function Line({ id, sentence, speaker, at }: { id: string; sentence: PrivateSentence; speaker?: string; at?: number }) {
  const { t } = useI18n();
  const cut = parts(sentence);
  const pressable = cut.filter((part) => part.words);
  const stop = at === undefined ? undefined : pressable.filter((part) => part.start <= at).pop() ?? pressable[0];
  return <div className="private-line" data-line={id}>
    <span>{cut.some((part) => part.hidden) && <EyeOff size={14} aria-hidden="true" />}</span>
    <p>{speaker && <b>{speaker}: </b>}{cut.map((part) => {
      const text = sentence.text.slice(part.start, part.end);
      return part.words ? <span key={part.start} role="button" tabIndex={part === stop ? 0 : -1} aria-pressed={part.hidden} data-start={part.start}>{text}</span> : text;
    })}</p>
    {sentence.yours && <button type="button" data-undo tabIndex={stop ? 0 : -1} title={t("Deshacer y dejarlo como lo marque Gemini", "Undo and leave it as Gemini marks it")}>
      <Undo2 size={13} aria-hidden="true" /><span>{t("Cambiado por ti", "Changed by you")}</span></button>}
  </div>;
});

interface Pick { left: number; top: number; pieces: { line: string; start: number; end: number }[] }

function PrivateReader({ document: shown, onlyHidden, setOnlyHidden, choose }: {
  document: PrivateDocument; onlyHidden: boolean; setOnlyHidden: (only: boolean) => void;
  choose: (made: PrivateDecision[], message: string) => void;
}) {
  const { t } = useI18n();
  const reader = useRef<HTMLDivElement>(null);
  const text = useRef<HTMLDivElement>(null);
  const [pick, setPick] = useState<Pick>();
  const [focus, setFocus] = useState<{ line: string; at: number }>();
  const refocus = useRef(false);
  const hadSelection = useRef(false);
  const dragging = useRef(false);

  const lines = useMemo(() => new Map(shown.pages.flatMap((page, index) => page.sentences.filter(({ text }) => text)
    .map((sentence, place): [string, { page: PrivatePage; sentence: PrivateSentence }] => [`${index}:${place}`, { page, sentence }]))), [shown]);
  const visible = [...lines].filter(([, { sentence }]) => !onlyHidden || sentence.yours || hiddenMarks(sentence).length > 0);
  const stop = visible.some(([id]) => id === focus?.line) ? focus! : visible.length ? { line: visible[0][0], at: 0 } : undefined;

  // What had the focus can be gone after a change: joined with what is next to it, or out of the filter.
  useLayoutEffect(() => {
    if (!refocus.current) return;
    refocus.current = false;
    (text.current?.querySelector<HTMLElement>('p [tabindex="0"]') ?? text.current)?.focus({ preventScroll: true });
  });

  function change(id: string, marks: PrivateMark[] | undefined, at: number, message: string) {
    const line = lines.get(id);
    if (!line) return;
    refocus.current = true;
    setFocus({ line: id, at });
    choose([marks ? decision(shown.id, line.page.place, line.sentence, marks)
      : { document: shown.id, place: line.page.place, sentence: line.sentence.text, hidden: null }], message);
  }

  function press(target: EventTarget) {
    const id = target instanceof Element && target.closest<HTMLElement>("[data-line]")?.dataset.line;
    const line = id && lines.get(id);
    if (!line) return false;
    if (target.closest("[data-undo]")) {
      change(id, undefined, 0, t("Vuelve a lo que marque Gemini.", "Back to what Gemini marks."));
      return true;
    }
    const start = target.closest<HTMLElement>("[data-start]")?.dataset.start;
    const cut = parts(line.sentence);
    const part = start === undefined ? undefined : cut.find((part) => part.start === Number(start));
    if (!part) return false;
    const whole = cut.filter(({ words }) => words).length === 1;
    change(id, toggled(line.sentence, part), part.start, part.hidden
      ? whole ? t("Esa frase ya se puede contar.", "That sentence can be told now.") : t("Esa parte ya se puede contar.", "That part can be told now.")
      : whole ? t("Esa frase ya no se cuenta.", "That sentence stays private now.") : t("Esa parte ya no se cuenta.", "That part stays private now."));
    return true;
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (!(event.target instanceof HTMLElement) || !event.target.matches("[data-start]")) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      press(event.target);
      return;
    }
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const all = [...event.currentTarget.querySelectorAll<HTMLElement>("[data-start]")];
    const next = all[all.indexOf(event.target) + step];
    next?.focus({ preventScroll: true });
    next?.scrollIntoView({ block: "nearest" });
  }

  function onClick(event: MouseEvent<HTMLDivElement>) {
    // A selection, or the click that drops it, does not press what is under it.
    if (!hadSelection.current && document.getSelection()?.isCollapsed !== false) press(event.target);
  }

  const look = useCallback(() => {
    const selection = document.getSelection();
    const area = reader.current?.getBoundingClientRect();
    if (!selection?.rangeCount || selection.isCollapsed || !text.current || !area) return setPick(undefined);
    const range = selection.getRangeAt(0);
    const pieces = [...text.current.querySelectorAll<HTMLElement>("[data-start]")].flatMap((part) => {
      const node = part.firstChild;
      const line = part.closest<HTMLElement>("[data-line]")?.dataset.line;
      if (!node || !line || !range.intersectsNode(node)) return [];
      const from = Number(part.dataset.start);
      const start = from + (node === range.startContainer ? range.startOffset : 0);
      const end = from + (node === range.endContainer ? range.endOffset : part.textContent!.length);
      return start < end ? [{ line, start, end }] : [];
    });
    const adds = pieces.some(({ line, start, end }) => {
      const sentence = lines.get(line)?.sentence;
      return sentence && !sameMarks(hiddenWith(sentence, start, end), hiddenMarks(sentence));
    });
    if (!adds) return setPick(undefined);
    const box = range.getBoundingClientRect();
    setPick({
      pieces, left: Math.max(8, Math.min(box.left - area.left, area.width - 168)),
      top: Math.max(48, Math.min(box.bottom - area.top + 6, area.height - 40)),
    });
  }, [lines]);

  useEffect(() => {
    const down = () => { dragging.current = true; };
    const up = () => { dragging.current = false; look(); };
    const changed = () => { if (!dragging.current || document.getSelection()?.isCollapsed) look(); };
    document.addEventListener("mousedown", down);
    document.addEventListener("mouseup", up);
    document.addEventListener("selectionchange", changed);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("mouseup", up);
      document.removeEventListener("selectionchange", changed);
    };
  }, [look]);

  function hidePicked() {
    if (!pick) return;
    // A selection can hold several parts of the same sentence, or two copies of it.
    const marked = new Map<string, { place: number | null; sentence: PrivateSentence }>();
    for (const { line, start, end } of pick.pieces) {
      const { page: { place }, sentence: own } = lines.get(line)!;
      const key = JSON.stringify([place, own.text]);
      const sentence = marked.get(key)?.sentence ?? own;
      marked.set(key, { place, sentence: { ...sentence, yours: hiddenWith(sentence, start, end) } });
    }
    refocus.current = true;
    setFocus({ line: pick.pieces[0].line, at: pick.pieces[0].start });
    document.getSelection()?.removeAllRanges();
    choose([...marked.values()].map(({ place, sentence }) => decision(shown.id, place, sentence, sentence.yours!)),
      t("Eso ya no se cuenta.", "That stays private now."));
  }

  return <div className="private-reader" ref={reader}>
    <div className="private-bar">
      <div role="group" aria-label={t("Qué se muestra", "What is shown")}>
        <button type="button" aria-pressed={!onlyHidden} onClick={() => setOnlyHidden(false)}>{t("Todo el texto", "All the text")}</button>
        <button type="button" aria-pressed={onlyHidden} onClick={() => setOnlyHidden(true)}>{t("Solo lo oculto", "Only what is hidden")}</button>
      </div>
      <span><mark>{t("Marcado", "Marked")}</mark> {t("no se cuenta", "stays private")}</span>
    </div>
    <div ref={text} className="private-text" role="group" aria-label={documentName(shown, t)} tabIndex={-1} onScroll={() => { if (pick) look(); }}
      onMouseDown={() => { hadSelection.current = document.getSelection()?.isCollapsed === false; }}
      onClick={onClick} onKeyDown={onKeyDown} onFocus={(event) => {
        const start = event.target.dataset.start;
        const line = event.target.closest<HTMLElement>("[data-line]")?.dataset.line;
        if (line && start !== undefined) setFocus({ line, at: Number(start) });
      }}>
      {!shown.ahead && <p className="private-note">{t("De este documento Gemini solo recibe extractos y no lo ha leído entero antes. Marca tú lo que no quieras contar.",
        "Gemini only gets excerpts of this document and has not read all of it before. Mark what you don't want to tell.")}</p>}
      {shown.lost.map(({ place, sentence }) => <div key={`${place}:${sentence}`} className="private-lost">
        <p>{t(`Ocultaste «${sentence}» y ya no aparece así en este texto. Si la has cambiado, ocúltala otra vez.`,
          `You hid “${sentence}” and it is no longer in this text with those words. If you changed it, hide it again.`)}</p>
        <button type="button" onClick={() => choose([{ document: shown.id, place, sentence, hidden: null }], t("Aviso quitado.", "Notice removed."))}>{t("Quitar aviso", "Remove notice")}</button>
      </div>)}
      {visible.map(([id, { page, sentence }], index) => {
        const previous = index > 0 ? lines.get(visible[index - 1][0])?.page : undefined;
        return <div key={id} className="private-sentence">
          {shown.kind === "pdf" && shown.pages.length > 1 && page !== previous && <h3>{t(`Página ${page.place}`, `Page ${page.place}`)}</h3>}
          <Line id={id} sentence={sentence} at={stop?.line === id ? stop.at : undefined}
            speaker={page !== previous ? displaySpeaker(page.speaker ?? undefined, t) : undefined} />
        </div>;
      })}
      {visible.length === 0 && <p className="private-note">{t("En este documento no hay nada oculto.", "Nothing is hidden in this document.")}</p>}
    </div>
    {pick && <button type="button" className="private-pick" style={{ left: pick.left, top: pick.top }}
      onMouseDown={(event) => event.preventDefault()} onClick={hidePicked}><EyeOff size={15} aria-hidden="true" />{t("No contar esto", "Keep this private")}</button>}
  </div>;
}

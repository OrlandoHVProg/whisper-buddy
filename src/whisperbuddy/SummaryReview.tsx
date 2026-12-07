import { useEffect, useRef, useState, type ReactNode } from "react";
import { ChevronDown, FileDown, FileText, FolderOpen } from "lucide-react";
import ReactMarkdown from "react-markdown";
import { commands, type MeetingRecord, type Provider, type Segment, type SummaryFormat, type SummaryProvider } from "./api";
import { DialogFeedback, Modal, TranscriptCitation, type Feedback } from "./Dialog";

const labels: Record<SummaryProvider, string> = {
  local: "Local · sin modelo",
  ollama: "Ollama local",
  gemini_flash: "Gemini Flash · texto",
};

const exports: { format: SummaryFormat; label: string; icon: typeof FileText }[] = [
  { format: "pdf", label: "Guardar PDF", icon: FileDown },
  { format: "markdown", label: "Guardar Markdown", icon: FileText },
  { format: "obsidian", label: "Guardar nota en carpeta", icon: FolderOpen },
];

function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

interface Props {
  record: MeetingRecord;
  models: Partial<Record<Provider, string>>;
  onClose: () => void;
  restoreFocusTo?: HTMLElement | null;
}

export function SummaryReview({ record, models, onClose, restoreFocusTo }: Props) {
  const meetingId = record.meeting.id;
  const [draft, setDraft] = useState<string | null>(null);
  const [previousDraft, setPreviousDraft] = useState<string | null>(null);
  const [loadAttempt, setLoadAttempt] = useState(0);
  const [loadFailed, setLoadFailed] = useState(false);
  const [busy, setBusy] = useState("Cargando borrador");
  const [feedback, setFeedback] = useState<Feedback>();
  const [fallbackNotes, setFallbackNotes] = useState<string[]>([]);
  const [provider, setProvider] = useState<SummaryProvider>("local");
  const [allowRemote, setAllowRemote] = useState(false);
  const [regenerating, setRegenerating] = useState(false);
  const [editing, setEditing] = useState(false);
  const [excerpt, setExcerpt] = useState<{ segment: Segment; returnTo: string }>();
  const stored = useRef<string | null>(null);
  const pending = useRef(false);
  const editor = useRef<HTMLTextAreaElement>(null);
  const showGenerator = draft === null || regenerating;
  const canGenerate = record.segments.length > 0 && !loadFailed;
  const remote = provider === "gemini_flash";

  useEffect(() => {
    let current = true;
    setBusy("Cargando borrador");
    setFeedback(undefined);
    setLoadFailed(false);
    commands.summaryDraft(meetingId).then(({ markdown, previous }) => {
      if (!current) return;
      stored.current = markdown;
      setDraft(markdown);
      setPreviousDraft(previous);
    }, (error) => {
      if (!current) return;
      setLoadFailed(true);
      setFeedback({ text: message(error), error: true });
    }).finally(() => { if (current) setBusy(""); });
    return () => { current = false; };
  }, [meetingId, loadAttempt]);

  useEffect(() => { if (editing) editor.current?.focus(); }, [editing]);

  async function perform(label: string, action: () => Promise<void>) {
    if (pending.current || busy) return;
    pending.current = true;
    setBusy(label);
    setFeedback(undefined);
    try {
      await action();
    } catch (error) {
      setFeedback({ text: message(error), error: true });
    } finally {
      pending.current = false;
      setBusy("");
    }
  }

  async function persist(markdown: string, preservePrevious = false) {
    if (markdown === stored.current) return;
    await commands.saveSummaryDraft(meetingId, markdown, preservePrevious);
    if (preservePrevious) setPreviousDraft(stored.current);
    stored.current = markdown;
  }

  async function replaceDraft(markdown: string) {
    if (draft !== null) await persist(draft);
    await persist(markdown, true);
    setDraft(markdown);
    setEditing(false);
    setRegenerating(false);
    setAllowRemote(false);
  }

  function leave(after: () => void = onClose) {
    if (pending.current) return;
    if (draft === null || draft === stored.current) {
      after();
      return;
    }
    void perform("Guardando borrador", async () => { await persist(draft); after(); });
  }

  function generate() {
    if (!canGenerate || (remote && !allowRemote)) return;
    void perform("Procesando transcripción", async () => {
      const { markdown, blocks, fallbackBlocks, suggested, synthesisFallback } = await commands.generateSummary(meetingId, provider, provider === "local" ? undefined : models[provider], remote && allowRemote);
      await replaceDraft(markdown);
      const suggestions = suggested > 0 ? ` ${suggested} ${suggested === 1 ? "punto por revisar" : "puntos por revisar"}.` : "";
      setFeedback({ text: `Borrador listo.${suggestions}`, error: false });
      setFallbackNotes([
        fallbackBlocks > 0 && `${fallbackBlocks} de ${blocks} bloques se procesaron con el respaldo local por un fallo del proveedor.`,
        synthesisFallback && "La síntesis se hizo con el respaldo local.",
      ].filter((note): note is string => Boolean(note)));
    });
  }

  function restorePrevious() {
    if (previousDraft === null) return;
    void perform("Restaurando borrador", async () => {
      await replaceDraft(previousDraft);
      setFallbackNotes([]);
      setFeedback({ text: "Borrador anterior restaurado.", error: false });
    });
  }

  function exportTo(format: SummaryFormat) {
    if (!draft?.trim()) return;
    void perform("Guardando resumen", async () => {
      await persist(draft);
      const path = await commands.exportSummary(meetingId, draft, format);
      if (path) setFeedback({ text: `Guardado en ${path}`, error: false });
    });
  }

  function citation(href: string | undefined, children: ReactNode, offset?: number) {
    const prefix = "#wb-segment-";
    const segment = href?.startsWith(prefix) ? record.segments.find(({ id }) => id === href.slice(prefix.length)) : undefined;
    if (!segment) return <span>{children}</span>;
    const returnTo = `summary-citation-${offset ?? segment.id}`;
    return <button id={returnTo} type="button" className="summary-citation" disabled={Boolean(busy)} onClick={() => leave(() => setExcerpt({ segment, returnTo }))}>{children}</button>;
  }

  return <><Modal title="Resumen de la reunión" className="summary-modal" close={() => leave()} closeDisabled={Boolean(busy && draft !== null) || busy === "Procesando transcripción"} restoreFocusTo={restoreFocusTo}>
    {busy === "Procesando transcripción" && <div className="modal-actions summary-cancel">
      <button type="button" onClick={() => void commands.cancelSummary(meetingId).catch(() => {})}>Cancelar resumen</button>
    </div>}
    {showGenerator && canGenerate && <form className="summary-generator" onSubmit={(event) => { event.preventDefault(); generate(); }}>
      <label>Procesar con<select value={provider} disabled={Boolean(busy)} onChange={(event) => {
        setProvider(event.target.value as SummaryProvider);
        setAllowRemote(false);
      }}>{Object.entries(labels).map(([value, label]) => <option key={value} value={value}>{label}</option>)}</select></label>
      {remote && <label className="summary-consent check"><input type="checkbox" checked={allowRemote} disabled={Boolean(busy)} onChange={(event) => setAllowRemote(event.target.checked)} /> Enviar toda la transcripción al proveedor</label>}
      <div className="modal-actions">
        {regenerating && <button type="button" disabled={Boolean(busy)} onClick={() => { setRegenerating(false); setAllowRemote(false); setFeedback(undefined); }}>Cancelar</button>}
        <button type="submit" className="primary" disabled={Boolean(busy) || (remote && !allowRemote)}>Generar borrador</button>
      </div>
    </form>}
    {draft === null && !busy && !canGenerate && !loadFailed && <p className="muted-text">Sin intervenciones guardadas.</p>}
    {draft !== null && <>
      <div className="summary-tools">
        <div className="export-tabs" role="group" aria-label="Vista del resumen">
          <button type="button" aria-pressed={!editing} disabled={Boolean(busy)} onClick={() => setEditing(false)}>Vista previa</button>
          <button type="button" aria-pressed={editing} disabled={Boolean(busy)} onClick={() => setEditing(true)}>Editar</button>
        </div>
        {!regenerating && <div className="summary-revision-actions">
          {canGenerate && <button type="button" disabled={Boolean(busy)} onClick={() => { setRegenerating(true); setFeedback(undefined); }}>Regenerar</button>}
          {previousDraft !== null && <button type="button" disabled={Boolean(busy)} onClick={restorePrevious}>Restaurar anterior</button>}
        </div>}
      </div>
      {editing ? <textarea ref={editor} className="summary-editor" aria-label="Resumen en Markdown" value={draft} disabled={Boolean(busy)}
        onChange={(event) => { setDraft(event.target.value); setFeedback(undefined); }} /> :
        <article className="summary-preview" tabIndex={0} aria-label="Vista previa del resumen">
          {draft.trim() ? <ReactMarkdown skipHtml disallowedElements={["img"]} components={{ a: ({ href, children, node }) => citation(href, children, node?.position?.start.offset) }}>{draft}</ReactMarkdown> :
            <p className="muted-text">El borrador está vacío.</p>}
        </article>}
    </>}
    <DialogFeedback feedback={feedback} busy={busy} />
    {!busy && fallbackNotes.length > 0 && <details className="summary-fallback">
      <summary>Detalles del procesamiento</summary>
      <ul>{fallbackNotes.map((note) => <li key={note}>{note}</li>)}</ul>
    </details>}
    {loadFailed && <div className="modal-actions"><button type="button" className="primary" onClick={() => { setBusy("Cargando borrador"); setLoadAttempt((value) => value + 1); }}>Reintentar</button></div>}
    {draft !== null && <footer className="summary-footer">
      <details className="summary-export">
        <summary><FileDown size={16} aria-hidden="true" /> Exportar <ChevronDown size={14} aria-hidden="true" /></summary>
        <div className="modal-actions">
          {exports.map(({ format, label, icon: Icon }) => <button key={format} type="button" disabled={Boolean(busy) || !draft.trim()} onClick={() => exportTo(format)}>
            <Icon size={16} aria-hidden="true" /> {label}
          </button>)}
        </div>
      </details>
    </footer>}
  </Modal>
  {excerpt && <TranscriptCitation {...excerpt} returnLabel="Volver al resumen" close={() => setExcerpt(undefined)} />}
  </>;
}

import { useEffect, useRef, useState, type ReactNode } from "react";
import { ChevronDown, FileDown, FileText, FolderOpen } from "lucide-react";
import ReactMarkdown from "react-markdown";
import { commands, type MeetingRecord, type Provider, type Review, type Segment, type SummaryFormat, type SummaryProvider } from "./api";
import { DialogFeedback, Modal, TranscriptCitation, type Feedback } from "./Dialog";
import { useI18n } from "./i18n";
import { PinnedAnswers } from "./PinnedAnswers";
import { ReviewForm } from "./ReviewForm";
import { ReviewTopics } from "./ReviewTopics";
import { isOpen, needsReview as pendingClassification, summaryProvider } from "./review";

const labels: Record<SummaryProvider, readonly [string, string]> = {
  local: ["Local · sin modelo", "Local · no model"],
  ollama: ["Ollama local", "Local Ollama"],
  gemini_flash: ["Gemini Flash · texto", "Gemini Flash · text"],
};

const exports: { format: SummaryFormat; label: readonly [string, string]; icon: typeof FileText }[] = [
  { format: "pdf", label: ["Guardar PDF", "Save PDF"], icon: FileDown },
  { format: "markdown", label: ["Guardar Markdown", "Save Markdown"], icon: FileText },
  { format: "obsidian", label: ["Guardar nota en carpeta", "Save note to folder"], icon: FolderOpen },
];

const busyLabels = {
  loading: ["Cargando borrador", "Loading draft"],
  savingDraft: ["Guardando borrador", "Saving draft"],
  generating: ["Procesando transcripción", "Processing transcript"],
  restoring: ["Restaurando borrador", "Restoring draft"],
  delivering: ["Preparando entregables", "Preparing deliverables"],
  exporting: ["Guardando resumen", "Saving summary"],
} as const;
type Busy = keyof typeof busyLabels;

function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

interface Props {
  record: MeetingRecord;
  models: Partial<Record<Provider, string>>;
  onClose: () => void;
  onReview: (segment: Segment, review: Review) => Promise<void>;
  onDeliver: () => Promise<void>;
  marked?: string[];
  onUnmark?: (segmentId: string) => Promise<void>;
  preferredProvider?: Provider;
  startAt?: "review" | "summary";
  restoreFocusTo?: HTMLElement | null;
}

export function SummaryReview({ record, models, onClose, onReview, onDeliver, marked, onUnmark, preferredProvider, startAt, restoreFocusTo }: Props) {
  const { t } = useI18n();
  const meetingId = record.meeting.id;
  const [view, setView] = useState<"review" | "summary">(() => startAt ?? (
    marked?.length || record.meeting.profile === "interview" || record.segments.some(s => pendingClassification(s) || isOpen(s))
      ? "review" : "summary"
  ));
  const [turn, setTurn] = useState<Segment>();
  const [revision, setRevision] = useState<string>();
  const [needsReview, setNeedsReview] = useState(false);
  const [draft, setDraft] = useState<string | null>(null);
  const [previousDraft, setPreviousDraft] = useState<string | null>(null);
  const [loadAttempt, setLoadAttempt] = useState(0);
  const [loadFailed, setLoadFailed] = useState(false);
  const [busy, setBusy] = useState<Busy | null>("loading");
  const [feedback, setFeedback] = useState<Feedback>();
  const [fallbackNotes, setFallbackNotes] = useState<string[]>([]);
  const [provider, setProvider] = useState<SummaryProvider>(() => summaryProvider(preferredProvider ?? record.meeting.options?.provider));
  const [allowRemote, setAllowRemote] = useState(false);
  const [regenerating, setRegenerating] = useState(false);
  const [proposal, setProposal] = useState<string>();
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
    setBusy("loading");
    setFeedback(undefined);
    setLoadFailed(false);
    commands.summaryDraft(meetingId).then(({ markdown, previous, revision, needsReview }) => {
      if (!current) return;
      stored.current = markdown;
      setDraft(markdown);
      setPreviousDraft(previous);
      setRevision(revision);
      setNeedsReview(Boolean(needsReview));
    }, (error) => {
      if (!current) return;
      setLoadFailed(true);
      setFeedback({ text: message(error), error: true });
    }).finally(() => { if (current) setBusy(null); });
    return () => { current = false; };
  }, [meetingId, loadAttempt]);

  useEffect(() => { if (editing) editor.current?.focus(); }, [editing]);

  async function perform(task: Busy, action: () => Promise<void>) {
    if (pending.current || busy) return;
    pending.current = true;
    setBusy(task);
    setFeedback(undefined);
    try {
      await action();
    } catch (error) {
      setFeedback({ text: message(error), error: true });
    } finally {
      pending.current = false;
      setBusy(null);
    }
  }

  async function persist(markdown: string, preservePrevious = false, approveRevision?: string) {
    if (markdown === stored.current && !approveRevision) return;
    await commands.saveSummaryDraft(meetingId, markdown, preservePrevious, approveRevision);
    setNeedsReview(Boolean(markdown.trim() && !approveRevision));
    if (preservePrevious) setPreviousDraft(stored.current);
    stored.current = markdown;
  }

  async function reviewTurn(segment: Segment, review: Review) {
    // The editor and the source of truth are independent. Never discard manual prose
    // when an intervention changes, even if reloading its revision fails afterwards.
    if (draft !== null) await persist(draft);
    await onReview(segment, review);
    setFeedback(undefined);
    try {
      const updated = await commands.summaryDraft(meetingId);
      setRevision(updated.revision);
      setNeedsReview(Boolean(updated.needsReview));
    } catch (error) {
      setRevision(undefined);
      setNeedsReview(draft !== null);
      setFeedback({ text: message(error), error: true });
    }
  }

  function deliver() {
    void perform("delivering", async () => {
      if (draft !== null) await persist(draft);
      await onDeliver();
    });
  }

  function show(next: "review" | "summary") {
    if (view === next) return;
    leave(() => {
      setView(next);
      setAllowRemote(false);
      if (!loadFailed) setFeedback(undefined);
    });
  }

  async function replaceDraft(markdown: string) {
    if (draft !== null) await persist(draft);
    await persist(markdown, true);
    setDraft(markdown);
    setEditing(false);
    setRegenerating(false);
    setProposal(undefined);
    setAllowRemote(false);
  }

  function leave(after: () => void = onClose) {
    if (pending.current) return;
    if (draft === null || draft === stored.current) {
      after();
      return;
    }
    void perform("savingDraft", async () => { await persist(draft); after(); });
  }

  function generate() {
    if (!canGenerate || (remote && !allowRemote)) return;
    void perform("generating", async () => {
      // Consent is for this attempt, including cancellations or provider failures.
      setAllowRemote(false);
      const { markdown, blocks, fallbackBlocks, suggested, synthesisFallback } = await commands.generateSummary(meetingId, provider, provider === "local" ? undefined : models[provider], remote && allowRemote);
      if (draft?.trim() && markdown !== draft) {
        await persist(draft);
        setAllowRemote(false);
        setProposal(markdown);
      } else {
        await replaceDraft(markdown);
      }
      const suggestions = suggested > 0
        ? ` ${suggested} ${suggested === 1 ? t("punto por revisar", "item to review") : t("puntos por revisar", "items to review")}.` : "";
      setFeedback({ text: t("Borrador listo.", "Draft ready.") + suggestions, error: false });
      setFallbackNotes([
        fallbackBlocks > 0 && t(
          `${fallbackBlocks} de ${blocks} bloques se procesaron con el respaldo local por un fallo del proveedor.`,
          `The local fallback processed ${fallbackBlocks} of ${blocks} blocks because the provider failed.`,
        ),
        synthesisFallback && t("La síntesis se hizo con el respaldo local.", "The local fallback produced the summary."),
      ].filter((note): note is string => Boolean(note)));
    });
  }

  function restorePrevious() {
    if (previousDraft === null) return;
    void perform("restoring", async () => {
      await replaceDraft(previousDraft);
      setFallbackNotes([]);
      setFeedback({ text: t("Borrador anterior restaurado.", "Previous draft restored."), error: false });
    });
  }

  function exportTo(format: SummaryFormat) {
    if (!draft?.trim()) return;
    void perform("exporting", async () => {
      await persist(draft);
      const path = await commands.exportSummary(meetingId, draft, format);
      if (path) setFeedback({ text: t(`Guardado en ${path}`, `Saved to ${path}`), error: false });
    });
  }

  function citation(href: string | undefined, children: ReactNode, offset?: number) {
    const prefix = "#wb-segment-";
    const segment = href?.startsWith(prefix) ? record.segments.find(({ id }) => id === href.slice(prefix.length)) : undefined;
    if (!segment) return <span>{children}</span>;
    const returnTo = `summary-citation-${offset ?? segment.id}`;
    return <button id={returnTo} type="button" className="summary-citation" disabled={Boolean(busy)} onClick={() => leave(() => setExcerpt({ segment, returnTo }))}>{children}</button>;
  }

  const reviewLabel = record.meeting.profile === "interview" ? t("Entrevista", "Interview") : t("Asuntos", "Topics");
  const notice = <DialogFeedback feedback={feedback} busy={busy ? t(busyLabels[busy][0], busyLabels[busy][1]) : undefined} />;
  return <><Modal title={t("Revisar y entregar", "Review and deliver")} className="summary-modal meeting-review" close={() => leave()} closeDisabled={Boolean(busy && draft !== null) || busy === "generating"} restoreFocusTo={restoreFocusTo}>
    <div className="review-switch">
      <div className="export-tabs" role="group" aria-label={t("Vista de revisión", "Review view")}>
        <button type="button" aria-pressed={view === "review"} disabled={Boolean(busy && busy !== "loading")} onClick={() => show("review")} data-dialog-focus={view === "review" || undefined}>{reviewLabel}</button>
        <button type="button" aria-label={t("Resumen", "Summary")} aria-pressed={view === "summary"} disabled={Boolean(busy && busy !== "loading")} onClick={() => show("summary")} data-dialog-focus={view === "summary" || undefined}>
          {t("Resumen", "Summary")}{needsReview && <span className="warning" title={t("Revisión pendiente", "Review pending")}> ●</span>}
        </button>
      </div>
      {revision && <small>{t("Revisión", "Revision")} · {revision.slice(0, 10)}</small>}
      <button type="button" className="primary" disabled={Boolean(busy)} onClick={deliver}>{t("Preparar entrega", "Prepare delivery")}</button>
    </div>
    {view === "review" && <>
      {busy !== "loading" && <PinnedAnswers key={revision} meetingId={meetingId} />}
      <ReviewTopics record={record} busy={Boolean(busy)} onEdit={setTurn} marked={marked} onUnmark={onUnmark} />
    </>}
    {view === "summary" && <>
      {draft !== null && <div className="summary-provenance">
        <p>{t("Editas solo el resumen. Corrige las decisiones en sus citas para actualizar acta, tickets y brief.", "You are editing the summary only. Correct cited decisions to update minutes, tickets and brief.")}</p>
        {needsReview && <div className="summary-stale">
          <p>{t("Comprueba este borrador con la transcripción actual antes de compartirlo.", "Check this draft against the current transcript before sharing it.")}</p>
          <button type="button" disabled={Boolean(busy) || !revision || !draft.trim()} onClick={() => {
            void perform("savingDraft", async () => {
              await persist(draft, false, revision);
              setFeedback({ text: t("Resumen revisado.", "Summary checked."), error: false });
            });
          }}>{t("Marcar como revisado", "Mark as reviewed")}</button>
        </div>}
      </div>}
      {busy === "generating" && <div className="modal-actions summary-cancel">
        <button type="button" onClick={() => void commands.cancelSummary(meetingId).catch(() => {})}>{t("Cancelar resumen", "Cancel summary")}</button>
      </div>}
      {showGenerator && canGenerate && <form className="summary-generator" onSubmit={(event) => { event.preventDefault(); generate(); }}>
        <label>{t("Procesar con", "Process with")}<select value={provider} disabled={Boolean(busy)} onChange={(event) => {
          setProvider(event.target.value as SummaryProvider);
          setAllowRemote(false);
        }}>{Object.entries(labels).map(([value, label]) => <option key={value} value={value}>{t(...label)}</option>)}</select></label>
        {provider !== "local" && models[provider] && <small className="review-help">{t("Modelo", "Model")} · {models[provider]}</small>}
        {remote && <label className="summary-consent check"><input type="checkbox" checked={allowRemote} disabled={Boolean(busy)} onChange={(event) => setAllowRemote(event.target.checked)} /> {t("Enviar toda la transcripción a Gemini para este resumen", "Send the full transcript to Gemini for this summary")}</label>}
        <div className="modal-actions">
          {regenerating && <button type="button" disabled={Boolean(busy)} onClick={() => { setRegenerating(false); setAllowRemote(false); setFeedback(undefined); }}>{t("Cancelar", "Cancel")}</button>}
          <button type="submit" className="primary" disabled={Boolean(busy) || (remote && !allowRemote)}>{t("Generar borrador", "Generate draft")}</button>
        </div>
      </form>}
      {showGenerator && notice}
      {draft === null && !busy && !canGenerate && !loadFailed && <p className="muted-text">{t("Sin intervenciones guardadas.", "No saved transcript entries.")}</p>}
      {draft !== null && <>
        <div className="summary-tools">
          <div className="export-tabs" role="group" aria-label={t("Vista del resumen", "Summary view")}>
            <button type="button" aria-pressed={!editing} disabled={Boolean(busy)} onClick={() => setEditing(false)}>{t("Vista previa", "Preview")}</button>
            <button type="button" aria-pressed={editing} disabled={Boolean(busy)} onClick={() => setEditing(true)}>{t("Editar", "Edit")}</button>
          </div>
          {!regenerating && <div className="summary-revision-actions">
            {canGenerate && <button type="button" disabled={Boolean(busy)} onClick={() => { setRegenerating(true); setFeedback(undefined); }}>{t("Regenerar", "Regenerate")}</button>}
            {previousDraft !== null && <button type="button" disabled={Boolean(busy)} onClick={restorePrevious}>{t("Restaurar anterior", "Restore previous draft")}</button>}
          </div>}
        </div>
        {editing ? <textarea ref={editor} className="summary-editor" aria-label={t("Resumen en Markdown", "Markdown summary")} value={draft} disabled={Boolean(busy)}
          onChange={(event) => { setDraft(event.target.value); setNeedsReview(Boolean(event.target.value.trim())); setFeedback(undefined); }} /> :
          <article className="summary-preview" tabIndex={0} aria-label={t("Vista previa del resumen", "Summary preview")}>
            {draft.trim() ? <ReactMarkdown skipHtml disallowedElements={["img"]} components={{ a: ({ href, children, node }) => citation(href, children, node?.position?.start.offset) }}>{draft}</ReactMarkdown> :
              <p className="muted-text">{t("El borrador está vacío.", "The draft is empty.")}</p>}
          </article>}
      </>}
    </>}
    {(view !== "summary" || !showGenerator) && notice}
    {view === "summary" && !busy && fallbackNotes.length > 0 && <details className="summary-fallback">
      <summary>{t("Detalles del procesamiento", "Processing details")}</summary>
      <ul>{fallbackNotes.map((note) => <li key={note}>{note}</li>)}</ul>
    </details>}
    {loadFailed && <div className="modal-actions"><button type="button" className="primary" onClick={() => { setBusy("loading"); setLoadAttempt((value) => value + 1); }}>{t("Reintentar", "Retry")}</button></div>}
    {view === "summary" && draft !== null && <footer className="summary-footer">
      <details className="summary-export">
        <summary><FileDown size={16} aria-hidden="true" /> {t("Exportar", "Export")} <ChevronDown size={14} aria-hidden="true" /></summary>
        <div className="modal-actions">
          {exports.map(({ format, label, icon: Icon }) => <button key={format} type="button" disabled={Boolean(busy) || !draft.trim()} onClick={() => exportTo(format)}>
            <Icon size={16} aria-hidden="true" /> {t(...label)}
          </button>)}
        </div>
      </details>
    </footer>}
  </Modal>
  {proposal !== undefined && <Modal title={t("Comparar borradores", "Compare drafts")} className="review-comparison" closeDisabled={Boolean(busy)}
    close={() => { setProposal(undefined); setFeedback(undefined); setFallbackNotes([]); setRegenerating(false); }}>
    <div className="review-versions">
      <section><h3>{t("Actual", "Current")}</h3><pre tabIndex={0}>{draft}</pre></section>
      <section><h3>{t("Propuesto", "Proposed")}</h3><pre tabIndex={0}>{proposal}</pre></section>
    </div>
    <p className="review-help">{t("Si usas el nuevo borrador, podrás restaurar el actual.", "If you use the new draft, you can restore the current one.")}</p>
    {feedback?.error && <DialogFeedback feedback={feedback} />}
    <footer className="modal-actions">
      <button type="button" data-dialog-focus disabled={Boolean(busy)} onClick={() => {
        setProposal(undefined); setFeedback(undefined); setFallbackNotes([]); setRegenerating(false);
      }}>{t("Conservar actual", "Keep current")}</button>
      <button type="button" className="primary" disabled={Boolean(busy) || !proposal.trim()} onClick={() => {
        const ready = feedback;
        void perform("savingDraft", async () => { await replaceDraft(proposal); setFeedback(ready?.error ? undefined : ready); });
      }}>{t("Usar nuevo borrador", "Use new draft")}</button>
    </footer>
  </Modal>}
  {excerpt && <TranscriptCitation {...excerpt} meetingId={meetingId} returnLabel={t("Volver al resumen", "Back to summary")}
    close={() => setExcerpt(undefined)} onReview={() => { setTurn(excerpt.segment); setExcerpt(undefined); }} />}
  {turn && <ReviewForm key={turn.id} meetingId={meetingId} profile={record.meeting.profile} all={record.segments} segment={turn} close={() => setTurn(undefined)} onSave={review => reviewTurn(turn, review)} />}
  </>;
}

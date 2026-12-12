import { useEffect, useId, useRef, useState } from "react";
import type { Profile, Review, Segment, Status } from "./api";
import { Modal } from "./Dialog";
import { useI18n, type Translate } from "./i18n";
import { AudioClip } from "./RecordingControls";
import { asReview, isCandidate, isDecision, reviewValues, timestamp as fmt } from "./review";
import "./review.css";

export const statusLabels = (t: Translate): Record<Status, string> => ({
  unreviewed: t("Sin clasificar", "Unclassified"),
  requirement: t("Requisito", "Requirement"),
  agreed: t("Acuerdo", "Agreement"),
  proposed: t("Propuesta pendiente", "Open proposal"),
  superseded: t("Sustituido", "Superseded"),
  action: t("Acción", "Action"),
  question: t("Pregunta pendiente", "Open question"),
});
const errorText = (error: unknown) => error instanceof Error ? error.message : String(error);
const searchText = (value: string) => value.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLocaleLowerCase("es").trim();
export function displaySpeaker(speaker: string | undefined, t: Translate) {
  if (speaker === "Tú") return t("Tú", "You");
  if (speaker === "Audio remoto") return t("Audio remoto", "Remote audio");
  return speaker;
}

export function ReviewForm({ meetingId, profile, segment, all, onSave, close }: {
  meetingId?: string;
  profile?: Profile;
  segment: Segment;
  all: Segment[];
  onSave: (review: Review) => Promise<void>;
  close: () => void;
}) {
  const { t } = useI18n();
  const statuses = statusLabels(t);
  const [review, setReview] = useState<Review>(() => reviewValues(segment));
  const topicListId = useId();
  const existingTopics = Array.from(new Set(all.map(({ topic }) => topic?.trim()).filter(Boolean)));
  const [approving, setApproving] = useState(false);
  const [checkedText, setCheckedText] = useState<string>();
  const [replacementQuery, setReplacementQuery] = useState("");
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [failure, setFailure] = useState("");
  const [saving, setSaving] = useState(false);
  const pending = useRef(false);
  const edit = useRef<HTMLTextAreaElement>(null);
  const keepEditing = useRef<HTMLButtonElement>(null);
  const linkChanged = (review.supersedesId ?? "") !== (segment.supersedesId ?? "");
  const ticketChanged = isDecision(review.status) && !!review.includeInTickets !== isCandidate(segment);
  const changed = linkChanged || ticketChanged || (review.topic ?? "") !== (segment.topic ?? "") || review.text !== segment.text || review.status !== segment.status ||
    (review.speaker ?? "") !== (segment.speaker ?? "") || (review.summary ?? "") !== (segment.summary ?? "") ||
    (review.owner ?? "") !== (segment.owner ?? "") || (review.due ?? "") !== (segment.due ?? "");
  const replacement = all.find((item) => item.id === review.supersedesId);
  const replacementAllowed = review.status === "agreed" || review.status === "requirement" || review.status === "superseded";
  const canSave = Boolean(review.text.trim()) && (!review.supersedesId || replacementAllowed);
  const textEdited = review.text !== segment.text || (!segment.reviewed && segment.originalText !== segment.text);
  const checkSummary = textEdited && review.summary === segment.summary && !!review.summary?.trim()
    && review.summary.trim() !== review.text.trim();
  const canConfirm = canSave && (!checkSummary || checkedText === review.text);
  const replaced = new Set(all.map(({ supersedesId }) => supersedesId));
  const oldReplacement = segment.supersedesId && all.find(item => item.id === segment.supersedesId);
  const earlier = all.filter((item) => item.startMs < segment.startMs &&
    (item.status === "agreed" || item.status === "requirement" || item.status === "superseded") && (!replaced.has(item.id) || item.id === segment.supersedesId)).reverse();
  const filter = searchText(replacementQuery);
  const choices = earlier.filter((item) => !filter || searchText(`${fmt(item.startMs)} ${item.speaker ?? ""} ${item.text}`).includes(filter));
  const field = (key: keyof Review, value: string) => setReview((previous) => ({ ...previous, [key]: value || undefined }));
  const speaker = review.speaker === segment.speaker
    ? displaySpeaker(review.speaker, t)
    : review.speaker;

  useEffect(() => { if (confirmDiscard) keepEditing.current?.focus(); }, [confirmDiscard]);

  function resumeReview() {
    setConfirmDiscard(false);
    edit.current?.focus({ preventScroll: true });
  }

  function dismiss() {
    if (pending.current) return;
    if (confirmDiscard) resumeReview();
    else if (changed) setConfirmDiscard(true);
    else close();
  }

  function save(confirm: boolean) {
    if (pending.current || confirmDiscard || !canSave || (confirm && !canConfirm)
      || (!confirm && (linkChanged || ticketChanged || !changed))) return;
    pending.current = true;
    setSaving(true);
    setApproving(confirm);
    setFailure("");
    void onSave(asReview(segment, review, confirm)).then(close, (error) => {
      setFailure(errorText(error));
      pending.current = false;
      setSaving(false);
    });
  }

  return <Modal title={t(`Revisar intervención · ${fmt(segment.startMs)}`, `Review turn · ${fmt(segment.startMs)}`)} className="review-modal" close={dismiss} closeDisabled={saving}>
    <form className="review-form" onSubmit={(event) => {
      event.preventDefault();
      save(false);
    }}>
      <div className="review-body">
        <fieldset className="form-grid review-fields" disabled={saving}>
          <label className="wide">{t("Texto", "Text")}<textarea ref={edit} data-dialog-focus required rows={4} value={review.text} onChange={(event) => setReview({ ...review, text: event.target.value })} /></label>
          {meetingId && <div className="wide review-audio"><AudioClip meetingId={meetingId} segmentId={segment.id} /></div>}
          <label>{t("Hablante", "Speaker")}<input value={speaker ?? ""} onChange={(event) => field("speaker", event.target.value)} /></label>
          <label>{t("Clasificación", "Classification")}<select value={review.status} onChange={(event) => setReview({ ...review, status: event.target.value as Status, includeInTickets: false })}>{Object.entries(statuses).map(([key, value]) => <option value={key} key={key}>{value}</option>)}</select></label>
          {review.text === segment.text && segment.claims && segment.claims.length > 1 && <div className="wide review-claims">
            <p>{t("Este turno mezcla varias afirmaciones. Elige cuál reflejar en el acta.", "This turn mixes several statements. Choose which to record in the minutes.")}</p>
            {segment.claims.map((claim, i) => <button key={i} type="button" onClick={() => setReview({ ...review, status: claim.status, summary: claim.text, includeInTickets: false })}
              aria-pressed={review.status === claim.status && review.summary === claim.text}>{statuses[claim.status]} · {claim.text}</button>)}
          </div>}
          <label className="wide">{t("Asunto", "Topic")}<input list={topicListId} placeholder={t("Usa el mismo nombre para agrupar citas", "Use the same name to group citations")} value={review.topic ?? ""} onChange={(event) => field("topic", event.target.value)} />
            <datalist id={topicListId}>{existingTopics.map((topic) => <option key={topic} value={topic} />)}</datalist>
          </label>
          <details className="wide review-original review-details">
            <summary>{t("Detalles del acta", "Minutes details")} <span>{review.summary || review.owner || review.due ? t("Con detalles", "Details added") : t("Resumen, responsable, fecha y sustituciones", "Summary, owner, date and supersessions")}</span></summary>
            <div className="form-grid review-extra">
              <label className="wide">{t("Resumen para el acta", "Summary for the minutes")}<textarea rows={2} value={review.summary ?? ""} onChange={(event) => field("summary", event.target.value)} /></label>
              <label>{t("Responsable", "Owner")}<input value={review.owner ?? ""} onChange={(event) => field("owner", event.target.value)} /></label>
              <label>{t("Fecha acordada", "Agreed date")}<input type="date" value={review.due ?? ""} onChange={(event) => field("due", event.target.value)} /></label>
              {(replacement || replacementAllowed) && <div className="wide review-replacement">
                <strong>{t("Sustituye a", "Supersedes")}</strong>
                {replacement && <div className="review-target">
                  <small>{fmt(replacement.startMs)}{replacement.speaker && ` · ${replacement.reviewed ? replacement.speaker : displaySpeaker(replacement.speaker, t)}`}</small>
                  <p>{replacement.text}</p>
                  <button type="button" onClick={() => field("supersedesId", "")}>{segment.supersedesId ? t("Deshacer sustitución", "Undo supersession") : t("Quitar vínculo", "Remove link")}</button>
                </div>}
                {replacementAllowed && (earlier.length ? <details className="review-target-picker">
                  <summary>{replacement ? t("Elegir otra intervención", "Choose another turn") : t("Elegir intervención anterior", "Choose an earlier turn")}</summary>
                  <label>{t("Buscar intervención anterior", "Find an earlier turn")}<input type="search" value={replacementQuery} onChange={(event) => setReplacementQuery(event.target.value)} /></label>
                  {choices.length > 0 ? <ul className="review-target-list">{choices.slice(0, 24).map((item) => <li key={item.id}>
                    <button type="button" aria-pressed={review.supersedesId === item.id} onClick={(event) => {
                      const picker = event.currentTarget.closest("details");
                      field("supersedesId", item.id);
                      if (picker) { picker.open = false; picker.querySelector("summary")?.focus(); }
                    }}><small>{fmt(item.startMs)}{item.speaker && ` · ${item.reviewed ? item.speaker : displaySpeaker(item.speaker, t)}`}</small><span>{item.text}</span></button>
                  </li>)}</ul> : <p className="muted-text" role="status">{t("Sin coincidencias", "No matches")}</p>}
                  {choices.length > 24 && <small className="muted-text">{choices.length} {t("coincidencias · Filtra para ver más", "matches · Filter to see more")}</small>}
                </details> : <p className="muted-text">{t("Sin acuerdos ni requisitos anteriores disponibles", "No earlier agreements or requirements available")}</p>)}
                {replacement && !replacementAllowed && <p className="warning" role="status">{t("Para conservar la sustitución, elige Acuerdo, Requisito o Sustituido", "To keep the link, choose Agreement, Requirement, or Superseded")}</p>}
              </div>}
            </div>
          </details>
          {linkChanged && oldReplacement && <p className="wide warning">{t(`Al confirmar se retirará el vínculo con ${fmt(oldReplacement.startMs)}. Revisa de nuevo la decisión anterior.`, `Confirming will unlink ${fmt(oldReplacement.startMs)}. Check the earlier decision again.`)}</p>}
          {checkSummary && <div className="wide review-claims">
            <p className="warning">{t("El texto cambió. Los entregables aún usarían este resumen del acta.", "The text changed. Deliverables would still use this minutes summary.")}</p>
            <p>{review.summary}</p>
            <label className="check"><input type="checkbox" checked={checkedText === review.text}
              onChange={event => setCheckedText(event.target.checked ? review.text : undefined)} />{t("El resumen sigue siendo correcto", "The summary is still correct")}</label>
            <button type="button" onClick={() => field("summary", "")}>{t("Usar el texto corregido", "Use corrected text")}</button>
          </div>}
          {isDecision(review.status) && <label className="wide check"><input type="checkbox" checked={!!review.includeInTickets} onChange={(event) => setReview({ ...review, includeInTickets: event.target.checked })} />
            {profile === "interview" ? t("Incluir en tickets al confirmar", "Include in tickets when confirmed")
              : t("Incluir en tickets y en el brief al confirmar", "Include in tickets and brief when confirmed")}</label>}
          <p className="wide review-help">{ticketChanged || linkChanged
            ? t("Confirma la clasificación para aplicar este cambio.", "Confirm the classification to apply this change.")
            : review.status === "question"
              ? t("La pregunta seguirá abierta. Si ya está resuelta, selecciona «Sin clasificar» y confirma.", "The question stays open. If resolved, choose Unclassified and confirm.")
              : t("Guardar una corrección no confirma el sentido. Si cambias el contenido, revísalo antes de entregar.", "Saving a correction does not confirm the meaning. Review content changes before delivery.")}</p>
          <details className="wide review-original"><summary>{t("Texto original", "Original text")}</summary><p>{segment.originalText}</p></details>
        </fieldset>
        {failure && <p role="alert" className="dialog-feedback warning">{failure}</p>}
      </div>
      <footer className="modal-actions review-footer">
        {confirmDiscard ? <>
          <p className="review-discard-note" role="status">{t("Hay cambios sin guardar", "You have unsaved changes")}</p>
          <button key="continue-review" type="button" ref={keepEditing} onClick={(event) => { event.preventDefault(); resumeReview(); }}>{t("Seguir editando", "Keep editing")}</button>
          <button type="button" className="danger" onClick={close}>{t("Descartar cambios", "Discard changes")}</button>
        </> : <>
          <button type="button" onClick={dismiss} disabled={saving}>{t("Cancelar", "Cancel")}</button>
          <button type="submit" disabled={saving || !canSave || !changed || linkChanged || ticketChanged}>{saving && !approving ? t("Guardando…", "Saving…") : t("Guardar corrección", "Save correction")}</button>
          <button type="button" className="primary" disabled={saving || !canConfirm} onClick={(event) => { if (event.currentTarget.form?.reportValidity()) save(true); }}>
            {saving && approving ? t("Confirmando…", "Confirming…") : t("Confirmar clasificación", "Confirm classification")}</button>
        </>}
      </footer>
    </form>
  </Modal>;
}

import { useMemo, useRef, useState } from "react";
import { Bookmark, Check, PencilLine } from "lucide-react";
import type { MeetingRecord, Segment } from "./api";
import { useI18n } from "./i18n";
import { displaySpeaker, statusLabels } from "./ReviewForm";
import { differingDurations, isCandidate, isDecision, isOpen, nearbyAnswers, needsReview, reviewPriority, reviewQueue, timestamp, topics } from "./review";
import { AudioClip } from "./RecordingControls";

interface Props {
  record: MeetingRecord;
  busy: boolean;
  onEdit: (turn: Segment) => void;
  marked?: string[];
  onUnmark?: (segmentId: string) => Promise<void>;
}

type Filter = "review" | "open" | "tickets" | "all" | "questions" | "followUp";

export function ReviewTopics({ record: { meeting, segments }, busy, onEdit, marked, onUnmark }: Props) {
  const { t } = useI18n();
  const labels = statusLabels(t);
  const interview = meeting.profile === "interview";
  const byId = useMemo(() => new Map(segments.map(turn => [turn.id, turn])), [segments]);
  const marks = useMemo(() => new Set(marked?.filter(id => byId.has(id))), [marked, byId]);
  const queue = useMemo(() => reviewQueue(segments, marks), [segments, marks]);
  const [unmarking, setUnmarking] = useState<string>();
  const [failedId, setFailedId] = useState<string>();
  const answers = useMemo(() => interview ? nearbyAnswers(segments) : new Map<string, Segment[]>(), [segments, interview]);
  const [filter, setFilter] = useState<Filter>(() => marks.size ? "review" : interview && answers.size ? "questions"
    : queue.size ? "review" : segments.some(isOpen) ? "open" : "all");
  const [requested, setRequested] = useState<string>();
  const [query, setQuery] = useState("");
  const focusList = useRef<HTMLSelectElement>(null);
  const matches = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const filtered = topics(segments).filter(group => {
      const match = group.turns.some(turn => {
        switch (filter) {
          case "review": return queue.has(turn.id);
          case "open": return isOpen(turn);
          case "tickets": return isDecision(turn.status);
          case "questions": return answers.has(turn.id);
          case "followUp": return turn.status === "action" || isOpen(turn);
          case "all": return true;
        }
      });
      return match && (!needle || group.turns.some(turn =>
        [turn.topic, turn.summary, turn.text, turn.speaker, timestamp(turn.startMs)]
          .some(value => value?.toLowerCase().includes(needle))));
    });
    if (filter !== "review") return filtered;
    return filtered.map(group => ({ group, priority: reviewPriority(group, marks) }))
      .sort((a, b) => a.priority - b.priority).map(({ group }) => group);
  }, [segments, filter, answers, query, queue, marks]);
  const current = matches.find(group => group.id === requested) ?? matches[0];
  const durations = current ? differingDurations(current.turns) : [];
  const pending = queue.size;
  const candidateCount = topics(segments.filter(isCandidate)).length;
  const evidence = useRef<HTMLElement>(null);

  async function unmark(id: string) {
    if (busy || unmarking || !onUnmark) return;
    setUnmarking(id);
    setFailedId(undefined);
    try {
      await onUnmark(id);
      focusList.current?.focus({ preventScroll: true });
    } catch {
      setFailedId(id);
    } finally {
      setUnmarking(undefined);
    }
  }

  function attribution(turn: Segment) {
    return timestamp(turn.startMs) + " · " + (displaySpeaker(turn.speaker, t)
      || (turn.channel === "mic" ? t("Tú", "You") : t("Audio remoto", "Remote audio")));
  }

  function nearby(turn: Segment, label: string) {
    return <aside key={turn.id} className="review-related">
      <small>{label} · {attribution(turn)}</small>
      <p>{turn.text}</p>
      <button type="button" disabled={busy} onClick={() => onEdit(turn)}>{t("Revisar intervención", "Review turn")}</button>
    </aside>;
  }

  function chooseTopic(id: string) {
    setRequested(id);
    evidence.current?.scrollTo?.(0, 0);
  }

  return <section className="review-topics">
    <div className="review-topic-list">
      <select aria-label={t("Filtrar asuntos", "Filter topics")} value={filter} ref={focusList} onChange={(event) => {
        setFilter(event.target.value as Filter);
        setRequested(undefined);
      }}>
        {interview && <option value="questions">{t("Preguntas de entrevista", "Interview questions")} · {answers.size}</option>}
        {interview && <option value="followUp">{t("Seguimiento", "Follow-up")}</option>}
        <option value="review">{t("Por revisar", "To review")} · {pending}</option>
        <option value="open">{t("Asuntos abiertos", "Open matters")} · {segments.filter(isOpen).length}</option>
        <option value="tickets">{t("Candidatos a ticket", "Ticket candidates")}</option>
        <option value="all">{t("Todas las intervenciones", "All turns")}</option>
      </select>
      <input type="search" aria-label={t("Buscar asunto", "Search topics")} placeholder={t("Buscar en esta lista", "Search this list")} value={query} onChange={event => setQuery(event.target.value)} />
      <div className="review-topic-items" role="group" aria-label={t("Asuntos", "Topics")}>
        {matches.map(group => <button key={group.id} type="button" aria-pressed={group.id === current.id}
          onClick={() => chooseTopic(group.id)}>
          <span>{group.turns.some(turn => marks.has(turn.id)) && <Bookmark size={13} aria-label={t("Marcada", "Marked")} />} {group.title}</span>
          <small>{timestamp(group.turns[0].startMs)} · {group.turns.length > 1
            ? t(`${group.turns.length} citas`, `${group.turns.length} citations`) : labels[group.turns[0].status]}</small>
        </button>)}
      </div>
    </div>
    <section className="review-evidence" aria-label={t("Citas del asunto", "Topic evidence")} tabIndex={0} ref={evidence}>
      {!current ? <div className="review-no-results">
        <p>{!segments.length ? t("Sin intervenciones guardadas.", "No saved transcript entries.")
          : !query && filter === "review" ? t("No quedan clasificaciones por revisar.", "All classifications have been checked.")
          : t("Sin resultados para este filtro.", "No results for this filter.")}</p>
        {!!segments.length && <button type="button" onClick={() => {
          setQuery(""); setFilter("all"); setRequested(undefined); focusList.current?.focus();
        }}>{t("Ver todas", "View all")}</button>}
      </div> : <>
        {current.turns[0].topic && <h3>{current.title}</h3>}
        {!!durations.length && <p className="review-durations warning">
          {t("Comprueba qué plazos siguen vigentes.", "Check which time limits still apply.")} {durations.join(" · ")}
        </p>}
        {current.turns.map(turn => {
          const possibleReply = turn.possibleReplyId && byId.get(turn.possibleReplyId);
          const replaced = turn.supersedesId && byId.get(turn.supersedesId);
          const ownSpeech = answers.get(turn.id);
          return <article key={turn.id}>
            <div className="review-attribution">
              <small>{attribution(turn)}</small>
              <span className={needsReview(turn) ? "warning" : ""}>{turn.legacyReview
                ? t("Revisión anterior · verificar", "Earlier review · verify")
                : needsReview(turn) ? t("Por revisar", "To review")
                : turn.reviewed ? <><Check size={14} aria-hidden="true" />{t("Revisada", "Reviewed")}</> : null}</span>
            </div>
            <h4>{labels[turn.status]}</h4>
            {marks.has(turn.id) && <div className="review-attribution">
              <span><Bookmark size={15} aria-hidden="true" />{t("Marcada para revisar", "Marked for review")}</span>
              {onUnmark && <button type="button" disabled={busy || Boolean(unmarking)} onClick={() => void unmark(turn.id)}>
                {unmarking === turn.id ? t("Quitando marca…", "Removing mark…") : t("Quitar marca", "Remove mark")}</button>}
              {failedId === turn.id && <p className="warning" role="alert">{t("No se pudo quitar la marca. Vuelve a intentarlo.", "Could not remove the mark. Try again.")}</p>}
            </div>}
            {turn.summary && <p>{turn.summary}</p>}
            <blockquote>{turn.text}</blockquote>
            {(turn.owner || turn.due) && <small>{[turn.owner, turn.due].filter(Boolean).join(" · ")}</small>}
            {turn.claims && turn.claims.length > 1 && needsReview(turn) && <p className="warning">
              {t("Hay varias afirmaciones en esta cita. Revisa cada una antes de aprobar trabajo.", "This excerpt contains multiple statements. Review them before approving work.")}
            </p>}
            {isDecision(turn.status) && <p className="review-inclusion">{isCandidate(turn)
              ? interview ? t("Incluida en tickets.", "Included in tickets.") : t("Incluida en tickets y brief.", "Included in tickets and brief.")
              : interview ? t("Fuera de tickets.", "Excluded from tickets.")
                : t("Fuera de tickets y brief. Puedes incluirla al confirmar.", "Excluded from tickets and brief. Opt in when confirming.")}</p>}
            <div className="review-evidence-actions">
              <button type="button" disabled={busy} onClick={() => onEdit(turn)}><PencilLine size={15} aria-hidden="true" />
                {t("Revisar intervención", "Review turn")} · {timestamp(turn.startMs)}</button>
              <AudioClip meetingId={meeting.id} segmentId={turn.id} />
            </div>
            {replaced && nearby(replaced, t("Sustituye a", "Supersedes"))}
            {ownSpeech ? <>
              {ownSpeech.map(answer => nearby(answer, t("Tu intervención", "Your turn")))}
              <small className="review-coach">{ownSpeech.length
                ? t("Comprueba si diste un ejemplo concreto y explicaste el resultado. Puedes anotar el seguimiento como acción.", "Check for a specific example and outcome. Record any follow-up as an action.")
                : t("Sin intervención tuya detectada en los dos minutos siguientes. Prepara un ejemplo para el seguimiento.", "No microphone speech detected in the next two minutes. Prepare an example for follow-up.")}</small>
            </> : possibleReply && nearby(possibleReply, t("Posible respuesta · falta verificar", "Possible reply · verify"))}
          </article>;
        })}
      </>}
    </section>
    <small className="review-counts">{interview ? t("Las intervenciones próximas no garantizan una respuesta.", "Nearby speech may not answer a question.")
      : t(`${pending} por revisar · `, `${pending} to review · `) + (candidateCount === 1
        ? t("1 ticket seleccionado", "1 selected ticket")
        : t(`${candidateCount} tickets seleccionados`, `${candidateCount} selected tickets`))}</small>
  </section>;
}

import { useEffect, useRef, useState } from "react";
import { ArrowRight, Check, ChevronRight, ListChecks, Quote, RotateCcw } from "lucide-react";
import { commands, type Meeting, type MeetingCounts, type Reminder, type ReminderReference } from "./api";
import { useI18n } from "./i18n";
import { Modal } from "./Dialog";
import { timestamp } from "./review";
import "./library.css";

export function FirstMeeting({ create, busy }: { create: () => void; busy: boolean }) {
  const { t } = useI18n();
  const [active, setActive] = useState(0);
  const excerpts = [
    {
      time: "03:13",
      summary: t("Se acordaron 30 días.", "The agreement was 30 days."),
      quote: t("«Acordamos conservar los datos durante 30 días.»", "“We agreed to keep the data for 30 days.”"),
    },
    {
      time: "23:00",
      summary: t("Los 90 siguen pendientes.", "90 days is still a proposal."),
      quote: t("«Lo de los 90 días sigue pendiente. Hay que consultarlo.»", "“The 90-day proposal is still open. We need to check.”"),
    },
  ];
  return <section className="first-meeting" aria-labelledby="sample-title">
    <header>
      <h2 id="sample-title">{t("Vuelve a lo que se acordó", "Revisit what you agreed on")}</h2>
      <p>{t("Aquí encontrarás tus reuniones. Elige un minuto del ejemplo para leer la frase original.",
        "Your meetings will appear here. Choose a timestamp in the example to see the original words.")}</p>
      <button type="button" className="primary" disabled={busy} onClick={create}>
        {t("Preparar mi primera reunión", "Set up my first meeting")} <ArrowRight size={16} aria-hidden="true"/>
      </button>
    </header>
    <article aria-labelledby="sample-question">
      <div className="sample-answer">
        <h3 id="sample-question">{t("¿Se aprobaron los 90 días?", "Was the 90-day period approved?")}</h3>
        {excerpts.map(({ time, summary }, index) => <p key={time}>
          <button type="button" aria-pressed={active === index} aria-controls="sample-excerpt"
            aria-describedby={`sample-summary-${index}`} onClick={() => setActive(index)}>{time}</button>
          <span id={`sample-summary-${index}`}>{summary}</span>
        </p>)}
      </div>
      <div className="sample-source" id="sample-excerpt" aria-live="polite" aria-atomic="true">
        <blockquote>{excerpts[active].quote}</blockquote>
        <div><Quote size={15} aria-hidden="true"/>{t("Proyecto Aster", "Project Aster")}<time>{excerpts[active].time}</time></div>
      </div>
    </article>
    <small>{t("Ejemplo ficticio. Funciona sin conexión y sin usar el micrófono.", "Fictional example. Works offline without using your microphone.")}</small>
  </section>;
}

export function useLibraryCounts(meetings: Meeting[], selected?: string) {
  const [stats, setStats] = useState<Map<string, MeetingCounts>>(new Map());
  useEffect(() => {
    if (selected || !meetings.length) return;
    let current = true;
    void commands.libraryCounts().then((items) => {
      if (current) setStats(new Map(items.map(item => [item.meetingId, item])));
    }).catch(() => { if (current) setStats(new Map()); });
    return () => { current = false; };
  }, [meetings, selected]);
  return stats;
}

export function SessionDetails({ data }: { data?: MeetingCounts }) {
  const { t } = useI18n();
  if (!data) return null;
  const labels = [
    data.unverified && t(data.unverified + " por revisar", data.unverified + " to review"),
    data.open && t(data.open === 1 ? "1 pendiente" : data.open + " pendientes", data.open + " open"),
    data.decisions && t(data.decisions === 1 ? "1 confirmado" : data.decisions + " confirmados", data.decisions + " confirmed"),
  ].filter(Boolean);
  return labels.length ? <small className="meeting-counts">{labels.join(" · ")}</small> : null;
}

function reminderReference({ meetingId, segmentId }: ReminderReference) { return { meetingId, segmentId }; }
const keyOf = (item: ReminderReference) => JSON.stringify([item.meetingId, item.segmentId]);
function ReminderText({ item }: { item: Reminder }) {
  const { t, locale } = useI18n();
  const status = item.status === "question" ? t("Pregunta", "Question")
    : item.status === "action" ? t("Acción", "Action") : t("Propuesta", "Proposal");
  return <span><small>{item.title} · {new Date(item.createdAt).toLocaleDateString(locale)} · {timestamp(item.startMs)}
    {" · "}{status}{!item.reviewed && t(" por revisar", " to review")}</small>{item.text}</span>;
}

interface Picker {
  value: ReminderReference[];
  onChange: (value: ReminderReference[]) => void;
}

export function SeriesAgenda({ meetingId, picker }: { meetingId: string; picker?: Picker }) {
  const { t } = useI18n();
  const [items, setItems] = useState<Reminder[]>([]);
  const [show, setShow] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const trigger = useRef<HTMLButtonElement>(null);
  const preparing = !!picker;
  useEffect(() => {
    let current = true;
    setError("");
    setItems([]);
    void commands.seriesAgenda(meetingId, !preparing).then((rows) => {
      if (current) setItems(rows ?? []);
    }, (reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [meetingId, preparing]);
  const open = items.filter(item => !item.closed);
  if (!items.length && !error) return null;
  if (picker) {
    if (!open.length && !error) return null;
    return <details className="agenda-options">
      <summary><ChevronRight size={14} />{t("Pendientes de la serie", "Open items in this series")} · {picker.value.length}/{open.length}</summary>
      <p>{t("Se muestran como recordatorios locales. La selección no se envía al asistente.", "These are local reminders. Your selection is not sent to the assistant.")}</p>
      {error && <span role="alert">{error}</span>}
      <div>{open.map(item => <label key={keyOf(item)}>
        <input type="checkbox" checked={picker.value.some(row => keyOf(row) === keyOf(item))}
          onChange={event => picker.onChange(event.target.checked ? [...picker.value, reminderReference(item)] :
            picker.value.filter(row => keyOf(row) !== keyOf(item)))} />
        <ReminderText item={item} />
      </label>)}</div>
    </details>;
  }
  async function toggle(item: Reminder) {
    setPending(true);
    setError("");
    try {
      await commands.closeReminder(reminderReference(item), !item.closed);
      setItems(rows => rows.map(row => keyOf(row) === keyOf(item) ? { ...row, closed: !item.closed } : row));
    } catch (reason) { setError(String(reason)); }
    finally { setPending(false); }
  }
  return <>
    <button ref={trigger} type="button" className="agenda-trigger" onClick={() => setShow(true)}>
      <ListChecks size={14}/>{t("Pendientes", "Follow-ups")} · {open.length}</button>
    {show && <Modal title={t("Pendientes de la serie", "Series follow-ups")} className="agenda-dialog"
      restoreFocusTo={trigger.current} closeDisabled={pending} close={() => setShow(false)}>
      <p className="muted-text">{t("Cerrar un recordatorio lo retira de futuras preparaciones. El acta original no cambia.", "Closing a reminder removes it from future setups. The original minutes stay unchanged.")}</p>
      {error && <p className="warning" role="alert">{error}</p>}
      {items.map(item => <div key={keyOf(item)} className="agenda-row" data-closed={item.closed}>
        <ReminderText item={item}/>
        <button type="button" disabled={pending} onClick={() => void toggle(item)}>
          {item.closed ? <RotateCcw size={14}/> : <Check size={14}/>}{item.closed ? t("Reabrir", "Reopen") : t("Resolver", "Resolve")}
        </button>
      </div>)}
    </Modal>}
  </>;
}

export function EvidenceSearch({ query, meetings, decisions, busy, onJump }: {
  query: string; meetings: Meeting[]; decisions: boolean; busy: boolean;
  onJump: (meeting: Meeting, segmentId: string) => void;
}) {
  const { t, locale } = useI18n();
  const [series, setSeries] = useState("");
  const [results, setResults] = useState<Awaited<ReturnType<typeof commands.librarySearch>>>();
  const [error, setError] = useState("");
  const byId = new Map(meetings.map(m => [m.id, m]));
  const groups = new Map(meetings.map(m => [m.seriesId ?? m.id, m.seriesTitle || m.title]));
  useEffect(() => {
    let current = true;
    setError("");
    setResults(undefined);
    if (!query) return;
    const timer = setTimeout(() => {
      void commands.librarySearch(query, decisions, series || undefined).then(rows => {
        if (current) setResults(rows);
      }, reason => { if (current) setError(String(reason)); });
    }, 180);
    return () => { current = false; clearTimeout(timer); };
  }, [query, decisions, series]);
  return <section className="library-evidence">
    <div>
      <select aria-label={t("Serie o reunión", "Series or meeting")} value={series} onChange={event => setSeries(event.target.value)}>
        <option value="">{t("Todas las series", "All series")}</option>
        {[...groups].map(([id, title]) => <option value={id} key={id}>{title}</option>)}
      </select>
      <small role="status">{!query ? t("Escribe para buscar en este Mac.", "Type to search on this Mac.") :
        error ? error : !results ? t("Buscando…", "Searching…") : results.length === 60 ? t("Primeras 60 citas", "First 60 excerpts") :
          results.length ? t("Citas encontradas · ", "Excerpts found · ") + results.length : t("Sin coincidencias", "No matches")}</small>
    </div>
    {results?.map(hit => {
      const session = byId.get(hit.meetingId);
      if (!session) return null;
      return <button type="button" className="library-hit" key={keyOf(hit)} disabled={busy} onClick={() => onJump(session, hit.segmentId)}>
        <small>{session.title} · {new Date(session.createdAt).toLocaleDateString(locale)}
          {hit.confirmed && t(" · Confirmado", " · Confirmed")}{hit.topic && " · " + hit.topic}</small>
        <time>{timestamp(hit.startMs)}</time>
        <span>{hit.text}</span>
      </button>;
    })}
  </section>;
}

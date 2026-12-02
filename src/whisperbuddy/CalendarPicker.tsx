import { useCallback, useEffect, useRef, useState } from "react";
import { ChevronRight, Settings2 } from "lucide-react";
import { commands, type CalendarEvent, type CalendarResult } from "./api";
import { Modal } from "./Dialog";

const day = new Intl.DateTimeFormat("es-ES", { weekday: "long", day: "numeric", month: "short" });
const time = new Intl.DateTimeFormat("es-ES", { hour: "2-digit", minute: "2-digit" });
type View = { kind: "loading" } | { kind: "error" } | { kind: "loaded"; result: CalendarResult };

function groupByDay(events: readonly CalendarEvent[]) {
  const groups = new Map<number, CalendarEvent[]>();
  for (const event of [...events].sort((a, b) => a.startMs - b.startMs)) {
    const key = new Date(event.startMs).setHours(0, 0, 0, 0);
    const group = groups.get(key);
    if (group) group.push(event);
    else groups.set(key, [event]);
  }
  return [...groups];
}

export function CalendarPicker({ onChoose, onClose, onManual, fromSetup, busy, actionFor, restoreFocusTo }: {
  onChoose: (event: CalendarEvent) => void;
  onClose: () => void;
  onManual: () => void;
  fromSetup: boolean;
  busy: boolean;
  actionFor: (event: CalendarEvent) => string | undefined;
  restoreFocusTo: HTMLButtonElement | null;
}) {
  const [view, setView] = useState<View>({ kind: "loading" });
  const [settingsError, setSettingsError] = useState(false);
  const mounted = useRef(false);
  const loading = useRef(false);
  const awaitingSettings = useRef(false);

  const load = useCallback(async (requestAccess: boolean) => {
    if (loading.current) return;
    loading.current = true;
    setView({ kind: "loading" });
    setSettingsError(false);
    try {
      const now = Date.now();
      const result = await commands.calendar(now - 3_600_000, now + 7 * 86_400_000, requestAccess);
      if (mounted.current) setView({ kind: "loaded", result });
    } catch {
      if (mounted.current) setView({ kind: "error" });
    } finally {
      loading.current = false;
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    void load(true);

    function recheckAfterSettings() {
      if (!awaitingSettings.current || document.visibilityState !== "visible") return;
      awaitingSettings.current = false;
      void load(false);
    }

    window.addEventListener("focus", recheckAfterSettings);
    document.addEventListener("visibilitychange", recheckAfterSettings);
    return () => {
      mounted.current = false;
      window.removeEventListener("focus", recheckAfterSettings);
      document.removeEventListener("visibilitychange", recheckAfterSettings);
    };
  }, [load]);

  async function openSettings() {
    setSettingsError(false);
    awaitingSettings.current = true;
    try {
      await commands.openCalendarSettings();
    } catch {
      awaitingSettings.current = false;
      if (mounted.current) setSettingsError(true);
    }
  }

  function body() {
    if (view.kind === "loading") return <p className="muted-text" role="status">Consultando el calendario…</p>;
    if (view.kind === "error") return <>
      <p className="calendar-feedback warning" role="alert">No se pudo consultar el calendario.</p>
      <button type="button" onClick={() => void load(true)}>Reintentar</button>
    </>;

    const { access, events } = view.result;
    if (access === "restricted") return <p className="calendar-feedback warning" role="alert">El acceso al calendario está restringido en este Mac.</p>;
    if (access === "notDetermined") return <button type="button" className="primary" onClick={() => void load(true)}>Permitir acceso al calendario</button>;
    if (access !== "granted") return <>
      <p className="calendar-feedback warning" role="alert">Permite que WhisperBuddy lea tus eventos en Ajustes del Sistema.</p>
      <div className="row">
        <button type="button" className="primary" onClick={() => void openSettings()}><Settings2 size={16} aria-hidden="true" /> Abrir Ajustes de Calendarios</button>
        <button type="button" onClick={() => { awaitingSettings.current = false; void load(false); }}>Volver a comprobar</button>
      </div>
      {settingsError && <p className="warning" role="alert">Abre Privacidad y seguridad → Calendarios en Ajustes del Sistema.</p>}
    </>;

    if (!events.length) return <p className="calendar-feedback muted-text" role="status">No hay eventos en los próximos siete días.</p>;

    const today = new Date();
    today.setHours(0, 0, 0, 0);
    const tomorrow = new Date(today);
    tomorrow.setDate(today.getDate() + 1);
    return <div className="calendar-days">
      {groupByDay(events).map(([date, entries]) => {
        const label = date === +today ? "Hoy" : date === +tomorrow ? "Mañana" : day.format(date);
        return <section key={date} aria-labelledby={`calendar-day-${date}`}>
          <h3 id={`calendar-day-${date}`}>{label}</h3>
          <ul className="calendar-events">
            {entries.map((event) => {
              const action = actionFor(event);
              return <li key={event.occurrenceKey ?? `${event.id}-${event.startMs}`}>
                <button type="button" className="calendar-event" disabled={busy} onClick={() => onChoose(event)}>
                  <span className="calendar-when">{event.allDay ? "Todo el día" : `${time.format(event.startMs)}–${time.format(event.endMs)}`}</span>
                  <span className="calendar-what"><strong>{event.title}</strong>{event.calendar && <small>{event.calendar}</small>}{action && <small>{action}</small>}</span>
                  <ChevronRight size={16} aria-hidden="true" />
                </button>
              </li>;
            })}
          </ul>
        </section>;
      })}
    </div>;
  }

  return <Modal title="Calendario de macOS" className="calendar-modal" close={onClose} closeDisabled={busy} restoreFocusTo={restoreFocusTo}>
    <div className="calendar-assist">{body()}</div>
    <footer className="modal-actions">
      <button type="button" onClick={onManual} disabled={busy}>{fromSetup ? "Volver a la preparación" : "Preparar sin evento"}</button>
    </footer>
  </Modal>;
}

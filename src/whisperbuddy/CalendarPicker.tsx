import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ChevronRight, Settings2 } from "lucide-react";
import { commands, type CalendarEvent, type CalendarResult } from "./api";
import { Modal } from "./Dialog";
import { useI18n } from "./i18n";
import "./sessionSetup.css";

type View = { kind: "loading" } | { kind: "error" } | { kind: "loaded"; result: CalendarResult };

/** Use occurrence times, never the series ID shared by recurring calendar entries. */
export function nearestCalendarEvent(events: readonly CalendarEvent[], now: number) {
  let current: CalendarEvent | undefined;
  let next: CalendarEvent | undefined;
  for (const event of events) {
    if (event.allDay || event.endMs <= now) continue;
    if (event.startMs <= now) {
      if (!current || event.startMs > current.startMs) current = event;
    } else if (!next || event.startMs < next.startMs) next = event;
  }
  return current ?? next;
}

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
  const { t, locale } = useI18n();
  const day = useMemo(() => new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "short" }), [locale]);
  const time = useMemo(() => new Intl.DateTimeFormat(locale, {
    hour: locale === "en-US" ? "numeric" : "2-digit", minute: "2-digit",
  }), [locale]);
  const [view, setView] = useState<View>({ kind: "loading" });
  const [now, setNow] = useState(Date.now);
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
      if (mounted.current) {
        setNow(Date.now());
        setView({ kind: "loaded", result });
      }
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

  useEffect(() => {
    if (view.kind !== "loaded" || view.result.access !== "granted") return;
    // Update labels when a meeting begins or ends, using the already authorized event list.
    const midnight = new Date(now).setHours(24, 0, 0, 0);
    const nextChange = view.result.events.reduce((time, { startMs, endMs }) =>
      Math.min(time, startMs > now ? startMs : time, endMs > now ? endMs : time), midnight);
    const timer = window.setTimeout(() => setNow(Date.now()), Math.max(1, nextChange - Date.now()));
    return () => window.clearTimeout(timer);
  }, [view, now]);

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
    if (view.kind === "loading") return <p className="muted-text" role="status">{t("Consultando el calendario…", "Checking Calendar…")}</p>;
    if (view.kind === "error") return <>
      <p className="calendar-feedback warning" role="alert">{t("No se pudo consultar el calendario.", "Could not access Calendar.")}</p>
      <button type="button" onClick={() => void load(true)}>{t("Reintentar", "Retry")}</button>
    </>;

    const { access, events } = view.result;
    if (access === "restricted") return <p className="calendar-feedback warning" role="alert">{t("El acceso al calendario está restringido en este Mac.", "Calendar access is restricted on this Mac.")}</p>;
    if (access === "notDetermined") return <button type="button" className="primary" onClick={() => void load(true)}>{t("Permitir acceso al calendario", "Allow Calendar access")}</button>;
    if (access !== "granted") return <>
      <p className="calendar-feedback warning" role="alert">{t("Permite que WhisperBuddy lea tus eventos en Ajustes del Sistema.", "Allow WhisperBuddy to read your events in System Settings.")}</p>
      <div className="row">
        <button type="button" className="primary" onClick={() => void openSettings()}><Settings2 size={16} aria-hidden="true" /> {t("Abrir Ajustes de Calendarios", "Open Calendar Settings")}</button>
        <button type="button" onClick={() => { awaitingSettings.current = false; void load(false); }}>{t("Volver a comprobar", "Check again")}</button>
      </div>
      {settingsError && <p className="warning" role="alert">{t("Abre Privacidad y seguridad → Calendarios en Ajustes del Sistema.", "Open Privacy & Security → Calendars in System Settings.")}</p>}
    </>;

    if (!events.length) return <p className="calendar-feedback muted-text" role="status">{t("No hay eventos en los próximos siete días.", "No events in the next seven days.")}</p>;

    const nearest = nearestCalendarEvent(events, now);
    const today = new Date(now);
    today.setHours(0, 0, 0, 0);
    const tomorrow = new Date(today);
    tomorrow.setDate(today.getDate() + 1);
    return <div className="calendar-days">
      {groupByDay(events).map(([date, entries]) => {
        const label = date === +today ? t("Hoy", "Today") : date === +tomorrow ? t("Mañana", "Tomorrow") : day.format(date);
        return <section key={date} aria-labelledby={`calendar-day-${date}`}>
          <h3 id={`calendar-day-${date}`}>{label}</h3>
          <ul className="calendar-events">
            {entries.map((event) => {
              const action = actionFor(event);
              const highlight = event === nearest ? (event.startMs <= now ? "current" : "next") : undefined;
              const when = event.allDay ? t("Todo el día", "All day")
                : locale === "en-US" && event.startMs <= event.endMs ? time.formatRange(event.startMs, event.endMs)
                : `${time.format(event.startMs)}–${time.format(event.endMs)}`;
              return <li key={event.occurrenceKey ?? `${event.id}-${event.startMs}`}>
                <button type="button" className="calendar-event" disabled={busy} onClick={() => onChoose(event)}
                  data-highlight={highlight} aria-current={highlight === "current" ? "time" : undefined}>
                  <span className="calendar-when">{when}
                    {highlight && <small className="calendar-priority">{highlight === "current" ? t("En curso", "In progress") : t("Próxima", "Up next")}</small>}
                    {event.seriesKey && <small>{t("Recurrente", "Recurring")}</small>}
                  </span>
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

  return <Modal title={t("Calendario de macOS", "macOS Calendar")} className="calendar-modal" close={onClose} closeDisabled={busy} restoreFocusTo={restoreFocusTo}>
    <div className="calendar-assist">{body()}</div>
    <footer className="modal-actions">
      <button type="button" onClick={onManual} disabled={busy}>{fromSetup ? t("Volver a la preparación", "Back to setup") : t("Preparar sin evento", "Set up without an event")}</button>
    </footer>
  </Modal>;
}

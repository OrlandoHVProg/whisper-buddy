import { useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Activity, AudioLines, Captions, Command, MessageCircle, PanelsTopLeft, Server, X } from "lucide-react";
import type { CaptureOptions, Device, LocalSource, MeetingRecord, ScreenshotInfo } from "./api";
import { Modal } from "./Dialog";
import { useI18n } from "./i18n";
import { countLocalSources } from "./LocalSources";
import { UpdateButton, UpdateDialog, type Updates } from "./Updates";
import { WhisperDevLink } from "./WhisperDevLink";
import "./settings.css";

const preferences = ["audio", "transcript", "assistant", "window", "publishing"] as const;
type Preference = typeof preferences[number];
type Section = Preference | "session";

interface Props {
  busy: boolean;
  close: () => void;
  error: string;
  footer: ReactNode;
  showAbout: boolean;
  updates: Updates;
  updateBlocked: boolean;
  session?: { status: string; content: ReactNode; needsAudio: boolean };
  children: Record<Preference, ReactNode>;
  details: Record<Preference, string>;
}

export function SettingsDialog({ busy, close, error, footer, showAbout, updates, updateBlocked, children, details, session }: Props) {
  const { t } = useI18n();
  const id = useId();
  const sections: readonly Section[] = session ? ["session", ...preferences] : preferences;
  const [tab, select] = useState<Section>(session && !session.needsAudio ? "session" : "audio");
  const selected = tab === "session" && !session ? "audio" : tab;
  const tabs = useRef<Partial<Record<Section, HTMLButtonElement>>>({});
  const [view, setView] = useState<"initial" | "updates" | "return">("initial");
  // Swap the dialog, retaining only this visit's selected category and return target.
  if (view === "updates") {
    return <UpdateDialog updates={updates} blocked={updateBlocked} close={() => setView("return")} />;
  }
  const restoreUpdates = showAbout && view === "return";
  const labels = {
    session: [Activity, t("Esta reunión", "This session"), t("Esta reunión", "This session")],
    audio: [AudioLines, t("Audio", "Audio"), t("Fuentes de audio", "Audio sources")],
    transcript: [Captions, t("Transcripción", "Transcription"), t("Transcripción local", "Local transcription")],
    assistant: [MessageCircle, t("Asistencia", "Assistant"), t("Asistencia", "Assistant")],
    window: [PanelsTopLeft, t("Ventana e idioma", "Window & language"), t("Ventana e idioma", "Window & language")],
    publishing: [Server, t("Publicación", "Publishing"), t("Publicación privada", "Private publishing")],
  } as const;

  function activate(key: Section) {
    if (busy) return;
    select(key);
    tabs.current[key]?.focus();
  }

  function navigate(event: KeyboardEvent, index: number) {
    const next = {
      ArrowRight: index + 1, ArrowDown: index + 1, ArrowLeft: index - 1, ArrowUp: index - 1,
      Home: 0, End: sections.length - 1,
    }[event.key];
    if (next === undefined || busy) return;
    event.preventDefault();
    activate(sections[(next + sections.length) % sections.length]);
  }

  return <Modal title={t("Ajustes", "Settings")} header={false} className="settings-modal" close={close} closeDisabled={busy}>
    <div className="settings-layout">
      {/* Tab from the selected category enters its controls. Shift+Tab reaches Close. */}
      <button type="button" className="icon-button settings-close" disabled={busy} onClick={close}
        aria-label={t("Cerrar", "Close")}><X size={18} aria-hidden="true" /></button>
      <div className="settings-sidebar">
        <h2>{t("Ajustes", "Settings")}</h2>
        <div className="settings-navigation" role="tablist" aria-label={t("Secciones", "Sections")} aria-orientation="vertical">
          {sections.map((key, index) => {
            const [Icon, label] = labels[key];
            const current = selected === key;
            const detail = key === "session" ? session?.status : details[key];
            return <button key={key} type="button" role="tab" ref={el => { tabs.current[key] = el ?? undefined; }}
              aria-controls={`${id}-${key}`} id={`${id}-tab-${key}`} aria-selected={current} aria-label={label}
              aria-describedby={detail ? `${id}-detail-${key}` : undefined} title={detail ? `${label} · ${detail}` : label}
              aria-disabled={busy && !current} tabIndex={current ? 0 : -1} data-dialog-focus={(current && !restoreUpdates) || undefined}
              onClick={() => activate(key)} onKeyDown={event => navigate(event, index)}>
              <Icon size={18} strokeWidth={1.8} aria-hidden="true" />
              <span>{label}<small id={`${id}-detail-${key}`}>{detail}</small></span>
            </button>;
          })}
        </div>
      </div>
      <div className="settings-content">
        <div className="settings-title">
          <h3 id={`${id}-title`}>{labels[selected][2]}{selected === "session" && <span> · {session?.status}</span>}</h3>
        </div>
        {error && <p className="dialog-feedback warning" role="alert">{error}</p>}
        {sections.map(key => <div key={key} role="tabpanel" className="settings-pane"
          hidden={selected !== key} tabIndex={key === "session" ? 0 : undefined}
          aria-labelledby={`${id}-tab-${key}`} id={`${id}-${key}`}>
          {selected === key && <section className={`settings-section settings-${key}`} aria-labelledby={`${id}-title`}>
            {key === "session" ? session?.content : <div className="form-grid">{children[key]}</div>}
          </section>}
        </div>)}
        {footer}
      </div>
      {showAbout && <footer className="settings-about">
        <UpdateButton updates={updates} restoreFocus={restoreUpdates} open={() => setView("updates")} />
        <WhisperDevLink />
      </footer>}
    </div>
  </Modal>;
}

interface SessionSettingsProps {
  record: MeetingRecord;
  capture: CaptureOptions;
  devices: { inputs: Device[]; outputs: Device[] };
  processName?: string;
  transcription: string;
  provider: string;
  model?: string;
  blockedReason?: string;
  live: boolean;
  allowAudio: boolean;
  sources?: LocalSource[];
  screenshots?: ScreenshotInfo[];
}

export function SessionSettings({ record: { meeting, documents }, capture, devices, processName, transcription,
  provider, model, blockedReason, live, allowAudio, sources, screenshots }: SessionSettingsProps) {
  const { t } = useI18n();
  const unavailable = t("No disponible", "Unavailable");
  const deviceName = (list: Device[], id: string) =>
    list.find(device => id === "default" ? device.is_default : device.id === id)?.name ?? unavailable;
  const remote = deviceName(capture.systemIsInput ? devices.inputs : devices.outputs, capture.systemDevice);
  const count = (allowed: number, total: number) => t(`${allowed} de ${total}`, `${allowed} of ${total}`);
  const whole = countLocalSources((sources ?? []).filter(item => item.wholeFiles));
  const audio = !allowAudio ? t("Sin permiso", "Not allowed") : live
    ? t("Hasta 12 s por consulta", "Up to 12 s per request")
    : t("Permitido · captura detenida", "Allowed · capture stopped");

  return <>
    <dl>
      <div><dt>{t("Asistente", "Assistant")}</dt><dd>{provider}
        {model && <span>{model}</span>}{blockedReason && <span className="warning">{blockedReason}</span>}</dd></div>
      <div><dt>{t("Transcripción", "Transcription")}</dt><dd>{transcription}</dd></div>
      {!meeting.endedAt && <>
        <div><dt>{t("Micrófono", "Microphone")}</dt><dd>{deviceName(devices.inputs, capture.micDevice)}</dd></div>
        <div><dt>{capture.systemIsInput ? t("Entrada virtual", "Virtual input") : t("Salida del sistema", "System output")}</dt>
          <dd>{remote}{!capture.systemIsInput && capture.processId != null && <span>{processName || unavailable}</span>}</dd></div>
      </>}
    </dl>
    <h4>{t("Permisos de Gemini", "Gemini permissions")}</h4>
    <dl>
      <div><dt>{t("Audio reciente", "Recent audio")}</dt><dd>{audio}</dd></div>
      {documents.length > 0 && <div><dt>PDF</dt><dd>{count(documents.filter(item => item.allowGemini).length, documents.length)}</dd></div>}
      {screenshots?.length !== 0 && <div><dt>{t("Texto de capturas", "Screenshot text")}</dt>
        <dd>{screenshots ? count(screenshots.filter(item => item.allowGemini).length, screenshots.length) : unavailable}</dd></div>}
      {sources?.length !== 0 && <div><dt>{t("Notas y código", "Notes and code")}</dt>
        <dd>{sources ? count(countLocalSources(sources.filter(item => item.allowGemini)), countLocalSources(sources)) : unavailable}
          {whole > 0 && <span>{t(`${whole} con archivos completos`, `${whole} with whole files`)}</span>}</dd></div>}
      {!documents.length && screenshots?.length === 0 && sources?.length === 0 &&
        <div><dt>{t("Adjuntos", "Attachments")}</dt><dd>{t("Sin archivos ni fuentes", "No files or sources")}</dd></div>}
      <div><dt>{t("Contexto previo", "Prior context")}</dt><dd>{meeting.usePreviousContext && meeting.allowPreviousContextInGemini
        ? t("Permitido", "Allowed") : t("Sin permiso", "Not allowed")}</dd></div>
    </dl>
  </>;
}

export function MeetingShortcuts() {
  const { t } = useI18n();
  return <div className="wide settings-shortcuts">
    <h4><Command size={15} aria-hidden="true" />{t("Atajos en directo", "Live shortcuts")}</h4>
    <dl>{[
      [t("Responder", "Reply"), "⌘↩"],
      [t("Capturar una ventana", "Capture a window"), "⌘⇧↩"],
      [t("Alternar vista dividida con foco en la app", "Toggle split view while focused"), "⌘⇧J"],
    ].map(([label, keys]) => <div key={keys}><dt>{label}</dt><dd><kbd>{keys}</kbd></dd></div>)}</dl>
  </div>;
}

import { useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { AudioLines, Captions, Command, MessageCircle, PanelsTopLeft, Server, X } from "lucide-react";
import { Modal } from "./Dialog";
import { useI18n } from "./i18n";
import "./settings.css";

const sections = ["audio", "transcript", "assistant", "window", "publishing"] as const;
type Section = typeof sections[number];

interface Props {
  busy: boolean;
  close: () => void;
  error: string;
  footer: ReactNode;
  children: Record<Section, ReactNode>;
  details: Record<Section, string>;
}

export function SettingsDialog({ busy, close, error, footer, children, details }: Props) {
  const { t } = useI18n();
  const id = useId();
  const [selected, select] = useState<Section>("audio");
  const tabs = useRef<Partial<Record<Section, HTMLButtonElement>>>({});
  const labels = {
    audio: [AudioLines, t("Audio", "Audio"), t("Fuentes de audio", "Audio sources")],
    transcript: [Captions, t("Transcripción", "Transcription"), t("Transcripción local", "Local transcription")],
    assistant: [MessageCircle, t("Asistencia", "Assistant"), t("Asistencia", "Assistant")],
    window: [PanelsTopLeft, t("Ventana e idioma", "Window & language"), t("Ventana e idioma", "Window & language")],
    publishing: [Server, t("Publicación", "Publishing"), t("Publicación privada", "Private publishing")],
  } as const;

  function navigate(event: KeyboardEvent, index: number) {
    const next = {
      ArrowRight: index + 1, ArrowDown: index + 1, ArrowLeft: index - 1, ArrowUp: index - 1,
      Home: 0, End: sections.length - 1,
    }[event.key];
    if (next === undefined || busy) return;
    event.preventDefault();
    const key = sections[(next + sections.length) % sections.length];
    select(key);
    tabs.current[key]?.focus();
  }

  return <Modal title={t("Ajustes", "Settings")} header={false} className="settings-modal" close={close} closeDisabled={busy}>
    <div className="settings-layout">
      <div className="settings-sidebar">
        <h2>{t("Ajustes", "Settings")}</h2>
        <div className="settings-navigation" role="tablist" aria-label={t("Secciones", "Sections")} aria-orientation="vertical">
          {sections.map((key, index) => {
            const [Icon, label] = labels[key];
            const current = selected === key;
            return <button key={key} type="button" role="tab" ref={el => { tabs.current[key] = el ?? undefined; }}
              aria-controls={`${id}-${key}`} id={`${id}-tab-${key}`} aria-selected={current} aria-label={label} title={label}
              aria-disabled={busy && !current} tabIndex={current ? 0 : -1} data-dialog-focus={current || undefined}
              onClick={() => { if (!busy) select(key); }} onKeyDown={event => navigate(event, index)}>
              <Icon size={18} strokeWidth={1.8} aria-hidden="true" />
              <span>{label}<small title={details[key]}>{details[key]}</small></span>
            </button>;
          })}
        </div>
      </div>
      <div className="settings-content">
        <div className="settings-title">
          <h3 id={`${id}-title`}>{labels[selected][2]}</h3>
          <button type="button" className="icon-button" disabled={busy} onClick={close} aria-label={t("Cerrar", "Close")}><X size={18} /></button>
        </div>
        {error && <p className="dialog-feedback warning" role="alert">{error}</p>}
        {sections.map(key => <div key={key} role="tabpanel" className="settings-pane"
          hidden={selected !== key} aria-labelledby={`${id}-tab-${key}`} id={`${id}-${key}`}>
          {selected === key && <section className={`settings-section settings-${key}`} aria-labelledby={`${id}-title`}>
            <div className="form-grid">{children[key]}</div>
          </section>}
        </div>)}
        {footer}
      </div>
    </div>
  </Modal>;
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

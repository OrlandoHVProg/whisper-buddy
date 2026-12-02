import { useEffect, useId, useRef, useState, type FormEvent, type ReactNode } from "react";
import { ArrowLeft, ArrowRight, CalendarDays, Check, Cpu, FileText, History, Languages, Plus, SlidersHorizontal, Users, UserRound, X } from "lucide-react";
import type { CalendarEvent, Document, Download, Profile, Provider, TranscriptionLanguage } from "./api";
import { localSourceAvailability, SetupLocalSources, useProfileLocalSources, type DraftLocalSource } from "./LocalSources";

export interface SessionDraft {
  title: string;
  profile: Profile;
  language: TranscriptionLanguage;
  brief: string;
  captureModel: string;
  provider: Provider;
  model: string;
  auto: boolean;
  retainAudio: boolean;
  audioConsent: boolean;
  pdfPaths: string[];
  localSources: DraftLocalSource[];
  reuse?: {
    meetingId: string;
    title: string;
    createdAt: string;
    documents: Document[];
    hasConversation: boolean;
    usePreviousContext: boolean;
    allowPreviousContextInGemini: boolean;
  };
}

interface SessionSetupProps {
  draft: SessionDraft;
  onChange: (draft: SessionDraft) => void;
  step: 1 | 2;
  onStep: (step: 1 | 2) => void;
  selectedEvent?: CalendarEvent;
  onCalendar: (opener: HTMLButtonElement) => void;
  onClearCalendar: () => void;
  onChoosePdf: () => void;
  onSubmit: () => void;
  onClose: () => void;
  busy: boolean;
  error?: string;
  readyModels: readonly string[];
  download?: Download;
  onDownload: (model: CaptureModel) => void;
  onCancelDownload: () => void;
}

const profiles = [
  { id: "meeting", label: "Reunión", icon: Users },
  { id: "interview", label: "Entrevista", icon: UserRound },
] as const;

export const captureModels = {
  "parakeet-ultra": { engine: "parakeet_tdt", id: "parakeet-ultra-int8", label: "Parakeet Ultra" },
  "whisper-turbo": { engine: "whisper_cpp", id: "large-v3-turbo-q5_0", label: "Whisper Turbo" },
};
export type CaptureModel = keyof typeof captureModels;

const recommendedCaptureModels: Record<TranscriptionLanguage, CaptureModel> = {
  auto: "parakeet-ultra",
  es: "whisper-turbo",
  en: "whisper-turbo",
};

export function captureModelFor(preferred: string, language: TranscriptionLanguage): CaptureModel {
  return Object.prototype.hasOwnProperty.call(captureModels, preferred)
    ? preferred as CaptureModel
    : recommendedCaptureModels[language];
}

export function CaptureModelOptions({ language }: { language: TranscriptionLanguage }) {
  return Object.entries(captureModels).map(([id, { label }]) =>
    <option key={id} value={id}>
      {id === recommendedCaptureModels[language] ? `${label} · Recomendado` : label}
    </option>
  );
}

export const transcriptionLanguages: Record<TranscriptionLanguage, string> = {
  auto: "Español e inglés",
  es: "Solo español",
  en: "Solo inglés",
};

export const providers: Record<Provider, string> = {
  ollama: "Ollama local",
  gemini_flash: "Gemini Flash · texto",
  gemini_live: "Gemini Live · audio",
  demo: "Simulador",
};
export const modelDefaults: Record<Exclude<Provider, "demo">, string> = {
  ollama: "gemma3:4b",
  gemini_flash: "gemini-3.5-flash-lite",
  gemini_live: "gemini-3.8-live",
};

const downloadStatuses: Record<string, string> = {
  starting: "Preparando descarga",
  downloading: "Descargando",
  verifying: "Verificando",
  extracting: "Instalando",
  cancelling: "Cancelando descarga",
  complete: "Descarga completa",
  cancelled: "Descarga cancelada",
  error: "No se pudo descargar",
};

export function modelDownloadActive(download?: Download) {
  return Boolean(download && ["starting", "downloading", "verifying", "extracting", "cancelling"].includes(download.status));
}

export function CaptureModelDownload({ model, available, download, onDownload, onCancelDownload, className, buttonLabel }: {
  model: CaptureModel;
  available: boolean;
  download?: Download;
  onDownload: (model: CaptureModel) => void;
  onCancelDownload: () => void;
  className?: string;
  buttonLabel?: string;
}) {
  const active = modelDownloadActive(download);
  const current = captureModels[model];
  const matching = download?.engine === current.engine && download.model_id === current.id;
  const progress = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (active) progress.current?.scrollIntoView?.({ block: "nearest" });
  }, [active]);

  const shown = download && (matching || active) ? download : undefined;
  const modelLabel = shown && Object.values(captureModels).find((entry) => entry.engine === shown.engine && entry.id === shown.model_id)?.label;
  if (available && (!shown || matching)) return null;
  return <div className={className ? `model-download ${className}` : "model-download"}>
    {!available && !(active && matching) && <button type="button" disabled={active} onClick={() => onDownload(model)}>
      {matching && download?.status === "error" ? "Reintentar descarga" : buttonLabel ?? "Descargar modelo"}
    </button>}
    {shown && !(available && matching) && <div ref={progress} className="download-status">
      <span className={shown.status === "error" ? "warning" : "muted-text"} role={shown.status === "error" ? "alert" : "status"}>
        {downloadStatuses[shown.status] ?? "Preparando modelo"}{modelLabel && <> · {modelLabel}</>}
      </span>
      {active && <div className="download-progress">
        <progress max={100} value={shown.status === "starting" ? undefined : shown.percent} aria-label="Progreso de la descarga" />
        {shown.status !== "starting" && <span aria-hidden="true">{Math.round(shown.percent)} %</span>}
      </div>}
      {shown.status === "downloading" && <div>
        <button type="button" onClick={onCancelDownload}>Cancelar descarga</button>
      </div>}
    </div>}
  </div>;
}

export function ResponseModelSetting({ provider, value, onChange }: {
  provider: Exclude<Provider, "demo">;
  value: string;
  onChange: (value: string) => void;
}) {
  const listId = useId();
  const defaultModel = modelDefaults[provider];
  return <div className="response-model">
    <div className="response-model-current">
      <strong>Modelo en uso</strong>
      <span>{value.trim() || defaultModel}</span>
    </div>
    <details className="response-model-advanced">
      <summary>Editar modelo</summary>
      <div className="response-model-editor">
        <label>Modelo de respuestas
          <input list={provider === "gemini_flash" ? listId : undefined} value={value}
            placeholder={defaultModel} onChange={(event) => onChange(event.target.value)} />
        </label>
        {provider === "gemini_flash" && <datalist id={listId}>
          <option value="gemini-3.5-flash-lite">Gemini 3.5 Flash-Lite</option>
          <option value="gemini-3.8-flash">Gemini 3.8 Flash</option>
        </datalist>}
        {value.trim() && <button type="button" onClick={() => onChange("")}>Usar modelo predeterminado</button>}
      </div>
    </details>
  </div>;
}

const eventDate = new Intl.DateTimeFormat("es-ES", { dateStyle: "medium", timeStyle: "short" });
const allDayDate = new Intl.DateTimeFormat("es-ES", { dateStyle: "medium" });

function SettingsRow({ id, title, detail, children }: { id: string; title: ReactNode; detail?: string; children: ReactNode }) {
  return <div className="session-setting-row">
    <div><label className="session-setting-title" htmlFor={id}>{title}</label>{detail && <p id={`${id}-detail`}>{detail}</p>}</div>
    <div className="session-control">{children}</div>
  </div>;
}

function SwitchSetting({ id, label, detail, checked, onChange }: { id: string; label: string; detail?: string; checked: boolean; onChange: (value: boolean) => void }) {
  return <SettingsRow id={id} title={label} detail={detail}>
    <input id={id} className="session-toggle" type="checkbox" role="switch" aria-describedby={detail ? `${id}-detail` : undefined}
      checked={checked} onChange={(event) => onChange(event.target.checked)} />
  </SettingsRow>;
}

export function SessionSetup({ draft, onChange, step, onStep, selectedEvent, onCalendar, onClearCalendar, onChoosePdf, onSubmit, onClose, busy, error, readyModels, download, onDownload, onCancelDownload }: SessionSetupProps) {
  const update = (change: Partial<SessionDraft>) => onChange({ ...draft, ...change });
  const selectedModel = captureModelFor(draft.captureModel, draft.language);
  const languageDetail = draft.language === "auto" ? "Detección automática" : undefined;
  const reuse = draft.reuse;
  const { inherited, profileError, retryProfile } = useProfileLocalSources(draft.profile);
  const availability = localSourceAvailability(inherited && [...inherited, ...draft.localSources], draft.provider, {
    preparing: true, error: Boolean(profileError),
  });
  const [sourcesExpanded, setSourcesExpanded] = useState(Boolean(reuse && draft.localSources.length));
  const sourceSummary = useRef<HTMLElement>(null);
  const focusSources = useRef(false);
  const titleField = useRef<HTMLInputElement>(null);
  const stepHeading = useRef<HTMLHeadingElement>(null);
  const [transitionStep, setTransitionStep] = useState<1 | 2>();
  const pointerSubmit = useRef(false);
  const addPdf = useRef<HTMLButtonElement>(null);
  const calendarButton = useRef<HTMLButtonElement>(null);
  const restorePdfFocus = useRef(false);
  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      if (step === 1 && focusSources.current) {
        focusSources.current = false;
        sourceSummary.current?.focus();
        return;
      }
      const target = step === 1 ? titleField.current : stepHeading.current;
      target?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
  }, [step]);
  useEffect(() => {
    if (!busy && restorePdfFocus.current) {
      restorePdfFocus.current = false;
      addPdf.current?.focus({ preventScroll: true });
    }
  }, [busy]);

  function updateReuse(change: Partial<NonNullable<SessionDraft["reuse"]>>) {
    if (reuse) update({ reuse: { ...reuse, ...change } });
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    const pointer = pointerSubmit.current;
    pointerSubmit.current = false;
    if (busy || !draft.title.trim()) return;
    if (step === 1) changeStep(2, pointer);
    else onSubmit();
  }

  function changeStep(next: 1 | 2, pointer: boolean) {
    if (next === step) return;
    setTransitionStep(pointer ? next : undefined);
    onStep(next);
  }

  return <form className="session-setup" onSubmit={submit} aria-describedby={error ? "session-setup-error" : undefined}>
    <nav className="session-setup-steps" aria-label="Pasos de creación">
      <button className="session-setup-step" type="button" aria-controls="session-setup-content" aria-current={step === 1 ? "step" : undefined} onClick={(event) => changeStep(1, event.detail > 0)} disabled={busy}>
        <span className="session-step-icon" aria-hidden="true">{step === 2 ? <Check size={17} /> : <CalendarDays size={17} />}</span>
        <span>Información</span>
      </button>
      <button className="session-setup-step" type="button" aria-controls="session-setup-content" aria-current={step === 2 ? "step" : undefined} onClick={(event) => changeStep(2, event.detail > 0)} disabled={busy || !draft.title.trim()}>
        <span className="session-step-icon" aria-hidden="true"><SlidersHorizontal size={17} /></span>
        <span>Configuración</span>
      </button>
    </nav>
    <section id="session-setup-content" className="session-setup-content" aria-labelledby="session-setup-title">
      <header className="session-setup-heading">
        <div><h2 id="session-setup-title" ref={stepHeading} tabIndex={-1}>{step === 1 ? reuse ? "Preparar otra sesión" : "Nueva reunión" : "Configurar la sesión"}</h2>
          {step === 2 && <p>{draft.title}</p>}
        </div>
        <button className="icon-button" type="button" aria-label="Cerrar" onClick={onClose} disabled={busy}><X size={19} /></button>
      </header>
      <div className="session-setup-scroll" key={step}>
      <fieldset className="session-setup-body" disabled={busy} data-step-motion={transitionStep === step ? step === 1 ? "back" : "next" : undefined}
        onAnimationEnd={(event) => { if (event.target === event.currentTarget) setTransitionStep(undefined); }}>
        {step === 1 ? <>
          <fieldset className="session-profile-options">
            <legend>Perfil</legend>
            {profiles.map(({ id, label, icon: Icon }) => <label className="session-profile-option" key={id} data-selected={draft.profile === id}>
              <input type="radio" name="session-profile" value={id} checked={draft.profile === id} onChange={() => update({ profile: id })} />
              <Icon aria-hidden="true" size={19} /><span>{label}</span>
            </label>)}
          </fieldset>
          <label>Nombre<input ref={titleField} autoFocus name="session-title" required value={draft.title}
            onChange={(event) => update({ title: event.target.value })} /></label>
          <div className="session-calendar" data-linked={Boolean(selectedEvent)}>
            {selectedEvent && <div className="session-calendar-linked">
              <CalendarDays size={16} aria-hidden="true" />
              <div><strong>{selectedEvent.title}</strong><small>{selectedEvent.allDay
                ? `${allDayDate.format(selectedEvent.startMs)} · Todo el día`
                : eventDate.format(selectedEvent.startMs)} · {selectedEvent.calendar}</small></div>
            </div>}
            <div className="session-calendar-actions">
              <button ref={calendarButton} type="button" onClick={(event) => onCalendar(event.currentTarget)}>{!selectedEvent && <CalendarDays size={15} aria-hidden="true" />}{selectedEvent ? "Cambiar evento" : "Elegir del calendario"}</button>
              {selectedEvent && <button type="button" className="icon-button" title="Quitar evento del calendario" aria-label="Quitar evento del calendario" onClick={() => {
                calendarButton.current?.focus({ preventScroll: true });
                onClearCalendar();
              }}><X size={15} aria-hidden="true" /></button>}
            </div>
          </div>
          <label>Contexto o preparación<textarea name="session-brief" rows={3} value={draft.brief}
            onChange={(event) => update({ brief: event.target.value })} placeholder="Agenda o notas" /></label>
          {reuse && <section className="session-previous" aria-labelledby="session-previous-label">
            <div className="session-previous-heading">
              <History size={16} aria-hidden="true" />
              <div>
                <h3 id="session-previous-label">Sesión anterior</h3>
                <p>{reuse.title} · {eventDate.format(new Date(reuse.createdAt))}</p>
              </div>
            </div>
            {reuse.hasConversation && <>
              <label className="session-previous-choice">
                <input type="checkbox" checked={reuse.usePreviousContext} onChange={(event) => updateReuse({
                  usePreviousContext: event.target.checked,
                  allowPreviousContextInGemini: false,
                })} />
                <span>Usar la conversación anterior como contexto</span>
              </label>
              {reuse.usePreviousContext && <label className="session-previous-choice">
                <input type="checkbox" aria-label="Permitir el envío a la nube para la conversación anterior" checked={reuse.allowPreviousContextInGemini}
                  aria-describedby="session-previous-cloud-detail"
                  onChange={(event) => updateReuse({ allowPreviousContextInGemini: event.target.checked })} />
                <span>Permitir el envío a la nube<small id="session-previous-cloud-detail">Solo extractos de esta conversación.</small></span>
              </label>}
            </>}
          </section>}
          <section className="session-documents" aria-labelledby="session-pdf-label">
            <h3 id="session-pdf-label">Documentos PDF</h3>
            {(draft.pdfPaths.length > 0 || Boolean(reuse?.documents.length)) && <ul className="session-document-list">
              {reuse?.documents.map((document) => <li key={document.id}><FileText aria-hidden="true" size={16} /><span>{document.name}</span>
                <button className="icon-button" type="button" aria-label={`Retirar ${document.name}`}
                  onClick={() => {
                    addPdf.current?.focus();
                    updateReuse({ documents: reuse.documents.filter((item) => item.id !== document.id) });
                  }}><X size={15} aria-hidden="true" /></button></li>)}
              {draft.pdfPaths.map((path, index) => {
                const name = path.split(/[\\/]/).pop() ?? path;
                return <li key={path}><FileText aria-hidden="true" size={16} /><span title={path}>{name}</span>
                  <button className="icon-button" type="button" aria-label={`Retirar ${name}`} onClick={() => {
                    addPdf.current?.focus();
                    update({ pdfPaths: draft.pdfPaths.filter((_, i) => i !== index) });
                  }}><X size={15} aria-hidden="true" /></button></li>;
              })}
            </ul>}
            <button className="session-add-pdf" ref={addPdf} type="button" onClick={() => { restorePdfFocus.current = true; onChoosePdf(); }}><Plus size={16} aria-hidden="true" /> Añadir PDF</button>
          </section>
          <SetupLocalSources sources={draft.localSources} inherited={inherited} profileError={profileError} retryProfile={retryProfile}
            availability={availability} expanded={sourcesExpanded} onExpand={setSourcesExpanded} summaryRef={sourceSummary}
            onChange={(localSources) => update({ localSources })} />
        </> : <div className="session-settings">
          <section className="session-settings-group" aria-labelledby="session-transcription-title">
          <h3 id="session-transcription-title">Transcripción</h3>
          <SettingsRow id="session-language" title={<><Languages size={15} aria-hidden="true" /> Idioma de transcripción</>} detail={languageDetail}>
            <select id="session-language" aria-describedby={languageDetail ? "session-language-detail" : undefined} value={draft.language} onChange={(event) => update({ language: event.target.value as TranscriptionLanguage })}>
              {Object.entries(transcriptionLanguages).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
            </select>
          </SettingsRow>
          <SettingsRow id="session-capture-model" title={<><Cpu size={15} aria-hidden="true" /> Transcripción local</>}>
            <select id="session-capture-model" value={selectedModel} onChange={(event) => update({ captureModel: event.target.value })}>
              <CaptureModelOptions language={draft.language} />
            </select>
          </SettingsRow>
          <CaptureModelDownload model={selectedModel} available={readyModels.includes(selectedModel)} download={download}
            onDownload={onDownload} onCancelDownload={onCancelDownload} />
          </section>
          <section className="session-settings-group" aria-labelledby="session-assistance-title">
          <h3 id="session-assistance-title">Asistencia</h3>
          <SettingsRow id="session-provider" title="Proveedor de respuestas">
            <select id="session-provider" value={draft.provider} onChange={(event) => update({ provider: event.target.value as Provider, model: "", audioConsent: false })}>
              {Object.entries(providers).map(([id, label]) => <option value={id} key={id}>{label}</option>)}
            </select>
          </SettingsRow>
          <SettingsRow id="session-review-sources" title="Fuentes locales" detail={availability}>
            <button id="session-review-sources" type="button" aria-label="Revisar fuentes locales" aria-describedby="session-review-sources-detail" onClick={() => {
              focusSources.current = true;
              setSourcesExpanded(true);
              onStep(1);
            }}>Revisar fuentes locales</button>
          </SettingsRow>
          {draft.provider !== "demo" && <ResponseModelSetting provider={draft.provider} value={draft.model} onChange={(model) => update({ model })} />}
          {draft.provider === "gemini_live" && <SwitchSetting id="session-audio-consent" label="Autorizar audio para Gemini Live"
            detail="Hasta 12 segundos de audio reciente por consulta." checked={draft.audioConsent} onChange={(audioConsent) => update({ audioConsent })} />}
          <SwitchSetting id="session-auto-answer" label="Auto-Answer"
            checked={draft.auto} onChange={(auto) => update({ auto })} />
          </section>
          <section className="session-settings-group" aria-labelledby="session-recording-title">
            <h3 id="session-recording-title">Grabación</h3>
            <SwitchSetting id="session-retain-audio" label="Guardar pistas WAV"
              checked={draft.retainAudio} onChange={(retainAudio) => update({ retainAudio })} />
          </section>
        </div>}
      </fieldset>
      </div>
      {error && <p id="session-setup-error" className="warning session-setup-error" role="alert">{error}</p>}
      <footer className="session-setup-footer">
        {step === 1 ? <button type="button" onClick={onClose} disabled={busy}>Cancelar</button> : <button type="button" onClick={(event) => changeStep(1, event.detail > 0)} disabled={busy}><ArrowLeft size={16} /> Atrás</button>}
        <button className="primary" type="submit" disabled={busy || !draft.title.trim()} onClick={(event) => { pointerSubmit.current = event.detail > 0; }}>
          {step === 1 ? <>Continuar <ArrowRight size={16} /></> : busy ? "Creando…" : "Crear reunión"}
        </button>
      </footer>
    </section>
  </form>;
}

export default SessionSetup;

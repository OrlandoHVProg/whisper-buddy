import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type FormEvent, type ReactNode, type RefObject } from "react";
import { ArrowLeft, ArrowRight, AudioLines, CalendarDays, Check, Cpu, History, Languages, MessageCircle, Play, SlidersHorizontal, Users, UserRound, X } from "lucide-react";
import { commands, type CalendarEvent, type CaptureOptions, type Download, type GeminiAccess, type Provider, type TranscriptionLanguage } from "./api";
import { useI18n, type Translate } from "./i18n";
import { countLocalSources, localSourceAvailability, SetupLocalSources, useProfileLocalSources } from "./LocalSources";
import { SetupDocuments, useProfileDocuments } from "./SetupDocuments";
import { asksToReadAhead, canReadAhead, draftDocuments, effectiveTranscriptionLanguage, notesModels, selectDraftProfile, selectDraftProvider, validResponseModel, validateCaptureSource, type SessionDraft } from "./setupPolicy";
import "./sessionSetup.css";

export { effectiveTranscriptionLanguage, validateCaptureSource, type SessionDraft } from "./setupPolicy";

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
  onStart?: () => void;
  capture?: CaptureOptions;
  defaultMic?: string;
  processName?: string;
  defaultProvider?: Provider;
  defaultModel?: string;
  onSaveDefault?: (provider: Provider, model: string) => void;
  agenda?: ReactNode;
  onClose: () => void;
  busy: boolean;
  error?: string;
  readyModels: readonly string[];
  download?: Download;
  onDownload: (model: CaptureModel) => void;
  onCancelDownload: () => void;
}

const profiles = [
  { id: "meeting", label: ["Reunión", "Meeting"], icon: Users },
  { id: "interview", label: ["Entrevista", "Interview"], icon: UserRound },
] as const;

// Rounded catalog download sizes, checked against the native registry in setupPolicy.test.ts.
export const captureModels = {
  "parakeet-ultra": { engine: "parakeet_tdt", id: "parakeet-ultra-int8", label: "Parakeet Ultra", sizeMB: 487 },
  "whisper-turbo": { engine: "whisper_cpp", id: "large-v3-turbo-q5_0", label: "Whisper Turbo", sizeMB: 574 },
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

export function draftLanguage(draft: SessionDraft, language: TranscriptionLanguage): SessionDraft {
  return { ...draft, language, captureModel: draft.captureModelManual ? draft.captureModel : recommendedCaptureModels[language] };
}

export function CaptureModelOptions({ language }: { language: TranscriptionLanguage }) {
  const { t } = useI18n();
  return Object.entries(captureModels).map(([id, { label }]) =>
    <option key={id} value={id}>
      {id === recommendedCaptureModels[language] ? `${label} · ${t("Recomendado", "Recommended")}` : label}
    </option>
  );
}

export const transcriptionLanguages: Record<TranscriptionLanguage, readonly [string, string]> = {
  auto: ["Español e inglés", "Spanish and English"],
  es: ["Solo español", "Spanish only"],
  en: ["Solo inglés", "English only"],
};

export function transcriptionLanguageLabel(language: TranscriptionLanguage, t: Translate) {
  return t(...transcriptionLanguages[language]);
}

export const providers: Record<Provider, readonly [string, string]> = {
  ollama: ["Ollama local", "Local Ollama"],
  gemini_flash: ["Gemini Flash · texto", "Gemini Flash · text"],
  gemini_live: ["Gemini Live · audio", "Gemini Live · audio"],
  demo: ["Simulador", "Simulator"],
};
export function providerLabel(provider: Provider, t: Translate) {
  return t(...providers[provider]);
}
export const alternateFlashLite = "gemini-3.1-flash-lite";

export const modelDefaults: Record<Exclude<Provider, "demo">, string> = {
  ollama: "gemma3:4b",
  gemini_flash: "gemini-3.5-flash-lite",
  gemini_live: "gemini-3.8-live",
};

const downloadStatuses: Record<string, readonly [string, string]> = {
  starting: ["Preparando descarga", "Preparing download"],
  downloading: ["Descargando", "Downloading"],
  verifying: ["Verificando", "Verifying"],
  extracting: ["Instalando", "Installing"],
  cancelling: ["Cancelando descarga", "Cancelling download"],
  complete: ["Descarga completa", "Download complete"],
  cancelled: ["Descarga cancelada", "Download cancelled"],
  error: ["No se pudo descargar", "Download failed"],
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
  const { t } = useI18n();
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
    {!available && !active && <small className="muted-text">{t(`Descarga aproximada de ${current.sizeMB} MB`, `Approx. ${current.sizeMB} MB download`)}</small>}
    {!available && !(active && matching) && <button type="button" disabled={active} onClick={() => onDownload(model)}>
      {matching && download?.status === "error" ? t("Reintentar descarga", "Retry download") : buttonLabel ?? t("Descargar modelo", "Download model")}
    </button>}
    {shown && !(available && matching) && <div ref={progress} className="download-status">
      <span className={shown.status === "error" ? "warning" : "muted-text"} role={shown.status === "error" ? "alert" : "status"}>
        {t(...(downloadStatuses[shown.status] ?? ["Preparando modelo", "Preparing model"]))}{modelLabel && <> · {modelLabel}</>}
      </span>
      {active && <div className="download-progress">
        <progress max={100} value={shown.status === "starting" ? undefined : shown.percent} aria-label={t("Progreso de la descarga", "Download progress")} />
        {shown.status !== "starting" && <span aria-hidden="true">{Math.round(shown.percent)} %</span>}
      </div>}
      {shown.status === "downloading" && <div>
        <button type="button" onClick={onCancelDownload}>{t("Cancelar descarga", "Cancel download")}</button>
      </div>}
    </div>}
  </div>;
}

export function ResponseModelSetting({ provider, value, label, onChange }: {
  provider: Exclude<Provider, "demo">;
  value: string;
  label?: string;
  onChange: (value: string) => void;
}) {
  const { t } = useI18n();
  const listId = useId();
  const defaultModel = modelDefaults[provider];
  const valid = validResponseModel(value);
  return <div className="response-model">
    <div className="response-model-current">
      <strong>{label ?? t("Modelo elegido", "Selected model")}</strong>
      <span>{value.trim() || defaultModel}</span>
    </div>
    <details className="response-model-advanced">
      <summary>{t("Editar modelo", "Edit model")}</summary>
      <div className="response-model-editor">
        <label>{t("Modelo de respuestas", "Response model")}
          <input list={provider === "gemini_flash" ? listId : undefined} value={value}
            aria-invalid={!valid || undefined} aria-describedby={valid ? undefined : listId + "-error"}
            placeholder={defaultModel} onChange={(event) => onChange(event.target.value)} />
        </label>
        {!valid && <p role="alert" className="warning" id={listId + "-error"}>{t("Máximo 100 caracteres. Usa letras sin acentos, números, punto, dos puntos, guion o guion bajo.",
          "Use up to 100 characters. Only ASCII letters, numbers, periods, colons, hyphens and underscores are allowed.")}</p>}
        {provider === "gemini_flash" && <datalist id={listId}>
          <option value="gemini-3.5-flash-lite">Gemini 3.5 Flash-Lite</option>
          <option value={alternateFlashLite}>Gemini 3.1 Flash-Lite</option>
          <option value="gemini-3.8-flash">Gemini 3.8 Flash</option>
        </datalist>}
        {value.trim() && <button type="button" onClick={() => onChange("")}>{t("Usar modelo predeterminado", "Use default model")}</button>}
      </div>
    </details>
  </div>;
}

export function notesModelDetail(t: Translate) {
  return t("Aparta de las respuestas lo que es solo para ti. Hydrogen deja pasar menos frases privadas, pero tarda más y tiene menos lecturas gratuitas al día. Si no está disponible, lee Flash-Lite.",
    "Sets aside what is only for you before answering. Hydrogen misses fewer private sentences, but takes longer and has fewer free readings a day. If it is unavailable, Flash-Lite reads.");
}

export function NotesModelSelect({ value, onChange, ...select }: {
  value?: string; onChange: (model: string) => void; id?: string; disabled?: boolean; "aria-describedby"?: string;
}) {
  const { t } = useI18n();
  const [first] = Object.keys(notesModels);
  return <select {...select} value={value ?? first} onChange={(event) => onChange(event.target.value)}>
    {Object.entries(notesModels).map(([id, name]) => <option key={id} value={id}>{id === first ? t(`${name} · recomendado`, `${name} · recommended`) : name}</option>)}
  </select>;
}

function SettingsRow({ id, title, detail, children }: { id: string; title: ReactNode; detail?: string; children: ReactNode }) {
  return <div className="session-setting-row">
    <div><label className="session-setting-title" htmlFor={id}>{title}</label>{detail && <p id={`${id}-detail`}>{detail}</p>}</div>
    <div className="session-control">{children}</div>
  </div>;
}

/** Gemini never reads the notes in full without an answer to this, and nothing is chosen beforehand. */
function ReadAheadQuestion({ value, missing, onChange, firstRef }: {
  value?: boolean; missing: boolean; onChange: (value: boolean) => void; firstRef: RefObject<HTMLInputElement>;
}) {
  const { t } = useI18n();
  const id = useId();
  const options = [
    { answer: true, label: t("Sí, enteras", "Yes, in full"),
      detail: t("Recibe la sesión anterior y las carpetas de hasta 40 notas autorizadas, aparta lo que es solo para ti y responde con todo.",
        "It gets the previous session and the authorized folders of up to 40 notes, sets aside what is only for you and answers with all of it.") },
    { answer: false, label: t("No, solo extractos", "No, only excerpts"),
      detail: t("Recibe los extractos relacionados con cada pregunta. Puede faltarle algo que esté en tus notas.",
        "It gets the excerpts related to each question. It may miss something in your notes.") },
  ];
  return <fieldset className="session-read-ahead" role="radiogroup" aria-describedby={missing ? id : undefined} aria-invalid={missing || undefined}>
    <legend>{t("¿Puede Gemini leer tus notas antes de empezar?", "May Gemini read your notes before starting?")}</legend>
    {options.map(({ answer, label, detail }) => <label className="session-previous-choice" key={label}>
      <input ref={answer ? firstRef : undefined} type="radio" name="session-read-ahead" checked={value === answer}
        aria-label={label} aria-describedby={`${id}-${answer}`} onChange={() => onChange(answer)} />
      <span>{label}<small id={`${id}-${answer}`}>{detail}</small></span>
    </label>)}
    {missing && <p id={id} className="warning" role="alert">{t("Elige una respuesta para crear la entrevista.", "Choose an answer to create the interview.")}</p>}
  </fieldset>;
}

function SwitchSetting({ id, label, detail, checked, onChange }: { id: string; label: string; detail?: string; checked: boolean; onChange: (value: boolean) => void }) {
  return <SettingsRow id={id} title={label} detail={detail}>
    <input id={id} className="session-toggle" type="checkbox" role="switch" aria-describedby={detail ? `${id}-detail` : undefined}
      checked={checked} onChange={(event) => onChange(event.target.checked)} />
  </SettingsRow>;
}

export function SessionSetup({
  draft, onChange, step, onStep, selectedEvent, onCalendar, onClearCalendar, onChoosePdf, onSubmit, onClose,
  busy, error, readyModels, download, onDownload, onCancelDownload, onStart, capture, defaultMic,
  processName, defaultProvider, defaultModel, onSaveDefault, agenda,
}: SessionSetupProps) {
  const { t, locale } = useI18n();
  const eventDate = useMemo(() => new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }), [locale]);
  const allDayDate = useMemo(() => new Intl.DateTimeFormat(locale, { dateStyle: "medium" }), [locale]);
  const update = (change: Partial<SessionDraft>) => onChange({ ...draft, ...change });
  const selectedModel = captureModelFor(draft.captureModel, draft.language);
  const effective = effectiveTranscriptionLanguage(selectedModel, draft.language);
  const mismatch = effective !== draft.language;
  const languageDetail = effective === "auto" ? t("Detección automática", "Automatic detection") : undefined;
  const modelReady = readyModels.includes(selectedModel);
  const modelDownloading = modelDownloadActive(download) && download?.engine === captureModels[selectedModel].engine
    && download.model_id === captureModels[selectedModel].id;
  const captureError = capture && (validateCaptureSource(capture, t, defaultMic) ||
    (!capture.systemIsInput && capture.processId != null && !processName
      ? t("Vuelve a elegir la aplicación de audio en Ajustes.", "Select the audio app again in Settings.")
      : undefined));
  const cloud = draft.provider === "gemini_flash" || draft.provider === "gemini_live";
  const liveBlocked = draft.provider === "gemini_live" && !draft.audioConsent;
  const validModel = draft.provider === "demo" || validResponseModel(draft.model);
  const [profileChanged, setProfileChanged] = useState(false);
  const [keyAccess, setKeyAccess] = useState<GeminiAccess | "unknown">();
  useEffect(() => {
    if (!cloud) return;
    let active = true;
    setKeyAccess(undefined);
    // Inspect the local credential state without prompting or contacting a provider.
    commands.geminiAccess().then(access => { if (active) setKeyAccess(access || "unknown"); })
      .catch(() => { if (active) setKeyAccess("unknown"); });
    return () => { active = false; };
  }, [cloud]);
  const missingKey = cloud && (keyAccess === "locked" || keyAccess === "missing");
  const reuse = draft.reuse;
  const { inherited, profileError, retryProfile } = useProfileLocalSources(draft.profile);
  const profilePdfs = useProfileDocuments(draft.profile);
  const documents = draftDocuments(draft, profilePdfs.files ?? []);
  const local = [...(inherited ?? []).filter(source => draft.includedSourceIds?.includes(source.id)), ...draft.localSources];
  const availability = !local.length && inherited && !profileError ? inherited.length
    ? t("Elige las fuentes del perfil que quieras usar en esta sesión.", "Choose the profile sources to use in this session.")
    : t("Sin notas ni repositorios", "No notes or repositories")
    : localSourceAvailability(inherited && local, draft.provider, { preparing: true, error: Boolean(profileError) }, t);
  const enabledPdfs = documents.filter(doc => doc.included);
  const profileUnavailable = !!(profileError || profilePdfs.error);
  const loadingSources = (!inherited && !profileError) || (!profilePdfs.files && !profilePdfs.error);
  const sourceCount = countLocalSources(local) + enabledPdfs.length;
  const permittedPdfs = enabledPdfs.filter(doc => doc.allowed).length;
  const permitted = countLocalSources(local.filter(source => source.allowGemini)) + permittedPdfs;
  const readAheadAsked = asksToReadAhead(draft, local);
  const unanswered = readAheadAsked && draft.readAhead === undefined;
  const [answerMissing, setAnswerMissing] = useState(false);
  const readAheadField = useRef<HTMLInputElement>(null);
  const focusReadAhead = useRef(false);
  const wholeFiles = draft.provider === "gemini_flash" && local.some(source => source.wholeFiles);
  const startReady = !busy && !!draft.title.trim() && validModel && modelReady && !captureError && !profileUnavailable && !loadingSources;
  const selectedDefault = draft.provider === defaultProvider && draft.provider !== "demo"
    && (draft.model.trim() || modelDefaults[draft.provider]) === (defaultModel?.trim() || modelDefaults[draft.provider]);
  const pdfEditor = <SetupDocuments draft={draft} documents={documents} onChange={onChange} onChoosePdf={onChoosePdf}
    busy={busy} loading={!profilePdfs.files && !profilePdfs.error} error={profilePdfs.error} retry={profilePdfs.retry} />;
  const sourceStatus = profileUnavailable ? t("No se pudo verificar el perfil", "Could not verify profile")
    : loadingSources ? t("Comprobando fuentes…", "Checking sources…")
    : !sourceCount ? t("Sin adjuntos", "No attachments")
    : sourceCount === 1 && cloud ? (permitted ? t("1 adjunto autorizado", "1 authorized attachment") : t("1 adjunto solo local", "1 local-only attachment"))
    : cloud ? t(`${permitted} de ${sourceCount} adjuntos autorizados`, `${permitted} of ${sourceCount} attachments authorized`)
    : sourceCount === 1 ? t("1 adjunto local", "1 local attachment") : t(`${sourceCount} adjuntos locales`, `${sourceCount} local attachments`);
  const autoPause = liveBlocked ? t("En espera hasta autorizar el audio.", "Waiting for audio permission.")
    : missingKey ? t("En espera hasta configurar la clave.", "Waiting for a key.") : undefined;
  const mic = capture?.micDevice === "default" ? defaultMic || t("Predeterminado", "Default") : capture?.micDevice;
  const remote = capture?.processId ? processName || t("Revisar aplicación", "Check audio app")
    : capture?.systemIsInput ? capture.systemDevice || t("Falta entrada", "Missing input")
    : capture?.systemDevice && capture.systemDevice !== "default" ? capture.systemDevice : t("Salida del Mac", "Mac output");
  const [expandChoice, setSourcesExpanded] = useState<boolean>();
  const sourcesExpanded = expandChoice ?? Boolean(inherited?.length || profileError || (reuse && draft.localSources.length));
  const sourceSummary = useRef<HTMLElement>(null);
  const focusSources = useRef(false);
  const titleField = useRef<HTMLInputElement>(null);
  const stepHeading = useRef<HTMLHeadingElement>(null);
  const [transitionStep, setTransitionStep] = useState<1 | 2>();
  const pointerSubmit = useRef(false);
  const calendarButton = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    if (step === 1 && focusSources.current) {
      focusSources.current = false;
      sourceSummary.current?.focus();
      return;
    }
    if (step === 2 && focusReadAhead.current) {
      focusReadAhead.current = false;
      readAheadField.current?.focus();
      return;
    }
    const target = step === 1 ? titleField.current : stepHeading.current;
    target?.focus({ preventScroll: true });
  }, [step]);
  function updateReuse(change: Partial<NonNullable<SessionDraft["reuse"]>>) {
    if (reuse) update({ reuse: { ...reuse, ...change } });
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    const pointer = pointerSubmit.current;
    pointerSubmit.current = false;
    if (busy || !draft.title.trim()) return;
    if (step === 1) changeStep(2, pointer);
    else if (validModel && !loadingSources) create(onSubmit);
  }

  /** The question is answered before creating, so that the first turn already finds the notes read. */
  function create(action: () => void) {
    if (!unanswered) return action();
    setAnswerMissing(true);
    if (step === 2) return readAheadField.current?.focus();
    focusReadAhead.current = true;
    onStep(2);
  }

  function changeStep(next: 1 | 2, pointer: boolean) {
    if (next === step) return;
    setTransitionStep(pointer ? next : undefined);
    onStep(next);
  }

  return <form className="session-setup" onSubmit={submit} aria-describedby={error ? "session-setup-error" : undefined}>
    <nav className="session-setup-steps" aria-label={t("Pasos de creación", "Session setup steps")}>
      <button className="session-setup-step" type="button" aria-controls="session-setup-content" aria-current={step === 1 ? "step" : undefined} onClick={(event) => changeStep(1, event.detail > 0)} disabled={busy}>
        <span className="session-step-icon" aria-hidden="true">{step === 2 ? <Check size={17} /> : <CalendarDays size={17} />}</span>
        <span>{t("Información", "Details")}</span>
      </button>
      <button className="session-setup-step" type="button" aria-controls="session-setup-content" aria-current={step === 2 ? "step" : undefined} onClick={(event) => changeStep(2, event.detail > 0)} disabled={busy || !draft.title.trim()}>
        <span className="session-step-icon" aria-hidden="true"><SlidersHorizontal size={17} /></span>
        <span>{t("Configuración", "Settings")}</span>
      </button>
      <div className="setup-preflight">
        <div>
          <strong><Cpu aria-hidden="true" size={16} />{captureModels[selectedModel].label}</strong>
          <span>{effective === "auto" ? t("Idioma automático", "Auto language") : transcriptionLanguageLabel(effective, t)}</span>
          <span className={modelReady ? undefined : "warning"}>{modelReady ? t("Listo en este Mac", "Ready on this Mac")
            : modelDownloading ? t("Descarga en curso", "Download in progress") : t("Descarga pendiente", "Download needed")}</span>
        </div>
        {capture && <div>
          <strong><AudioLines aria-hidden="true" size={16} />{t("Audio", "Audio")}</strong>
          <span title={mic}>{mic}</span>
          <span title={remote}>{remote}</span>
          <span>{draft.retainAudio ? t("Guardar WAV", "Save WAV") : t("Sin guardar WAV", "No WAV files")}</span>
        </div>}
        <div>
          <strong><MessageCircle aria-hidden="true" size={16} />{providerLabel(draft.provider, t)}</strong>
          {cloud && <span>{wholeFiles ? t("Pregunta, contexto, extractos y archivos completos", "Question, context, excerpts and whole files")
            : t("Pregunta, contexto y extractos", "Question, context and excerpts")}</span>}
          <span className={profileUnavailable ? "warning" : undefined}>{sourceStatus}</span>
          {draft.provider === "gemini_live" && <span>{draft.audioConsent ? t("Audio hasta 12 s", "Up to 12 s of audio") : t("Sin permiso de audio", "No audio permission")}</span>}
          {reuse?.usePreviousContext && <span>{cloud && reuse.allowPreviousContextInGemini
            ? t("Conversación anterior autorizada", "Previous conversation authorized")
            : t("Conversación anterior local", "Previous conversation on device")}</span>}
          {draft.auto && <span>{autoPause ? t("Auto en espera", "Auto pending") : "Auto-Answer"}</span>}
        </div>
      </div>
    </nav>
    <section id="session-setup-content" className="session-setup-content" aria-labelledby="session-setup-title">
      <header className="session-setup-heading">
        <div><h2 id="session-setup-title" ref={stepHeading} tabIndex={-1}>{step === 1 ? reuse ? t("Preparar otra sesión", "Set up another session") : t("Nueva reunión", "New meeting") : t("Configurar la sesión", "Session settings")}</h2>
          {step === 2 && <p>{draft.title}</p>}
        </div>
        <button className="icon-button" type="button" aria-label={t("Cerrar", "Close")} onClick={onClose} disabled={busy}><X size={19} /></button>
      </header>
      <div className="session-setup-scroll" key={step}>
      <fieldset className="session-setup-body" disabled={busy} data-step-motion={transitionStep === step ? step === 1 ? "back" : "next" : undefined}
        onAnimationEnd={(event) => { if (event.target === event.currentTarget) setTransitionStep(undefined); }}>
        {step === 1 ? <>
          <fieldset className="session-profile-options">
            <legend>{t("Perfil", "Profile")}</legend>
            <div className="setup-profiles">
              {profiles.map(({ id, label, icon: Icon }) => <label className="session-profile-option" key={id} data-selected={draft.profile === id}>
                <input type="radio" name="session-profile" value={id} checked={draft.profile === id} onChange={() => {
                  setProfileChanged(Boolean(draft.localSources.length || draft.geminiDocumentIds?.length || draft.geminiPdfPaths?.length || draft.audioConsent || reuse?.usePreviousContext));
                  setSourcesExpanded(undefined);
                  onChange(selectDraftProfile(draft, id));
                }} />
                <Icon aria-hidden="true" size={16} /><span>{t(label[0], label[1])}</span>
              </label>)}
            </div>
          </fieldset>
          {profileChanged && <p role="status" className="setup-notice">{t(
            "Revisa las fuentes del nuevo perfil. Se restablecieron los permisos del borrador y los archivos añadidos quedan solo en esta sesión.",
            "Review the new profile's sources. Draft permissions were reset and added files are now limited to this session.")}</p>}
          <div className="setup-meeting-name">
            <label>{t("Nombre", "Name")}<input ref={titleField} data-dialog-focus name="session-title" required value={draft.title}
              onChange={(event) => update({ title: event.target.value })} /></label>
            <div className="session-calendar" data-linked={Boolean(selectedEvent)}>
              {selectedEvent && <div className="session-calendar-linked">
                <CalendarDays size={16} aria-hidden="true" />
                <div><strong>{selectedEvent.title}</strong><small>{selectedEvent.allDay
                  ? `${allDayDate.format(selectedEvent.startMs)} · ${t("Todo el día", "All day")}`
                  : eventDate.format(selectedEvent.startMs)} · {selectedEvent.calendar}</small></div>
              </div>}
              <div className="session-calendar-actions">
                <button ref={calendarButton} type="button" onClick={(event) => onCalendar(event.currentTarget)}>{!selectedEvent && <CalendarDays size={15} aria-hidden="true" />}{selectedEvent ? t("Cambiar evento", "Change event") : t("Elegir del calendario", "Choose from Calendar")}</button>
                {selectedEvent && <button type="button" className="icon-button" title={t("Quitar evento del calendario", "Remove calendar event")} aria-label={t("Quitar evento del calendario", "Remove calendar event")} onClick={() => {
                  calendarButton.current?.focus({ preventScroll: true });
                  onClearCalendar();
                }}><X size={15} aria-hidden="true" /></button>}
              </div>
            </div>
          </div>
          {agenda}
          <label>{t("Contexto o preparación", "Context or preparation")}<textarea name="session-brief" rows={3} value={draft.brief}
            onChange={(event) => update({ brief: event.target.value })} placeholder={draft.profile === "interview" ? t("Puesto, experiencia y temas para practicar", "Role, experience and topics to practise")
              : t("¿Qué hay que aclarar hoy? Por ejemplo, confirmar si se mantienen los 30 días de retención.",
                "What do we need to clarify today? For example, confirm whether the 30-day retention period still applies.")} /></label>
          {reuse && <section className="session-previous" aria-labelledby="session-previous-label">
            <div className="session-previous-heading">
              <History size={16} aria-hidden="true" />
              <div>
                <h3 id="session-previous-label">{t("Sesión anterior", "Previous session")}</h3>
                <p>{reuse.title} · {eventDate.format(new Date(reuse.createdAt))}</p>
              </div>
            </div>
            {reuse.hasConversation && <>
              <label className="session-previous-choice">
                <input type="checkbox" checked={reuse.usePreviousContext} onChange={(event) => updateReuse({
                  usePreviousContext: event.target.checked,
                  allowPreviousContextInGemini: false,
                })} />
                <span>{t("Usar la conversación anterior como contexto", "Use the previous conversation as context")}</span>
              </label>
              {reuse.usePreviousContext && <label className="session-previous-choice">
                <input type="checkbox" aria-label={t("Permitir el envío a la nube para la conversación anterior", "Allow the previous conversation to be sent to the cloud")} checked={reuse.allowPreviousContextInGemini}
                  aria-describedby="session-previous-cloud-detail"
                  onChange={(event) => updateReuse({ allowPreviousContextInGemini: event.target.checked })} />
                <span>{t("Permitir el envío a la nube", "Allow cloud access")}<small id="session-previous-cloud-detail">{t("Solo extractos de esta conversación.", "Only excerpts from this conversation.")}</small></span>
              </label>}
            </>}
          </section>}
          {pdfEditor}
          <SetupLocalSources key={draft.profile} profile={draft.profile} sources={draft.localSources} inherited={inherited} profileError={profileError} retryProfile={retryProfile}
            included={draft.includedSourceIds} onInclude={(includedSourceIds) => update({ includedSourceIds })}
            availability={availability} expanded={sourcesExpanded} onExpand={setSourcesExpanded} summaryRef={sourceSummary}
            onChange={(localSources) => update({ localSources })} />
        </> : <div className="session-settings">
          <section className="session-settings-group" aria-labelledby="session-transcription-title">
          <h3 id="session-transcription-title">{t("Transcripción", "Transcript")}</h3>
          <SettingsRow id="session-language" title={<><Languages size={15} aria-hidden="true" /> {t("Idioma de transcripción", "Transcription language")}</>} detail={languageDetail}>
            <select id="session-language" aria-describedby={languageDetail ? "session-language-detail" : undefined} value={draft.language} onChange={(event) => onChange(draftLanguage(draft, event.target.value as TranscriptionLanguage))}>
              {Object.entries(transcriptionLanguages).map(([id, label]) => <option key={id} value={id}>{t(...label)}</option>)}
            </select>
          </SettingsRow>
          <SettingsRow id="session-capture-model" title={<><Cpu size={15} aria-hidden="true" /> {t("Transcripción local", "Local transcription")}</>}>
            <select id="session-capture-model" value={selectedModel} onChange={(event) => update({ captureModel: event.target.value, captureModelManual: true })}>
              <CaptureModelOptions language={draft.language} />
            </select>
          </SettingsRow>
          {mismatch && <div className="setup-notice setup-language-warning" role="status">
            <span>{t("Parakeet Ultra detectará el idioma automáticamente.", "Parakeet Ultra will detect the language automatically.")}</span>
            <button type="button" onClick={() => update({ captureModel: "whisper-turbo", captureModelManual: false })}>
              {draft.language === "es" ? t("Fijar español con Turbo", "Use Turbo for Spanish only") : t("Fijar inglés con Turbo", "Use Turbo for English only")}
            </button>
          </div>}
          <CaptureModelDownload model={selectedModel} available={modelReady} download={download}
            onDownload={onDownload} onCancelDownload={onCancelDownload} />
          {capture?.processId && <p className="setup-notice">{t(
            "La aplicación seleccionada puede incluir el audio de varias pestañas.",
            "The selected app may include audio from several tabs.")}</p>}
          </section>
          <section className="session-settings-group" aria-labelledby="session-assistance-title">
          <h3 id="session-assistance-title">{t("Asistencia", "Assistant")}</h3>
          <SettingsRow id="session-provider" title={t("Proveedor de respuestas", "Response provider")}>
            <select id="session-provider" value={draft.provider} onChange={(event) => onChange(selectDraftProvider(draft, event.target.value as Provider))}>
              {Object.entries(providers).map(([id, label]) => <option value={id} key={id}>{t(...label)}</option>)}
            </select>
          </SettingsRow>
          {draft.provider !== "demo" && <ResponseModelSetting provider={draft.provider} value={draft.model} onChange={(model) => update({ model })} />}
          {onSaveDefault && draft.provider !== "demo" && <div className="setup-default-provider">
            {selectedDefault ? <span role="status">{t("Predeterminado para nuevas reuniones", "Default for new meetings")}</span>
              : <button type="button" disabled={!validModel} onClick={() => onSaveDefault(draft.provider, draft.model.trim())}>
                {t("Usar proveedor y modelo en nuevas reuniones", "Use provider and model for new meetings")}
              </button>}
          </div>}
          {cloud && <div className="setup-notice">
            <p>{t("Gemini puede recibir la pregunta, el contexto escrito, los PDF autorizados y extractos de la reunión y de las demás fuentes autorizadas.",
              "Gemini may receive your question, written context, authorized PDFs and excerpts from this meeting and other authorized sources.")}
              {wholeFiles && t(" De las fuentes con «Archivos completos», también archivos enteros.", " From sources with “Whole files”, also entire files.")}</p>
            <p className={missingKey ? "warning" : undefined} role="status">
              {keyAccess === "ready" ? t("Clave disponible. Conexión sin probar.", "Key available. Connection not tested.")
                : keyAccess === "missing" ? t("Añade la clave en Ajustes. Puedes transcribir mientras tanto.", "Add a key in Settings. You can still transcribe.")
                : keyAccess === "locked" ? t("Desbloquea la clave en Ajustes. Puedes seguir transcribiendo.", "Unlock the key in Settings. You can still transcribe.")
                : keyAccess === "unknown" ? t("No se pudo comprobar la clave.", "Could not check the key.")
                : t("Comprobando la clave…", "Checking key…")}
            </p>
          </div>}
          <details className="setup-pdf-review">
            <summary>{documents.length || profilePdfs.error ? <>
              {t("Revisar PDF", "Review PDFs")} · {enabledPdfs.length}
              {cloud && t(` · ${permittedPdfs} con permiso para Gemini`, ` · ${permittedPdfs} authorized for Gemini`)}
            </> : t("Adjuntar documentos PDF", "Attach PDF documents")}</summary>
            {pdfEditor}
          </details>
          <SettingsRow id="session-review-sources" title={t("Notas y repositorios", "Notes and repositories")} detail={availability}>
            <button id="session-review-sources" type="button" aria-label={t("Revisar fuentes locales", "Review local sources")} aria-describedby="session-review-sources-detail" onClick={() => {
              focusSources.current = true;
              setSourcesExpanded(true);
              onStep(1);
            }}>{t("Revisar fuentes locales", "Review local sources")}</button>
          </SettingsRow>
          {draft.provider === "gemini_live" && <SwitchSetting id="session-audio-consent" label={t("Autorizar audio para Gemini Live", "Allow audio for Gemini Live")}
            detail={t("Hasta 12 segundos por consulta durante la captura.", "Up to 12 seconds per request while capturing.")} checked={draft.audioConsent} onChange={(audioConsent) => update({ audioConsent })} />}
          {readAheadAsked && <ReadAheadQuestion value={draft.readAhead} missing={answerMissing && unanswered} firstRef={readAheadField}
            onChange={(readAhead) => update({ readAhead })} />}
          {canReadAhead(draft.profile, draft.provider) && <SettingsRow id="session-notes-model" title={t("Modelo que lee las notas", "Model that reads the notes")} detail={notesModelDetail(t)}>
            <NotesModelSelect id="session-notes-model" aria-describedby="session-notes-model-detail" value={draft.notesModel} onChange={(notesModel) => update({ notesModel })} />
          </SettingsRow>}
          <SwitchSetting id="session-auto-answer" label="Auto-Answer"
            detail={draft.auto && autoPause ? autoPause : t("Responde automáticamente a preguntas de la llamada.", "Automatically answer questions from the call.")}
            checked={draft.auto} onChange={(auto) => update({ auto })} />
          </section>
          <section className="session-settings-group" aria-labelledby="session-recording-title">
            <h3 id="session-recording-title">{t("Grabación", "Recording")}</h3>
            <SwitchSetting id="session-retain-audio" label={t("Guardar pistas WAV", "Save WAV tracks")}
              detail={t("Conserva una copia en este Mac.", "Keeps a copy on this Mac.")}
              checked={draft.retainAudio} onChange={(retainAudio) => update({ retainAudio })} />
          </section>
        </div>}
      </fieldset>
      </div>
      {onStart && (reuse || step === 2) && (captureError || !validModel || profileUnavailable) && <p className="warning session-setup-error" role="status">
        {captureError || (!validModel ? t("Revisa el modelo en Configuración.", "Check the model in Settings.")
          : t("Reintenta cargar las fuentes antes de iniciar la captura.", "Retry loading sources before starting capture."))}
      </p>}
      {error && <p id="session-setup-error" className="warning session-setup-error" role="alert">{error}</p>}
      <footer className="session-setup-footer">
        {step === 1 ? <button type="button" onClick={onClose} disabled={busy}>{t("Cancelar", "Cancel")}</button> : <button type="button" onClick={(event) => changeStep(1, event.detail > 0)} disabled={busy}><ArrowLeft size={16} /> {t("Atrás", "Back")}</button>}
        <button className={step === 1 || !onStart || !startReady ? "primary" : undefined} type="submit" disabled={busy || !draft.title.trim() || (step === 2 && (!validModel || loadingSources))} onClick={(event) => { pointerSubmit.current = event.detail > 0; }}>
          {step === 1 ? <>{t("Continuar", "Continue")} <ArrowRight size={16} /></> : busy ? t("Creando…", "Creating…") : t("Crear reunión", "Create meeting")}
        </button>
        {onStart && (reuse || step === 2) && <button className={step === 2 && startReady ? "primary" : undefined} type="button"
          disabled={!startReady} onClick={() => create(onStart)}>
          <Play size={15} aria-hidden="true" /> {t("Crear e iniciar captura", "Create and start capture")}
        </button>}
      </footer>
    </section>
  </form>;
}

export default SessionSetup;

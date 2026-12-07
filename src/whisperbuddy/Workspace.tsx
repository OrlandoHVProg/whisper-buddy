import { useCallback, useEffect, useId, useMemo, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent, type MouseEvent, type ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import { isTauri } from "@tauri-apps/api/core";
import { currentMonitor, getCurrentWindow, LogicalPosition, LogicalSize } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import type { ExportSnapshot, Screenshot } from "./api";
import { ArrowLeft, CalendarDays, CalendarPlus, ChevronRight, Circle, Clipboard, ExternalLink, FileText, FolderDown, FolderOpen, ListChecks, Maximize2, MessageSquare, MessageSquareReply, Play, Plus, Search, Send, Settings2, Shield, Square, SquarePen, Trash2, X } from "lucide-react";
import { commands, on, type Answer, type CalendarEvent, type Caption, type CaptionEvent, type CaptureOptions, type CaptureStatus, type Device, type Download, type Exports, type GeminiAccess, type LocalGeminiStatus, type LocalSourceKind, type Meeting, type MeetingOptions, type MeetingRecord, type Provider, type ResolvedCitation, type ResponseLength, type Review, type Segment, type Source, type Status } from "./api";
import { AutoAnswer } from "./autoAnswer";
import { AnswerText } from "./AnswerText";
import { BrandIcon } from "./BrandIcon";
import { CalendarPicker } from "./CalendarPicker";
import { GeminiLocalStorageSetting } from "./GeminiLocalStorageSetting";
import { DialogFeedback, Modal, TranscriptCitation, type Feedback } from "./Dialog";
import { useI18n, type Translate } from "./i18n";
import { SummaryReview } from "./SummaryReview";
import { AudioTrack, LiveSession, toggleLivePanel, type LivePanel } from "./LiveSession";
import { applyConfirmedTurn, createLiveTracks } from "./liveCapture";
import { countLocalSources, localSourceAvailability, localSourceName, MeetingLocalSources, useMeetingLocalSources } from "./LocalSources";
import { CaptureModelDownload, CaptureModelOptions, ResponseModelSetting, SessionSetup, captureModelFor, captureModels, modelDefaults, modelDownloadActive, providerLabel, providers, transcriptionLanguageLabel, type CaptureModel, type SessionDraft } from "./SessionSetup";

type ConfigurableProvider = Exclude<Provider, "demo">;
const responseLengthLabels = (t: Translate): Record<ResponseLength, string> => ({
  brief: t("Breve", "Brief"), standard: t("Estándar", "Standard"), detailed: t("Detallada", "Detailed"),
});
const statusLabels = (t: Translate): Record<Status, string> => ({
  unreviewed: t("Sin clasificar", "Unclassified"),
  requirement: t("Requisito", "Requirement"),
  agreed: t("Acuerdo", "Agreement"),
  proposed: t("Propuesta pendiente", "Open proposal"),
  superseded: t("Sustituido", "Superseded"),
  action: t("Acción", "Action"),
  question: t("Pregunta pendiente", "Open question"),
});
const exportNames: Record<keyof Exports, string> = { transcript: "transcripcion.md", minutes: "acta.md", tickets: "tickets.md", brief: "brief-claude.md" };
const deliveryLabels = (t: Translate): Record<keyof Exports, string> => ({
  transcript: t("Transcripción", "Transcript"), minutes: t("Acta", "Minutes"), tickets: "Tickets", brief: "Brief",
});
const exportTabs = Object.keys(exportNames) as (keyof Exports)[];
const defaultCapture: CaptureOptions = { micDevice: "default", systemDevice: "default", systemIsInput: false, model: "parakeet-ultra", retainAudio: false };
const defaultMeetingOptions: MeetingOptions = { autoAnswer: false, retainAudio: false, audioConsent: false };
const fmt = (ms = 0) => `${Math.floor(ms / 60000).toString().padStart(2, "0")}:${(Math.floor(ms / 1000) % 60).toString().padStart(2, "0")}`;
const fmtDate = (value: string | number, locale: string) => new Date(value).toLocaleString(locale, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const errorText = (error: unknown) => error instanceof Error ? error.message : String(error);
const searchText = (value: string) => value.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLocaleLowerCase("es").trim();
const meetingStatus = (meeting: Meeting, t: Translate) => meeting.endedAt
  ? t("Finalizada", "Ended") : meeting.captureStartedMs != null ? t("Pausada", "Paused") : t("En preparación", "In preparation");
const sourceLines = (start: number, end: number, t: Translate) => start === end
  ? t(`línea ${start}`, `line ${start}`) : t(`líneas ${start}–${end}`, `lines ${start}–${end}`);
const sourceKey = (source: Source) => source.kind === "transcript" && source.meetingId ? `${source.meetingId}:${source.id}` : source.id;
function displaySpeaker(speaker: string | undefined, t: Translate) {
  if (speaker === "Tú") return t("Tú", "You");
  if (speaker === "Audio remoto") return t("Audio remoto", "Remote audio");
  return speaker;
}

function gapLabel(reason: string, t: Translate) {
  switch (reason) {
    case "Captura en pausa": return t(reason, "Capture paused");
    case "Sin señal del dispositivo": return t(reason, "No signal from device");
    case "Transcripción local interrumpida": return t(reason, "Local transcription interrupted");
    case "Interrupción al cambiar la fuente de audio": return t(reason, "Interrupted while switching audio sources");
    case "Interrupción al recuperar el audio remoto": return t(reason, "Interrupted while reconnecting remote audio");
    case "Cierre inesperado desde el último punto de captura registrado": return t(reason, "Unexpected shutdown after the last capture checkpoint");
    default: return reason;
  }
}

function sourceLabel(source: Source, t: Translate) {
  switch (source.kind) {
    case "transcript": {
      const timeAndSpeaker = `${fmt(source.startMs)} · ${displaySpeaker(source.speaker, t) ?? t("Transcripción", "Transcript")}`;
      return source.meetingTitle ? `${source.meetingTitle} · ${timeAndSpeaker}` : timeAndSpeaker;
    }
    case "pdf": return `${source.documentName} · p. ${source.page}`;
    case "screenshot": return t(`Captura · ${fmt(source.startMs)}`, `Screenshot · ${fmt(source.startMs)}`);
    case "obsidian": return `${source.title} · ${source.heading ?? (source.block ? `^${source.block}` : sourceLines(source.startLine, source.endLine, t))}`;
    case "git": return `${source.label ?? source.title}:${source.path} · ${sourceLines(source.startLine, source.endLine, t)}${source.dirty ? t(" · Cambios locales", " · Local changes") : ""}`;
  }
}
interface CitationPreview { data: ResolvedCitation; citationId: string; meetingId: string; kind: LocalSourceKind; feedback?: { text: string; error: boolean } }
const normalWindowMinimum = new LogicalSize(760, 580);
const overlayWindowMinimum = new LogicalSize(510, 60);
const overlayPanelMinimumHeight = 365;
const minOverlayOpacity = 32;
const defaultOverlayOpacity = 82;
const replyPrompt = "Sugiere qué puedo decir en la reunión a partir de esta intervención y la conversación previa.";

const preferencesKey = "whisperbuddy.preferences.v2";
type AudioSources = Pick<CaptureOptions, "micDevice" | "systemDevice" | "systemIsInput" | "processId">;
const macAudio: AudioSources = { micDevice: "default", systemDevice: "default", systemIsInput: false, processId: undefined };
interface Preferences {
  capture?: CaptureOptions;
  provider?: Provider;
  models?: Partial<Record<Provider, string>>;
  responseLength?: ResponseLength;
  server?: string;
  overlayOpacity?: number;
  expandedLibrarySeries?: string[];
}
function readPreferences(): Preferences {
  try {
    const current = localStorage.getItem(preferencesKey);
    if (current !== null) return JSON.parse(current) ?? {};
    const previous = (JSON.parse(localStorage.getItem("whisperbuddy.preferences.v1") ?? "{}") ?? {}) as Preferences;
    const saved = previous.capture;
    if (!saved) return previous;

    // Earlier local pilots left these specific test devices selected in the delivered app.
    const micDevice = saved.micDevice === "Virtual Desktop Mic" ? "default" : saved.micDevice;
    const pilotRemote = saved.systemDevice === "Virtual Desktop Speakers" || saved.systemDevice === "Virtual Desktop Mic";
    const duplicateInput = saved.systemIsInput && saved.systemDevice === saved.micDevice;
    const resetRemote = pilotRemote || duplicateInput;
    return {
      ...previous,
      capture: { ...saved, micDevice, systemDevice: resetRemote ? "default" : saved.systemDevice, systemIsInput: !resetRemote && saved.systemIsInput },
    };
  } catch {
    return {};
  }
}

/** What the user should know before relying on an answer. */
function answerWarnings(answer: Answer, t: Translate) {
  return [
    answer.uncited && t("Sin cita verificable. Contrasta el dato antes de usarlo.", "No verifiable citation. Check the claim before relying on it."),
    answer.truncated && t("El modelo llegó a su límite y la respuesta quedó cortada.", "The model reached its limit and cut the answer short."),
    (answer.localSearchTimedOut || answer.localSearchFailed) && t("Búsqueda local incompleta.", "Local search incomplete."),
  ].filter((warning): warning is string => Boolean(warning));
}

function sentContext({ transcript, pdf, screenshot = 0, obsidian, git }: NonNullable<Answer["contextByKind"]>, t: Translate) {
  const counts = [
    [transcript, t("turno", "turn"), t("turnos", "turns")],
    [pdf, t("página de PDF", "PDF page"), t("páginas de PDF", "PDF pages")],
    [screenshot, t("extracto de captura", "screenshot excerpt"), t("extractos de capturas", "screenshot excerpts")],
    [obsidian, t("extracto de nota", "note excerpt"), t("extractos de notas", "note excerpts")],
    [git, t("extracto de repositorio", "repository excerpt"), t("extractos de repositorios", "repository excerpts")],
  ] as const;
  const groups = counts.filter(([count]) => count > 0)
    .map(([count, singular, plural]) => `${count} ${count === 1 ? singular : plural}`);
  return groups.length ? `${t("Contexto enviado", "Context sent")} · ${groups.join(" · ")}` : t("Sin extractos enviados", "No excerpts sent");
}

interface Suggestion {
  id: string;
  question: string;
  automatic: boolean;
  reply?: boolean;
  text: string;
  answer?: Answer;
  createdAt?: string;
  error?: string;
  pending: boolean;
  arrived?: boolean;
  retryContext?: { question: string; focusSegmentId?: string; focusedQuestion?: boolean; previousReplyId?: string; retryOf?: string };
}

function focusSuggestion(id: string) {
  requestAnimationFrame(() => {
    const suggestion = document.getElementById(`suggestion-${id}`);
    suggestion?.focus({ preventScroll: true });
    suggestion?.scrollIntoView({ block: "nearest" });
  });
}

function closeDisclosure(disclosure: HTMLDetailsElement | null) {
  if (!disclosure) return;
  disclosure.open = false;
  disclosure.querySelector("summary")?.focus({ preventScroll: true });
}

function dismissDisclosure(event: ReactKeyboardEvent<HTMLDetailsElement>) {
  if (event.key !== "Escape" || !event.currentTarget.open) return;
  event.preventDefault();
  event.stopPropagation();
  closeDisclosure(event.currentTarget);
}

function SettingsSection({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return <section className="settings-section" aria-labelledby={id}>
    <h3 id={id}>{title}</h3><div className="form-grid">{children}</div>
  </section>;
}

function ReviewForm({ segment, all, onSave, close }: { segment: Segment; all: Segment[]; onSave: (review: Review) => Promise<void>; close: () => void }) {
  const { t } = useI18n();
  const statuses = statusLabels(t);
  const [review, setReview] = useState<Review>(segment);
  const [replacementQuery, setReplacementQuery] = useState("");
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [failure, setFailure] = useState("");
  const [saving, setSaving] = useState(false);
  const pending = useRef(false);
  const edit = useRef<HTMLTextAreaElement>(null);
  const keepEditing = useRef<HTMLButtonElement>(null);
  const changed = review.text !== segment.text || review.status !== segment.status ||
    (review.speaker ?? "") !== (segment.speaker ?? "") || (review.summary ?? "") !== (segment.summary ?? "") ||
    (review.owner ?? "") !== (segment.owner ?? "") || (review.due ?? "") !== (segment.due ?? "") ||
    (review.supersedesId ?? "") !== (segment.supersedesId ?? "");
  const replacement = all.find((item) => item.id === review.supersedesId);
  const replacementAllowed = review.status === "agreed" || review.status === "requirement" || review.status === "superseded";
  const canSave = Boolean(review.text.trim()) && (!review.supersedesId || replacementAllowed);
  const replaced = new Set(all.map(({ supersedesId }) => supersedesId));
  const earlier = all.filter((item) => item.startMs < segment.startMs &&
    (item.status === "agreed" || item.status === "requirement" || item.status === "superseded") && !replaced.has(item.id)).reverse();
  const filter = searchText(replacementQuery);
  const choices = earlier.filter((item) => !filter || searchText(`${fmt(item.startMs)} ${item.speaker ?? ""} ${item.text}`).includes(filter));
  const field = (key: keyof Review, value: string) => setReview((previous) => ({ ...previous, [key]: value || undefined }));
  const speaker = !segment.reviewed && review.speaker === segment.speaker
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

  return <Modal title={t(`Revisar intervención · ${fmt(segment.startMs)}`, `Review turn · ${fmt(segment.startMs)}`)} className="review-modal" close={dismiss} closeDisabled={saving}>
    <form className="review-form" onSubmit={(event) => {
      event.preventDefault();
      if (pending.current || confirmDiscard || !canSave) return;
      pending.current = true;
      setSaving(true);
      setFailure("");
      void onSave({ text: review.text, speaker: review.speaker, status: review.status, summary: review.summary, owner: review.owner, due: review.due, supersedesId: review.supersedesId }).then(close, (error) => {
        setFailure(errorText(error));
        pending.current = false;
        setSaving(false);
      });
    }}>
      <div className="review-body">
        <fieldset className="form-grid review-fields" disabled={saving}>
          <label className="wide">{t("Texto", "Text")}<textarea ref={edit} data-dialog-focus required rows={4} value={review.text} onChange={(event) => setReview({ ...review, text: event.target.value })} /></label>
          <label className="wide">{t("Hablante", "Speaker")}<input value={speaker ?? ""} onChange={(event) => field("speaker", event.target.value)} /></label>
          <details className="wide review-original review-details">
            <summary>{t("Detalles del acta", "Minutes details")} <span>{statuses[review.status]}</span></summary>
            <div className="form-grid review-extra">
              <label className="wide">{t("Clasificación", "Classification")}<select value={review.status} onChange={(event) => field("status", event.target.value)}>{Object.entries(statuses).map(([key, value]) => <option value={key} key={key}>{value}</option>)}</select></label>
              <label className="wide">{t("Resumen para el acta", "Summary for the minutes")}<textarea rows={2} value={review.summary ?? ""} onChange={(event) => field("summary", event.target.value)} /></label>
              <label>{t("Responsable", "Owner")}<input value={review.owner ?? ""} onChange={(event) => field("owner", event.target.value)} /></label>
              <label>{t("Fecha acordada", "Agreed date")}<input type="date" value={review.due ?? ""} onChange={(event) => field("due", event.target.value)} /></label>
              {(replacement || replacementAllowed) && <div className="wide review-replacement">
                <strong>{t("Sustituye a", "Supersedes")}</strong>
                {replacement && <div className="review-target">
                  <small>{fmt(replacement.startMs)}{replacement.speaker && ` · ${replacement.reviewed ? replacement.speaker : displaySpeaker(replacement.speaker, t)}`}</small>
                  <p>{replacement.text}</p>
                  {!segment.supersedesId && <button type="button" onClick={() => field("supersedesId", "")}>{t("Quitar vínculo", "Remove link")}</button>}
                </div>}
                {!segment.supersedesId && replacementAllowed && (earlier.length ? <details className="review-target-picker">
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
          <button type="submit" className="primary" disabled={saving || !canSave}>{saving ? t("Guardando revisión…", "Saving review…") : t("Guardar revisión", "Save review")}</button>
        </>}
      </footer>
    </form>
  </Modal>;
}

export function Workspace() {
  const { locale, preference, setPreference, t } = useI18n();
  const statuses = statusLabels(t);
  const responseLengths = responseLengthLabels(t);
  const exportLabels = deliveryLabels(t);
  const [preferences] = useState(readPreferences);
  const [meetings, setMeetings] = useState<Meeting[]>([]);
  const [libraryState, setLibraryState] = useState<"loading" | "ready" | "error">("loading");
  const [record, setRecord] = useState<MeetingRecord>();
  const [modal, setModal] = useState<"new" | "settings" | "exports" | "calendar" | "publish" | "local-sources" | "delete" | "summary">();
  const [deleteTarget, setDeleteTarget] = useState<Meeting>();
  const [setup, setSetup] = useState<SessionDraft>();
  const [setupStep, setSetupStep] = useState<1 | 2>(1);
  const setupBaseline = useRef<string>();
  const [setupExit, setSetupExit] = useState<{ meeting?: Meeting }>();
  const [calendarFromSetup, setCalendarFromSetup] = useState(false);
  const [libraryQuery, setLibraryQuery] = useState("");
  const [expandedLibrarySeries, setExpandedLibrarySeries] = useState<string[]>(() =>
    Array.isArray(preferences.expandedLibrarySeries) ? preferences.expandedLibrarySeries : []);
  const [foldedLibraryResults, setFoldedLibraryResults] = useState<string[]>([]);
  const librarySearch = useRef<HTMLInputElement>(null);
  const [panel, setPanel] = useState<LivePanel>("split");
  const [compact, setCompact] = useState(false);
  const [overlayPinned, setOverlayPinned] = useState(true);
  const [showExcerpt, setShowExcerpt] = useState(true);
  const [overlayOpacity, setOverlayOpacity] = useState(() => Math.max(minOverlayOpacity, Math.min(100, preferences.overlayOpacity ?? defaultOverlayOpacity)));
  const [windowPrivacy, setWindowPrivacy] = useState<boolean>();
  const [privacyUpdating, setPrivacyUpdating] = useState(false);
  const [privacyError, setPrivacyError] = useState<{ action: "read" | "write"; message: string }>();
  const [chatActivity, setChatActivity] = useState(false);
  const [selectedEvent, setSelectedEvent] = useState<CalendarEvent>();
  const [capture, setCapture] = useState<CaptureOptions>(() => ({ ...defaultCapture, ...preferences.capture, processId: undefined, retainAudio: false }));
  const [sourceDraft, setSourceDraft] = useState<AudioSources>();
  const [active, setActive] = useState<string>();
  const [globalShortcut, setGlobalShortcut] = useState(false);
  const [screenshotShortcut, setScreenshotShortcut] = useState(false);
  const [liveTracks] = useState(createLiveTracks);
  const [devices, setDevices] = useState<{ inputs: Device[]; outputs: Device[] }>({ inputs: [], outputs: [] });
  const [processes, setProcesses] = useState<{ pid: number; name: string }[]>([]);
  const [readyModels, setReadyModels] = useState<string[]>([]);
  const [download, setDownload] = useState<Download>();
  const downloadRequest = useRef<Download>();
  const [defaultProvider, setDefaultProvider] = useState<Provider>(preferences.provider ?? "ollama");
  const [modelProvider, setModelProvider] = useState<ConfigurableProvider>("ollama");
  const [modelNames, setModelNames] = useState<Partial<Record<Provider, string>>>(preferences.models ?? {});
  const [meetingOptions, setMeetingOptions] = useState(defaultMeetingOptions);
  const [savingOptions, setSavingOptions] = useState(false);
  const optionsWrite = useRef<string>();
  const [failedAudioGrant, setFailedAudioGrant] = useState<boolean>();
  const [responseModelDraft, setResponseModelDraft] = useState<string>();
  const [providerFailure, setProviderFailure] = useState("");
  const [providerKeyReady, setProviderKeyReady] = useState(false);
  const [providerCheckAttempt, setProviderCheckAttempt] = useState(0);
  const providerCheckRevision = useRef(0);
  const responseProviderSelect = useRef<HTMLSelectElement>(null);
  const [responseLength, setResponseLength] = useState<ResponseLength>(() => {
    const saved = preferences.responseLength;
    return saved === "brief" || saved === "detailed" ? saved : "standard";
  });
  const [muted, setMuted] = useState(false);
  const [question, setQuestion] = useState("");
  const [drafts, setDrafts] = useState<Suggestion[]>([]);
  const [captions, setCaptions] = useState<Record<string, Caption>>({});
  const [query, setQuery] = useState("");
  const [search, setSearch] = useState<{ query: string; sources: Source[]; issue?: "partial_timeout" | "index_unavailable"; error?: boolean }>();
  const [searchAttempt, setSearchAttempt] = useState(0);
  const [sourceRevision, setSourceRevision] = useState(0);
  const [focus, setFocus] = useState<{ id: string }>();
  const [citationReturn, setCitationReturn] = useState<{ suggestionId: string; query: string; panel: LivePanel; bottom: boolean }>();
  const [historyAssistant, setHistoryAssistant] = useState(false);
  const [review, setReview] = useState<Segment>();
  const [preview, setPreview] = useState<{ title: string; text?: string; image?: string; pending?: boolean; observedAt?: number; attachment?: Screenshot; citation?: CitationPreview }>();
  const [screenshot, setScreenshot] = useState<Screenshot | null>();
  const [profilePdfRemoval, setProfilePdfRemoval] = useState<{ id: string; name: string }>();
  const [exports, setExports] = useState<ExportSnapshot>();
  const [savedExportPath, setSavedExportPath] = useState<string>();
  const [exportTab, setExportTab] = useState<keyof Exports>("transcript");
  const [exportRaw, setExportRaw] = useState(false);
  const [exportExcerpt, setExportExcerpt] = useState<{ segment: Segment; returnTo: string }>();
  const [deliveryFeedback, setDeliveryFeedback] = useState<Feedback>();
  const exportsTrigger = useRef<HTMLButtonElement | null>(null);
  const summaryTrigger = useRef<HTMLButtonElement>(null);
  const calendarTrigger = useRef<HTMLButtonElement | null>(null);
  const [secretValues, setSecretValues] = useState({ gemini: "", self_hosted: "" });
  const [geminiAccess, setGeminiAccess] = useState<GeminiAccess>();
  const [localGemini, setLocalGemini] = useState<LocalGeminiStatus>();
  const [configuringLocalGemini, setConfiguringLocalGemini] = useState(false);
  const [selfHostedConfigured, setSelfHostedConfigured] = useState(false);
  const [server, setServer] = useState(preferences.server ?? "http://127.0.0.1:8790");
  const [published, setPublished] = useState("");
  const [busy, setBusy] = useState("");
  const [failure, setFailure] = useState("");
  const [notice, setNotice] = useState("");
  const [bottom, setBottom] = useState(true);
  const feed = useRef<HTMLDivElement>(null);
  const transcriptSearch = useRef<HTMLInputElement>(null);
  const assistantQuestion = useRef<HTMLInputElement>(null);
  const expandedInput = useRef<"transcript" | "assistant">();
  const liveShell = useRef<HTMLElement>(null);
  const workspaceBanner = useRef<HTMLDivElement>(null);
  const previousWindow = useRef<{ size: LogicalSize; position: LogicalPosition }>();
  const floatingSize = useRef<{ meetingId: string; width: number; height: number; panelOpen: boolean; applied?: LogicalSize }>();
  const previousPanel = useRef<LivePanel>("split");
  const appliedWindow = useRef(false);
  const focusOnExpand = useRef(false);
  const windowOperations = useRef(Promise.resolve());
  const latestWindowChange = useRef(0);
  const shortcutActions = useRef<((event: KeyboardEvent) => void)>();
  const answerLatest = useRef<(meetingId: string, confirmed: Segment[]) => void>();
  const captureForMeeting = useRef<(meetingId: string) => void>();
  const pickingScreen = useRef(false);
  const activeMeeting = useRef<string>();
  const currentId = useRef("");
  const currentAuto = useRef(false);
  const request = useRef<{ id: string; automatic: boolean }>();
  const askRef = useRef<(text: string, automatic: boolean, focusSegmentId?: string) => void>(() => {});
  const loadingTurns = useRef<{ meetingId: string; confirmed: Map<string, Segment> }>();
  const finishTimer = useRef<ReturnType<typeof setTimeout>>();
  const [confirmFinish, setConfirmFinish] = useState(false);
  const automaton = useRef<AutoAnswer>();
  if (!automaton.current) automaton.current = new AutoAnswer((text, segmentId) => askRef.current(text, true, segmentId), () => {
    if (request.current?.automatic) {
      const id = request.current.id;
      request.current = undefined;
      void commands.cancel(id).catch(() => {});
      setDrafts((previous) => previous.filter((draft) => draft.id !== id));
    }
  });

  const selected = record?.meeting.id;
  const provider = selected ? meetingOptions.provider ?? "ollama" : defaultProvider;
  const responseModel = selected ? meetingOptions.responseModel : modelNames[provider];
  const editingMeetingModel = Boolean(selected && modelProvider === provider);
  const settingsModel = editingMeetingModel ? responseModel : modelNames[modelProvider];
  const audioConsent = Boolean(selected && meetingOptions.audioConsent && failedAudioGrant === undefined);
  const auto = Boolean(selected && !record?.meeting.endedAt && meetingOptions.autoAnswer);
  const { sources: localSources, listError: localSourceError } = useMeetingLocalSources(selected, sourceRevision, modal === "local-sources");
  const localSourceCount = localSources && !localSourceError ? countLocalSources(localSources) : undefined;
  const attachmentCount = record && localSourceCount !== undefined && screenshot !== undefined
    ? record.documents.length + localSourceCount + Number(Boolean(screenshot))
    : undefined;
  const searchQuery = query.trim();
  activeMeeting.current = active;
  const language = record?.meeting.language ?? "auto";
  const captureModel = captureModelFor(selected ? meetingOptions.captureModel ?? "" : capture.model, language);
  const sourceSelection = active && active === selected ? sourceDraft ?? capture : capture;
  const defaultInput = devices.inputs.find((device) => device.is_default);
  const defaultOutput = devices.outputs.find((device) => device.is_default);
  const selectedMic = (sourceSelection.micDevice === "default" ? defaultInput?.id : sourceSelection.micDevice) ?? "default";
  const invalidRemote = sourceSelection.systemIsInput && (!sourceSelection.systemDevice || sourceSelection.systemDevice === selectedMic);
  const reconnectSource = useSyncExternalStore(liveTracks.subscribe, liveTracks.hasMissingSignal);
  currentAuto.current = auto && !muted && !savingOptions && (provider !== "gemini_live" || audioConsent) && Boolean(selected && selected === active);
  const report = useCallback((error: unknown) => setFailure(errorText(error)), []);
  const requestLatestReply = useCallback((meetingId: string) => {
    if (meetingId !== activeMeeting.current) return;
    void commands.meeting(meetingId).then(({ segments }) => answerLatest.current?.(meetingId, segments)).catch(report);
  }, [report]);
  const load = useCallback(async (id: string) => {
    const loading = { meetingId: id, confirmed: new Map<string, Segment>() };
    loadingTurns.current = loading;
    try {
      const next = await commands.meeting(id);
      if (currentId.current !== id || loadingTurns.current !== loading) return;
      for (const turn of loading.confirmed.values()) next.segments = applyConfirmedTurn(next.segments, turn);
      setRecord(next);
      setCaptions((previous) => {
        const keys = Object.keys(previous);
        if (!keys.length) return previous;
        const ids = new Set(next.segments.map((turn) => turn.id));
        const matched = keys.filter((key) => ids.has(key));
        if (!matched.length) return previous;
        const remaining = { ...previous };
        for (const key of matched) delete remaining[key];
        return remaining;
      });
    } finally {
      if (loadingTurns.current === loading) loadingTurns.current = undefined;
    }
  }, []);
  const list = useCallback(async () => {
    try {
      setMeetings(await commands.list());
      setLibraryState("ready");
    } catch (error) {
      setLibraryState("error");
      throw error;
    }
  }, []);
  const updateModels = useCallback(async () => {
    const entries = await commands.models();
    setReadyModels(Object.entries(captureModels).filter(([, model]) => entries.find((entry) => entry.engine === model.engine)?.models.some((item) => item.definition.model_id === model.id && item.is_downloaded)).map(([name]) => name));
  }, []);


  useEffect(() => {
    try {
      // A process ID and consent to retain audio are specific to this session.
      const savedCapture = { ...capture, processId: undefined, retainAudio: false };
      localStorage.setItem(preferencesKey, JSON.stringify({ capture: savedCapture, provider: defaultProvider, models: modelNames, responseLength, server, overlayOpacity, expandedLibrarySeries }));
    } catch {
      // Preferences remain available during this run if the storage is unavailable.
    }
  }, [capture, defaultProvider, modelNames, responseLength, server, overlayOpacity, expandedLibrarySeries]);

  useEffect(() => {
    setProviderFailure("");
    setProviderKeyReady(false);
    if (!selected || active !== selected) return;
    const revision = ++providerCheckRevision.current;
    const current = () => providerCheckRevision.current === revision && currentId.current === selected;
    void commands.prepareProvider(provider, responseModel).then(() => {
      if (current() && (provider === "gemini_flash" || provider === "gemini_live")) setProviderKeyReady(true);
    }).catch((error) => {
      if (current()) setProviderFailure(errorText(error));
    });
    return () => { providerCheckRevision.current++; };
  }, [active, selected, provider, responseModel, providerCheckAttempt]);

  useEffect(() => {
    if (windowPrivacy !== undefined) return;
    let current = true;
    setPrivacyError(undefined);
    void commands.windowPrivacy().then((enabled) => {
      if (current) setWindowPrivacy(enabled);
    }).catch((error) => {
      if (current) setPrivacyError({ action: "read", message: errorText(error) });
    });
    return () => { current = false; };
  }, [modal, windowPrivacy]);

  useEffect(() => setSourceDraft(undefined), [active]);

  useEffect(() => {
    void list().catch(report);
    void updateModels().catch(report);
    void commands.devices().then(setDevices).catch(report);
    const unlisten = [
      on<CaptureStatus>("wb-capture", (status) => {
        if (status.meetingId !== currentId.current) return;
        const interrupted = status.transcription?.state === "failed"
          && liveTracks.get(status.channel)?.transcription?.state !== "failed";
        liveTracks.update(status);
        if (interrupted) setCaptions((previous) => Object.fromEntries(
          Object.entries(previous).filter(([, caption]) => caption.channel !== status.channel)));
      }),
      on<{ meetingId: string }>("wb-gap", ({ meetingId }) => { if (meetingId === currentId.current) void load(meetingId).catch(report); }),
      on<CaptionEvent>("wb-caption", ({ meetingId, segment, isFinal, confirmed }) => {
        if (meetingId !== currentId.current) return;
        const updateCaption = () => setCaptions((previous) => {
          if (!isFinal) return { ...previous, [segment.id]: segment };
          if (!Object.prototype.hasOwnProperty.call(previous, segment.id)) return previous;
          const next = { ...previous };
          delete next[segment.id];
          return next;
        });
        if (confirmed) {
          const loading = loadingTurns.current;
          if (loading?.meetingId === meetingId) {
            const previous = loading.confirmed.get(confirmed.id);
            const [current] = applyConfirmedTurn(previous ? [previous] : [], confirmed);
            loading.confirmed.set(confirmed.id, current);
          }
          setRecord((previous) => {
            if (previous?.meeting.id !== meetingId) return previous;
            const segments = applyConfirmedTurn(previous.segments, confirmed);
            return segments === previous.segments ? previous : { ...previous, segments };
          });
          updateCaption();
        } else if (isFinal && segment.text.trim()) {
          // A legacy event has no committed row. Keep its provisional text while reconciling.
          void load(meetingId).catch(report);
        } else {
          updateCaption();
        }
        if (currentAuto.current && segment.text.trim()) automaton.current?.feed(segment, isFinal);
      }),
      on<{ meetingId: string; message: string }>("wb-capture-error", ({ meetingId, message }) => { if (meetingId === currentId.current) report(message); }),
      on<{ meetingId: string }>("wb-answer-latest", ({ meetingId }) => {
        requestLatestReply(meetingId);
      }),
      on<{ meetingId: string }>("wb-screenshot-shortcut", ({ meetingId }) => {
        captureForMeeting.current?.(meetingId);
      }),
      on<{ requestId: string; text: string }>("wb-answer", ({ requestId, text }) => setDrafts((previous) => previous.map((draft) => draft.id === requestId && draft.pending && !draft.automatic ? { ...draft, text } : draft))),
      on<Download>("model_download_progress", (event) => {
        const pending = downloadRequest.current;
        const alreadyCancelling = pending?.status === "cancelling" && pending.engine === event.engine && pending.model_id === event.model_id;
        const current = alreadyCancelling && event.status === "downloading" ? { ...event, status: "cancelling" } : event;
        downloadRequest.current = current;
        setDownload(current);
        if (["complete", "cancelled", "error"].includes(event.status)) void updateModels().catch(report);
      }),
    ];
    for (const listener of unlisten) void listener.catch(report);
    return () => {
      for (const listener of unlisten) void listener.then((dispose) => dispose(), () => {});
      automaton.current?.reset();
    };
  }, [list, liveTracks, load, report, requestLatestReply, updateModels]);

  useEffect(() => {
    if (!selected || !searchQuery) { setSearch(undefined); return; }
    let current = true;
    const timer = setTimeout(() => {
      void commands.search(selected, searchQuery).then(({ sources, issue }) => {
        if (current) setSearch({ query: searchQuery, sources, issue });
      }).catch(() => {
        if (current) setSearch({ query: searchQuery, sources: [], error: true });
      });
    }, 180);
    return () => { current = false; clearTimeout(timer); };
  }, [selected, searchQuery, record?.segments.length, sourceRevision, searchAttempt]);

  useEffect(() => {
    if (bottom && feed.current && !query) feed.current.scrollTop = feed.current.scrollHeight;
  }, [bottom, query, record?.segments.length, captions]);

  useEffect(() => {
    if (!focus) return;
    const turn = document.getElementById(`segment-${focus.id}`);
    turn?.scrollIntoView({ block: "center" });
    turn?.focus({ preventScroll: true });
  }, [focus]);

  useEffect(() => {
    if (!currentAuto.current) automaton.current?.reset();
  }, [selected, active, auto, muted]);

  useEffect(() => {
    if (!compact || panel === "assistant" || panel === "split") setChatActivity(false);
  }, [compact, panel, drafts]);

  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => shortcutActions.current?.(event);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active]);

  const focusExpandedInput = useCallback(() => {
    const target = expandedInput.current;
    if (!target) return;
    expandedInput.current = undefined;
    const input = target === "transcript" ? transcriptSearch : assistantQuestion;
    requestAnimationFrame(() => input.current?.focus({ preventScroll: true }));
  }, []);

  useEffect(() => {
    if (!isTauri()) {
      if (!compact) focusExpandedInput();
      return;
    }
    const compactMeeting = compact ? active : undefined;
    const window = getCurrentWindow();
    function syncWindow() {
      const change = ++latestWindowChange.current;
      windowOperations.current = windowOperations.current.catch(() => {}).then(async () => {
        if (change !== latestWindowChange.current) return;
        if (!compactMeeting && !appliedWindow.current) {
          focusOnExpand.current = false;
          focusExpandedInput();
          return;
        }
        if (!compactMeeting) {
          const saved = floatingSize.current;
          if (saved && saved.meetingId === active) {
            const [size, scale] = await Promise.all([window.innerSize(), window.scaleFactor()]);
            const logical = size.toLogical(scale);
            if (!saved.applied || Math.abs(logical.width - saved.applied.width) > 1) saved.width = logical.width;
            if (saved.panelOpen && logical.height >= overlayPanelMinimumHeight &&
              (!saved.applied || Math.abs(logical.height - saved.applied.height) > 1)) saved.height = logical.height;
          }
          if (change !== latestWindowChange.current) return;
          await window.setAlwaysOnTop(false);
          const focus = focusOnExpand.current;
          focusOnExpand.current = false;
          await commands.overlayMode(false, focus);
          await window.setDecorations(true);
          await window.setShadow(true);
          const previous = previousWindow.current;
          if (previous) await window.setSize(previous.size);
          await window.setMinSize(normalWindowMinimum);
          if (previous) await window.setPosition(previous.position);
          previousWindow.current = undefined;
          appliedWindow.current = false;
          focusExpandedInput();
          return;
        }
        try {
          const entering = !appliedWindow.current;
          if (entering) {
            const [size, position, scale] = await Promise.all([
              window.innerSize(), window.outerPosition(), window.scaleFactor(),
            ]);
            // Physical coordinates would be interpreted using the scale of the
            // display where the user leaves the floating window.
            previousWindow.current = { size: size.toLogical(scale), position: position.toLogical(scale) };
            appliedWindow.current = true;
            await window.setMinSize(overlayWindowMinimum);
            await window.setDecorations(false);
            await window.setShadow(false);
            await commands.overlayMode(true);
          }
          const [scale, physicalSize, monitor, position] = await Promise.all([
            window.scaleFactor(), window.innerSize(), currentMonitor(), window.outerPosition(),
          ]);
          if (change !== latestWindowChange.current) return;
          const size = physicalSize.toLogical(scale);
          if (!floatingSize.current || floatingSize.current.meetingId !== compactMeeting) {
            floatingSize.current = { meetingId: compactMeeting, width: 690, height: 400, panelOpen: false };
          }
          const saved = floatingSize.current;
          // Read the user's resize before applying a panel change. Ignore the size we set ourselves.
          if (!entering) {
            if (!saved.applied || Math.abs(size.width - saved.applied.width) > 1) saved.width = size.width;
            if (saved.panelOpen && size.height >= overlayPanelMinimumHeight &&
              (!saved.applied || Math.abs(size.height - saved.applied.height) > 1)) saved.height = size.height;
          }
          const workSize = monitor?.workArea.size.toLogical(monitor.scaleFactor);
          const availableWidth = workSize?.width ?? saved.width;
          const availableHeight = workSize?.height ?? Math.max(saved.height, 455);
          const width = Math.min(availableWidth, Math.max(overlayWindowMinimum.width, saved.width));
          const panelOpen = panel !== "none" || Boolean(modal || review || preview);
          const shellHeight = Math.ceil(liveShell.current?.getBoundingClientRect().height ?? 103);
          const bannerHeight = workspaceBanner.current ? workspaceBanner.current.offsetHeight + 6 : 0;
          const height = panelOpen
            ? Math.min(availableHeight, Math.max(overlayPanelMinimumHeight, saved.height))
            : Math.min(availableHeight, Math.max(60, shellHeight + bannerHeight + 14));
          if (Math.abs(size.width - width) > 1 || Math.abs(size.height - height) > 1) {
            await window.setSize(new LogicalSize(width, height));
            saved.applied = new LogicalSize(width, height);
            saved.panelOpen = panelOpen;
            if (change !== latestWindowChange.current) return;
            if (monitor && workSize) {
              const origin = monitor.workArea.position.toLogical(monitor.scaleFactor);
              const location = position.toLogical(scale);
              const x = Math.max(origin.x, Math.min(location.x, origin.x + workSize.width - width));
              const y = Math.max(origin.y, Math.min(location.y, origin.y + workSize.height - height));
              await window.setPosition(new LogicalPosition(x, y));
            }
          }
          saved.applied = new LogicalSize(width, height);
          saved.panelOpen = panelOpen;
          if (change !== latestWindowChange.current) return;
          await window.setAlwaysOnTop(overlayPinned);
        } catch (error) {
          if (change === latestWindowChange.current) {
            setCompact(false);
            setPanel(previousPanel.current);
          }
          throw error;
        }
      }).catch(report);
    }
    syncWindow();
    if (!compactMeeting || !liveShell.current || panel !== "none") return;
    const observer = new ResizeObserver(syncWindow);
    observer.observe(liveShell.current);
    if (workspaceBanner.current) observer.observe(workspaceBanner.current);
    return () => observer.disconnect();
  }, [active, compact, overlayPinned, panel, showExcerpt, modal, review, preview, failure, notice, providerFailure, busy, focusExpandedInput, report]);

  async function run(label: string, action: () => Promise<void>, onError = report) {
    setFailure(""); setNotice(""); setBusy(label);
    try { await action(); } catch (error) { onError(error); } finally { setBusy(""); }
  }

  function runDelivery(label: string, action: () => Promise<void>) {
    setDeliveryFeedback(undefined);
    return run(label, action, (error) => setDeliveryFeedback({ text: errorText(error), error: true }));
  }

  async function choose(meeting: Meeting) {
    if (request.current) void commands.cancel(request.current.id).catch(() => {});
    request.current = undefined;
    currentId.current = meeting.id;
    setCaptions({}); setDrafts([]); liveTracks.reset(); setFocus(undefined); setQuery(""); setBottom(true);
    setCitationReturn(undefined); setHistoryAssistant(false);
    // What was chosen while preparing the meeting applies again when it is reopened.
    setMeetingOptions({ ...defaultMeetingOptions, ...meeting.options });
    setMuted(false); setFailedAudioGrant(undefined); setResponseModelDraft(undefined);
    setConfirmFinish(false); setScreenshot(undefined); setPreview(undefined); setPanel("split"); setCompact(false);
    setOverlayPinned(true); setShowExcerpt(true); setChatActivity(false);
    setRecord({ meeting, segments: [], gaps: [], documents: [] });
    await load(meeting.id);
    await Promise.all([
      commands.screenshot(meeting.id).then((attached) => {
        if (currentId.current === meeting.id) setScreenshot(attached);
      }),
      commands.answers(meeting.id).then((answers) => {
        if (currentId.current !== meeting.id) return;
        setDrafts((current) => {
          const liveIds = new Set(current.map(({ id }) => id));
          const saved = answers.filter(({ id, answer }) => !liveIds.has(id) && answer.automaticOutcome !== "ignored").map((entry) => ({
            id: entry.id, question: entry.question, automatic: entry.automatic,
            reply: Boolean(entry.focusSegmentId), createdAt: entry.createdAt,
            text: entry.answer.automaticOutcome === "unanswered" ? "" : entry.answer.text,
            answer: entry.answer, pending: false,
            retryContext: entry.answer.automaticOutcome === "unanswered"
              ? { question: entry.question, focusSegmentId: entry.focusSegmentId ?? undefined, focusedQuestion: Boolean(entry.focusSegmentId) }
              : undefined,
          }));
          return [...current, ...saved];
        });
      }).catch((error) => {
        if (currentId.current === meeting.id) report(error);
      }),
    ]);
  }

  function beginSetup(event?: CalendarEvent, values?: Partial<SessionDraft>) {
    const draft: SessionDraft = {
      title: event?.title ?? "", profile: "meeting", language: "auto", brief: "", captureModel: capture.model,
      provider: defaultProvider, model: modelNames[defaultProvider] ?? "", auto: false, retainAudio: false,
      audioConsent: false, pdfPaths: [], localSources: [], ...values,
    };
    setupBaseline.current = JSON.stringify([draft, event]);
    setSetup(draft);
    setSetupExit(undefined);
    setSetupStep(1);
    setSelectedEvent(event);
    setFailure("");
    setModal("new");
  }

  function beginReuse(meeting: Meeting, event?: CalendarEvent) {
    void run(t("Cargando preparación", "Loading setup"), async () => {
      const [previous, sources] = await Promise.all([
        commands.meeting(meeting.id),
        commands.localSources({ meetingId: meeting.id, profile: meeting.profile }),
      ]);
      beginSetup(event, {
        title: event?.title ?? previous.meeting.title, profile: previous.meeting.profile,
        language: previous.meeting.language ?? "auto", brief: previous.meeting.brief ?? "",
        captureModel: previous.meeting.options?.captureModel ?? captureModelFor("", previous.meeting.language ?? "auto"),
        provider: previous.meeting.options?.provider ?? "ollama", model: previous.meeting.options?.responseModel ?? "",
        localSources: sources.filter((source) => source.scope.kind === "meeting" && source.scope.id === meeting.id)
          .map(({ kind, path, allowGemini }) => ({ kind, path, scope: "meeting", allowGemini: false, previouslyAllowedGemini: allowGemini })),
        reuse: {
          meetingId: meeting.id, title: previous.meeting.title, createdAt: previous.meeting.createdAt,
          documents: previous.documents.filter((document) => document.meetingId === meeting.id),
          hasConversation: previous.segments.length > 0, usePreviousContext: false, allowPreviousContextInGemini: false,
        },
      });
    });
  }

  function finishSetupExit(meeting?: Meeting) {
    setSetupExit(undefined);
    setSetup(undefined);
    setSelectedEvent(undefined);
    setFailure("");
    setModal(undefined);
    if (meeting) void run(t("Abriendo reunión", "Opening meeting"), () => choose(meeting));
  }

  function closeSetup(meeting?: Meeting) {
    if (busy) return;
    if (JSON.stringify([setup, selectedEvent]) !== setupBaseline.current) setSetupExit({ meeting });
    else finishSetupExit(meeting);
  }

  function sessionForEvent(event: CalendarEvent) {
    return meetings.find((meeting) => {
      if (meeting.calendarOccurrence && event.occurrenceKey) return meeting.calendarOccurrence === event.occurrenceKey;
      try {
        const previous = JSON.parse(meeting.calendarEvent ?? "null") as CalendarEvent | null;
        return previous?.id === event.id && previous.startMs === event.startMs;
      } catch {
        return false;
      }
    });
  }

  function sessionInCalendarSeries(event: CalendarEvent) {
    return event.seriesKey ? meetings.find(({ calendarSeries }) => calendarSeries === event.seriesKey) : undefined;
  }

  function chooseCalendarEvent(event: CalendarEvent) {
    const existing = sessionForEvent(event);
    if (existing) {
      if (calendarFromSetup) closeSetup(existing);
      else finishSetupExit(existing);
    } else if (calendarFromSetup && setup) {
      const title = !setup.title.trim() || setup.title === selectedEvent?.title ? event.title : setup.title;
      setSelectedEvent(event); setSetup({ ...setup, title }); setModal("new");
    } else {
      const previous = sessionInCalendarSeries(event);
      if (previous) beginReuse(previous, event);
      else beginSetup(event);
    }
  }

  function closeDelete() {
    if (busy) return;
    setDeleteTarget(undefined);
    setModal(undefined);
    setFailure("");
  }

  function deleteMeeting() {
    if (!deleteTarget || busy) return;
    const target = deleteTarget;
    void run(t("Borrando sesión", "Deleting session"), async () => {
      let notice = t(`Se borró «${target.title}».`, `Deleted “${target.title}”.`);
      try {
        await commands.deleteMeeting(target.id);
        setMeetings((previous) => previous.filter(({ id }) => id !== target.id));
      } catch (error) {
        const remaining = await commands.list().catch(() => undefined);
        if (!remaining || remaining.some(({ id }) => id === target.id)) throw error;
        setMeetings(remaining);
        notice = errorText(error);
      }
      setDeleteTarget(undefined);
      setModal(undefined);
      setNotice(notice);
      requestAnimationFrame(() => librarySearch.current?.focus());
    });
  }

  function pickSetupFiles() {
    void run(t("Seleccionando PDF", "Choosing PDF"), async () => {
      const chosen = await open({ title: t("Añadir PDF a la sesión", "Add PDF to this session"), multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
      if (chosen) {
        const paths = typeof chosen === "string" ? [chosen] : chosen;
        setSetup((draft) => draft && { ...draft, pdfPaths: Array.from(new Set([...draft.pdfPaths, ...paths])) });
      }
    });
  }

  function newMeeting() {
    if (!setup || !setup.title.trim()) return;
    const draft = setup;
    void run(t("Creando reunión", "Creating meeting"), async () => {
      // Extract all files first so a failed PDF leaves the setup editable.
      const attachments = await Promise.all(draft.pdfPaths.map(async (path) => {
        const name = path.split(/[\\/]/).pop() ?? t("Documento PDF", "PDF document");
        const pages = await commands.pdf(path);
        if (!pages.some((page) => page.text.trim())) {
          setSetupStep(1);
          throw new Error(t(`El PDF «${name}» no contiene texto que se pueda indexar.`, `The PDF “${name}” has no text to index.`));
        }
        return { name, pages };
      }));
      const created = await commands.create({
        title: draft.title.trim(), profile: draft.profile, language: draft.language, brief: draft.brief.trim() || undefined,
        calendarEvent: selectedEvent ? JSON.stringify(selectedEvent) : undefined,
        options: {
          captureModel: captureModelFor(draft.captureModel, draft.language),
          provider: draft.provider, responseModel: draft.model.trim() || undefined,
          autoAnswer: draft.auto, retainAudio: draft.retainAudio,
          audioConsent: draft.provider === "gemini_live" && draft.audioConsent,
        },
        ...(draft.reuse && {
          sourceMeetingId: draft.reuse.meetingId,
          reuseDocumentIds: draft.reuse.documents.map((document) => document.id),
          usePreviousContext: draft.reuse.usePreviousContext,
          allowPreviousContextInGemini: draft.reuse.allowPreviousContextInGemini,
        }),
      });
      setModal(undefined); setSetup(undefined); setSelectedEvent(undefined);
      await choose(created);
      await list();
      const failed: string[] = [];
      for (const { name, pages } of attachments) {
        try { await commands.addPdf(name, pages, created.id); }
        catch (error) { failed.push(`${name} (${errorText(error)})`); }
      }
      if (attachments.length) await load(created.id);
      for (const { kind, path, allowGemini, scope } of draft.localSources) {
        try {
          await commands.linkLocalSource({ kind, path, allowGemini, ...(scope === "meeting" ? { meetingId: created.id } : { profile: draft.profile }) });
        } catch (error) { failed.push(`${localSourceName(path)} (${errorText(error)})`); }
      }
      if (draft.localSources.length) setSourceRevision((value) => value + 1);
      if (failed.length) throw new Error(`${t("Revisa estas fuentes desde la reunión.", "Review these sources in the meeting.")} ${failed.join(", ")}`);
    });
  }

  function startCapture() {
    if (!selected || optionsWrite.current) return;
    void run(t("Iniciando captura", "Starting capture"), async () => {
      if (!readyModels.includes(captureModel)) {
        throw new Error(t(`Descarga ${captureModels[captureModel].label} para iniciar la captura.`, `Download ${captureModels[captureModel].label} to start capture.`));
      }
      const shortcut = await commands.start(selected, { ...capture, model: captureModel, retainAudio: meetingOptions.retainAudio });
      setGlobalShortcut(shortcut?.globalShortcut ?? false);
      setScreenshotShortcut(shortcut?.screenshotShortcut ?? false);
      const errors = [shortcut?.shortcutError, shortcut?.screenshotShortcutError].filter(Boolean);
      if (errors.length) setNotice(errors.join(" "));
      setActive(selected);
      setPanel("split");
      await load(selected);
    });
  }

  function saveOptions(change: Partial<MeetingOptions>) {
    if (!selected || optionsWrite.current) return;
    const meetingId = selected;
    const next = { ...meetingOptions, ...change };
    const changingProvider = change.provider !== undefined && change.provider !== provider;
    const changingModel = "responseModel" in change;
    if (changingProvider || changingModel) {
      providerCheckRevision.current++;
      setProviderFailure("");
      setProviderKeyReady(false);
    }
    const pending = request.current;
    if (pending && (changingProvider || changingModel || change.audioConsent === false || pending.automatic && change.autoAnswer === false)) {
      request.current = undefined;
      void commands.cancel(pending.id).catch(() => {});
      const reason = changingProvider || changingModel || change.autoAnswer === false
        ? t("Consulta cancelada al cambiar la configuración de asistencia.", "Request canceled after changing assistant settings.")
        : t("Consulta cancelada al retirar el permiso de audio.", "Request canceled after revoking audio permission.");
      setDrafts((items) => items.map((item) => item.id === pending.id ? { ...item, text: "", pending: false, error: reason } : item));
      automaton.current?.settled();
    }
    optionsWrite.current = meetingId;
    setSavingOptions(true);
    setFailure("");
    void commands.setMeetingOptions(meetingId, next).then((saved) => {
      setMeetings((items) => items.map((meeting) => meeting.id === meetingId ? { ...meeting, options: saved } : meeting));
      if (currentId.current !== meetingId) return;
      setMeetingOptions(saved);
      setRecord((entry) => entry?.meeting.id === meetingId ? { ...entry, meeting: { ...entry.meeting, options: saved } } : entry);
      if (change.audioConsent !== undefined || changingProvider) setFailedAudioGrant(undefined);
      if (change.autoAnswer) setMuted(false);
    }).catch((error) => {
      if (currentId.current !== meetingId) return;
      if (changingProvider || changingModel) setProviderCheckAttempt((value) => value + 1);
      if (changingProvider || change.audioConsent === undefined) report(error);
      if (provider === "gemini_live" && change.audioConsent === false || !changingProvider && change.audioConsent === true) {
        setFailedAudioGrant(change.audioConsent);
      }
    }).finally(() => {
      optionsWrite.current = undefined;
      setSavingOptions(false);
      if (currentId.current === meetingId && changingModel) setResponseModelDraft(undefined);
    });
  }

  // Ending a meeting cannot be undone, and its button sits next to Pause.
  function requestFinish() {
    clearTimeout(finishTimer.current);
    if (confirmFinish) {
      setConfirmFinish(false);
      stopCapture(true);
      return;
    }
    setConfirmFinish(true);
    finishTimer.current = setTimeout(() => setConfirmFinish(false), 5000);
  }

  function stopCapture(finish: boolean) {
    if (!selected) return;
    activeMeeting.current = undefined;
    void run(finish ? t("Guardando reunión", "Saving meeting") : t("Pausando", "Pausing"), async () => {
      try {
        if (finish) await commands.end(selected);
        else await commands.pause(selected);
      } finally {
        setActive(undefined); setGlobalShortcut(false); setScreenshotShortcut(false); liveTracks.reset(); setCaptions({}); setCompact(false); setPanel("split");
        await load(selected).catch(report);
      }
      if (finish) await list();
    });
  }

  function showExports(event: MouseEvent<HTMLButtonElement>) {
    if (!selected) return;
    exportsTrigger.current = event.currentTarget;
    void run(t("Preparando archivos", "Preparing files"), async () => {
      setExports(await commands.exports(selected));
      setSavedExportPath(undefined);
      setDeliveryFeedback(undefined);
      setExportTab("transcript"); setExportRaw(false); setModal("exports");
    });
  }

  function navigateExportTabs(event: ReactKeyboardEvent, tab: keyof Exports) {
    const position = exportTabs.indexOf(tab);
    const step = event.key === "ArrowRight" ? 1 : -1;
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const index = event.key === "Home" ? 0 : event.key === "End" ? exportTabs.length - 1
      : (position + step + exportTabs.length) % exportTabs.length;
    const next = exportTabs[index];
    setExportTab(next);
    document.getElementById(`delivery-tab-${next}`)?.focus();
  }

  function captureScreen() {
    if (!selected || busy || modal || review || preview || pickingScreen.current) return;
    const meetingId = selected;
    pickingScreen.current = true;
    void run(t("Seleccionando pantalla", "Choosing screen"), async () => {
      const image = await commands.screenshotPreview();
      if (image && currentId.current === meetingId) {
        setDeliveryFeedback(undefined);
        setPreview({ title: t("Vista previa de la captura", "Screenshot preview"), image, pending: true, observedAt: Date.now() });
      }
    }).finally(() => { pickingScreen.current = false; });
  }

  function showAttachedScreenshot(attached: Screenshot) {
    setDeliveryFeedback(undefined);
    setPreview({ title: attached.startMs == null ? t("Captura adjunta", "Screenshot attached") : t(`Captura · ${fmt(attached.startMs)}`, `Screenshot · ${fmt(attached.startMs)}`), image: attached.preview, attachment: attached });
  }

  function toggleCompact() {
    if (!compact) {
      previousPanel.current = panel;
      setPanel("split");
    } else {
      focusOnExpand.current = true;
      setPanel(previousPanel.current);
    }
    setCompact(!compact);
  }

  function expandForInput(target: "transcript" | "assistant") {
    expandedInput.current = target;
    focusOnExpand.current = true;
    setPanel(panel === "split" ? "split" : target);
    setCompact(false);
  }

  function closeFloatingPanel(target: "transcript" | "assistant") {
    setPanel((current) => toggleLivePanel(current, target, true));
    liveShell.current?.querySelector<HTMLButtonElement>(`button[aria-controls="meeting-${target}"]`)?.focus({ preventScroll: true });
  }

  function moveFloatingWindow(horizontal: number, vertical: number) {
    if (!isTauri()) return;
    const window = getCurrentWindow();
    windowOperations.current = windowOperations.current.catch(() => {}).then(async () => {
      if (!appliedWindow.current) return;
      const [physicalPosition, physicalSize, scale, monitor] = await Promise.all([
        window.outerPosition(), window.innerSize(), window.scaleFactor(), currentMonitor(),
      ]);
      const position = physicalPosition.toLogical(scale);
      const size = physicalSize.toLogical(scale);
      const x = position.x + horizontal * 24;
      const y = position.y + vertical * 24;
      const origin = monitor?.workArea.position.toLogical(monitor.scaleFactor);
      const bounds = monitor?.workArea.size.toLogical(monitor.scaleFactor);
      const clamp = (value: number, start: number, end: number) => Math.max(start, Math.min(value, end));
      await window.setPosition(new LogicalPosition(
        origin && bounds ? clamp(x, origin.x, origin.x + bounds.width - size.width) : x,
        origin && bounds ? clamp(y, origin.y, origin.y + bounds.height - size.height) : y,
      ));
    }).catch(report);
  }

  function openAssistant() {
    if (panel === "none" || panel === "transcript") setPanel(panel === "transcript" && compact ? "split" : "assistant");
  }

  function replyToTurn(turn: Segment) {
    openAssistant();
    submit(turn.text, false, turn.id);
  }

  function submit(text: string, automatic = false, focusSegmentId?: string, retryOf?: Suggestion) {
    if (!text.trim() || !selected || optionsWrite.current || (automatic && request.current && !request.current.automatic)) {
      if (automatic) automaton.current?.settled();
      return false;
    }
    if (provider === "gemini_live" && !audioConsent) {
      if (automatic) automaton.current?.settled();
      else report(t("Autoriza el audio para continuar.", "Allow audio to continue."));
      return false;
    }
    if (request.current) {
      const previous = request.current.id;
      void commands.cancel(previous).catch(() => {});
      setDrafts((items) => items.filter((item) => item.id !== previous));
    }
    const id = crypto.randomUUID();
    const requestQuestion = retryOf?.retryContext?.question ?? (focusSegmentId && !automatic ? replyPrompt : text.trim());
    const retryContext = {
      question: requestQuestion,
      focusSegmentId,
      focusedQuestion: Boolean(focusSegmentId && (automatic || retryOf?.retryContext?.focusedQuestion)),
      previousReplyId: automatic ? undefined : retryOf ? retryOf.retryContext?.previousReplyId : drafts.find((draft) => draft.answer?.proposal)?.id,
      retryOf: retryOf?.answer?.automaticOutcome === "unanswered" ? retryOf.id : retryOf?.retryContext?.retryOf,
    };
    request.current = { id, automatic };
    setDrafts((previous) => [
      { id, question: text.trim(), automatic, reply: Boolean(focusSegmentId), text: "", pending: true, retryContext },
      ...previous.filter((draft) => draft.id !== retryOf?.id || draft.answer?.automaticOutcome === "unanswered"),
    ]);
    if (retryOf) focusSuggestion(id);
    void commands.ask({ requestId: id, meetingId: selected, provider, model: responseModel, question: requestQuestion, audioConsent, focusSegmentId, focusedQuestion: retryContext.focusedQuestion || undefined, automatic: automatic || undefined, previousReplyId: retryContext.previousReplyId, responseLength, retryOf: retryContext.retryOf }).then((answer) => {
      if (request.current?.id === id) {
        const unanswered = answer.automaticOutcome === "unanswered";
        const hasAnswer = answer.text.trim() && (answer.proposal || answer.sources.length);
        if (automatic && (answer.automaticOutcome === "ignored" || (!unanswered && !hasAnswer))) {
          setDrafts((previous) => previous.filter((draft) => draft.id !== id));
          return;
        }
        const arrived = Boolean(!unanswered && answer.text.trim() && !matchMedia("(prefers-reduced-motion: reduce)").matches
          && document.getElementById(`suggestion-${id}`)?.getClientRects().length);
        setDrafts((previous) => previous.map((draft) => draft.id === id
          ? { ...draft, answer, pending: false, arrived, text: unanswered ? "" : answer.text }
          : draft));
        if (automatic) setChatActivity(true);
      }
    }).catch((error) => {
      if (request.current?.id === id) setDrafts((previous) => previous.map((draft) => draft.id === id ? { ...draft, text: "", pending: false, error: errorText(error) } : draft));
    }).finally(() => {
      if (request.current?.id === id) {
        request.current = undefined;
        if (automatic) automaton.current?.settled();
      }
    });
    return true;
  }
  askRef.current = submit;

  function jump(source: Source, suggestionId?: string) {
    if (source.kind === "transcript") {
      if (source.meetingId && source.meetingId !== selected) {
        setPreview({ title: sourceLabel(source, t), text: source.text });
        return;
      }
      if (suggestionId) setCitationReturn({ suggestionId, query: citationReturn?.query ?? query, panel: citationReturn?.panel ?? panel, bottom: citationReturn?.bottom ?? bottom });
      else setCitationReturn(undefined);
      setBottom(false); setQuery(""); setFocus({ id: source.id });
      if (active && (panel === "assistant" || panel === "none")) setPanel(compact ? "transcript" : "split");
    } else if (source.kind === "pdf" && selected && source.documentId && source.page) {
      void run(t("Abriendo cita", "Opening citation"), async () => {
        const page = await commands.page(selected, source.documentId!, source.page!);
        setPreview({ title: sourceLabel(source, t), text: page.text });
      });
    } else if (selected && source.kind === "screenshot") {
      void run(t("Abriendo cita", "Opening citation"), async () => {
        const attached = await commands.screenshot(selected, source.id);
        if (currentId.current !== selected) return;
        if (!attached) throw new Error(t("La captura citada se retiró o fue reemplazada.", "The cited screenshot was removed or replaced."));
        showAttachedScreenshot(attached);
      });
    } else if (selected && (source.kind === "obsidian" || source.kind === "git")) {
      const { id, kind } = source;
      void run(t("Abriendo cita", "Opening citation"), async () => {
        const data = await commands.resolveLocalCitation(selected, id);
        if (currentId.current !== selected) return;
        setPreview({ title: data.title, text: data.text, citation: { data, citationId: id, meetingId: selected, kind } });
      });
    }
  }

  function returnToSuggestion() {
    if (!citationReturn) return;
    const { suggestionId, query, panel, bottom } = citationReturn;
    setCitationReturn(undefined);
    setHistoryAssistant(true);
    setFocus(undefined);
    setQuery(query);
    setBottom(bottom);
    setPanel(panel);
    focusSuggestion(suggestionId);
  }

  async function actOnCitation(citation: CitationPreview, action: "open" | "copy") {
    const feedback = (text: string, error: boolean) => setPreview((current) => current?.citation?.citationId === citation.citationId
      ? { ...current, citation: { ...citation, feedback: { text, error } } }
      : current);
    try {
      if (action === "open") await commands.openLocalCitation(citation.meetingId, citation.citationId);
      else {
        await navigator.clipboard.writeText(`${citation.data.path}:${citation.data.startLine}`);
        feedback(t("Ruta y línea copiadas.", "Path and line copied."), false);
      }
    } catch (error) { feedback(errorText(error), true); }
  }

  async function refreshGeminiCredentials() {
    const [access, storage] = await Promise.all([commands.geminiAccess(), commands.localGeminiStatus()]);
    setGeminiAccess(access);
    setLocalGemini(storage);
  }

  async function settings() {
    setFailure("");
    setResponseModelDraft(undefined);
    setConfiguringLocalGemini(false);
    setModelProvider(provider === "demo" ? "ollama" : provider);
    setModal("settings");
    await Promise.all([
      commands.devices().then(setDevices), updateModels(),
      refreshGeminiCredentials(),
      commands.hasSecret("self_hosted").then(setSelfHostedConfigured),
    ]);
  }

  function downloadCaptureModel(selectedModel: CaptureModel) {
    if (readyModels.includes(selectedModel) || modelDownloadActive(downloadRequest.current)) return;
    const model = captureModels[selectedModel];
    const starting = { engine: model.engine, model_id: model.id, status: "starting", percent: 0 };
    downloadRequest.current = starting;
    setDownload(starting);
    void commands.download(model.engine, model.id).catch((error) => {
      if (downloadRequest.current === starting) {
        downloadRequest.current = { ...starting, status: "error" };
        setDownload(downloadRequest.current);
      }
      report(error);
    });
  }

  function cancelCaptureDownload() {
    const current = downloadRequest.current;
    if (current?.status !== "downloading") return;
    const cancelling = { ...current, status: "cancelling" };
    downloadRequest.current = cancelling;
    setDownload(cancelling);
    void commands.cancelDownload(current.engine, current.model_id).catch((error) => {
      const pending = downloadRequest.current;
      if (pending?.status === "cancelling" && pending.engine === current.engine && pending.model_id === current.model_id) {
        downloadRequest.current = { ...pending, status: "downloading" };
        setDownload(downloadRequest.current);
      }
      report(error);
    });
  }

  async function changeWindowPrivacy(enabled: boolean) {
    if (privacyUpdating || windowPrivacy === undefined) return;
    setPrivacyError(undefined);
    setPrivacyUpdating(true);
    try {
      await commands.setWindowPrivacy(enabled);
      setWindowPrivacy(enabled);
    } catch (error) {
      setPrivacyError({ action: "write", message: errorText(error) });
    } finally {
      setPrivacyUpdating(false);
    }
  }

  function setSources(change: Partial<AudioSources>) {
    setFailure("");
    if (live) {
      setSourceDraft((previous = capture) => {
        const next = {
          micDevice: previous.micDevice, systemDevice: previous.systemDevice,
          systemIsInput: previous.systemIsInput, processId: previous.processId, ...change,
        };
        return next.micDevice !== capture.micDevice || next.systemDevice !== capture.systemDevice
          || next.systemIsInput !== capture.systemIsInput || next.processId !== capture.processId ? next : undefined;
      });
    } else {
      setCapture((previous) => ({ ...previous, ...change }));
    }
  }

  function applySources() {
    if (!active || (!sourceDraft && !reconnectSource) || invalidRemote) return;
    const next = sourceDraft ?? capture;
    void run(t("Cambiando fuentes de audio", "Changing audio sources"), async () => {
      await commands.changeSources(active, { ...capture, ...next });
      setCapture((previous) => ({ ...previous, ...next }));
      setSourceDraft(undefined);
    });
  }

  function pdf(scope: "meeting" | "profile") {
    if (!record || !selected) return;
    void run(t("Indexando PDF", "Indexing PDF"), async () => {
      const path = await open({ title: t("Autorizar documento PDF", "Allow access to a PDF"), filters: [{ name: "PDF", extensions: ["pdf"] }] });
      if (!path || typeof path !== "string") return;
      const pages = await commands.pdf(path);
      const name = path.split(/[\\/]/).pop() ?? t("Documento PDF", "PDF document");
      await commands.addPdf(name, pages, scope === "meeting" ? selected : undefined, scope === "profile" ? record.meeting.profile : undefined);
      await load(selected);
      setNotice(scope === "meeting"
        ? t(`${name} disponible para esta reunión.`, `${name} is available for this meeting.`)
        : t(`${name} disponible para este perfil.`, `${name} is available for this profile.`));
    });
  }

  function credentialField(kind: "gemini" | "self_hosted") {
    const gemini = kind === "gemini";
    const label = gemini ? t("Clave de Gemini", "Gemini API key") : t("Token de publicación", "Publishing token");
    const localLocked = gemini && localGemini?.enabled && !localGemini.unlocked;
    const configured = gemini ? !localLocked && (geminiAccess === "ready" || geminiAccess === "locked") : selfHostedConfigured;
    const recheckKey = () => {
      if (provider !== "gemini_flash" && provider !== "gemini_live") return;
      providerCheckRevision.current++;
      setProviderKeyReady(false);
      setProviderCheckAttempt((value) => value + 1);
    };
    const setConfigured = (saved: boolean) => {
      if (gemini) {
        setGeminiAccess(saved ? "ready" : "missing");
        recheckKey();
      } else setSelfHostedConfigured(saved);
    };
    const legacyLocked = gemini && !localGemini?.enabled && geminiAccess === "locked";
    const localSetup = gemini && configuringLocalGemini && !localGemini?.enabled;
    const status = gemini
      ? legacyLocked ? t("El Llavero requiere autorización.", "Keychain access requires permission.")
        : geminiAccess === "missing" ? t("Sin clave guardada", "No saved key") : geminiAccess === undefined ? t("Consultando la clave…", "Checking for saved key…") : undefined
      : selfHostedConfigured ? t("Guardado en el Llavero", "Saved in Keychain") : undefined;
    const masked = gemini && configured;
    return <div className="wide credential-setting">
      {status && <p className={legacyLocked ? "warning" : "muted-text"} role="status">{status}</p>}
      {masked && <span className="visually-hidden" id="gemini-key-saved" role="status">{t("Clave guardada", "Key saved")}</span>}
      {!localLocked && <div className="secret-row">
      <label>{label}<input id={gemini ? "gemini-secret" : undefined} type="password" autoComplete="off" placeholder={masked ? "••••••••••••" : configured ? t("Nueva credencial", "New credential") : undefined}
        aria-describedby={masked ? "gemini-key-saved" : undefined} value={secretValues[kind]}
        onChange={(event) => setSecretValues({ ...secretValues, [kind]: event.target.value })} /></label>
      {!localSetup && <button type="button" disabled={Boolean(busy) || !secretValues[kind].trim()} onClick={() => void run(t("Guardando clave o token", "Saving credential"), async () => {
        await commands.setSecret(kind, secretValues[kind]);
        setSecretValues((values) => ({ ...values, [kind]: "" }));
        setConfigured(true);
      })}>{t("Guardar", "Save")}</button>}
      {legacyLocked && !localSetup && <button type="button" disabled={Boolean(busy)} onClick={() => void run(t("Autorizando Gemini", "Allowing Gemini access"), async () => {
        await commands.authorizeGemini();
        setGeminiAccess("ready");
        recheckKey();
      })}>{t("Autorizar acceso", "Allow access")}</button>}
      {configured && !localSetup && <button type="button" disabled={Boolean(busy)} onClick={() => void run(t("Quitando credencial", "Removing credential"), async () => {
        await commands.setSecret(kind, "");
        setConfigured(false);
      })}>{t("Quitar", "Remove")}</button>}
      </div>}
      {gemini && localGemini && <GeminiLocalStorageSetting status={localGemini} canImport={configured} busy={Boolean(busy)}
        configuring={configuringLocalGemini} setConfiguring={(show) => {
          setConfiguringLocalGemini(show);
          if (show && !configured && !secretValues.gemini.trim()) {
            requestAnimationFrame(() => document.getElementById("gemini-secret")?.focus());
          }
        }}
        hasKeyDraft={Boolean(secretValues.gemini.trim())}
        onConfigure={(passphrase, importExisting) => void run(t("Cifrando clave", "Encrypting key"), async () => {
          await commands.configureLocalGemini(passphrase, importExisting, importExisting ? undefined : secretValues.gemini.trim());
          setConfiguringLocalGemini(false);
          setSecretValues((values) => ({ ...values, gemini: "" }));
          await refreshGeminiCredentials();
          recheckKey();
        })}
        onUnlock={(passphrase) => void run(t("Desbloqueando clave", "Unlocking key"), async () => {
          await commands.unlockLocalGemini(passphrase);
          await refreshGeminiCredentials();
          recheckKey();
        })}
        onLock={() => void run(t("Bloqueando clave", "Locking key"), async () => {
          await commands.lockLocalGemini();
          setSecretValues((values) => ({ ...values, gemini: "" }));
          await refreshGeminiCredentials();
          recheckKey();
        })} />}
    </div>;
  }

  const live = Boolean(active && active === selected);
  const overlayResizeHeight = panel !== "none" || modal || review || preview ? overlayPanelMinimumHeight : undefined;
  const assistantHidden = Boolean(record?.meeting.endedAt && !historyAssistant && drafts.length === 0);
  const latestManualSuggestion = drafts.find((draft) => !draft.automatic);
  const latestAnswer = drafts[0]?.answer;
  const completedRetries = new Map<string, string>();
  for (const { id, answer } of drafts) {
    if (answer?.retryOf && answer.text.trim() && (answer.proposal || answer.sources.length)
      && !answer.uncited && !answer.truncated && !completedRetries.has(answer.retryOf)) {
      completedRetries.set(answer.retryOf, id);
    }
  }
  const assistantAnnouncement = latestAnswer?.automaticOutcome === "unanswered"
    ? t("Auto-Answer: Sin respuesta", "Auto-Answer: No answer") : latestAnswer ? t("Respuesta disponible", "Answer available") : "";
  const confirmedSegments = record?.segments;
  const transcriptGaps = record?.gaps;
  const chronological = useMemo(() => {
    if (!confirmedSegments || !transcriptGaps) return [];
    const confirmedIds = new Set(confirmedSegments.map(({ id }) => id));
    return [
      ...confirmedSegments.map((segment) => ({ type: "segment" as const, time: segment.startMs, item: segment })),
      ...transcriptGaps.map((gap) => ({ type: "gap" as const, time: gap.startMs, item: gap })),
      ...Object.values(captions).filter(({ id }) => !confirmedIds.has(id))
        .map((caption) => ({ type: "partial" as const, time: caption.startMs, item: caption })),
    ].sort((first, second) => first.time - second.time);
  }, [captions, confirmedSegments, transcriptGaps]);

  const libraryNeedle = searchText(libraryQuery);
  const libraryGroups = new Map<string, Meeting[]>();
  for (const meeting of meetings) {
    const id = meeting.seriesId ?? meeting.id;
    const group = libraryGroups.get(id);
    if (group) group.push(meeting);
    else libraryGroups.set(id, [meeting]);
  }
  const library = Array.from(libraryGroups).flatMap(([id, allSessions]) => {
    const seriesTitle = allSessions.find(({ seriesTitle }) => seriesTitle)?.seriesTitle ?? allSessions[allSessions.length - 1].title;
    const sessions = !libraryNeedle || searchText(seriesTitle).includes(libraryNeedle) ? allSessions : allSessions.filter((meeting) =>
      [meeting.title, meeting.brief].some((value) => value && searchText(value).includes(libraryNeedle)));
    return sessions.length ? [{ id, sessions, total: allSessions.length, groupTitle: allSessions.length > 1 ? seriesTitle : undefined }] : [];
  });
  const meetingCount = library.length;
  const toggleLibrarySeries = (id: string) => {
    const update = libraryNeedle ? setFoldedLibraryResults : setExpandedLibrarySeries;
    update((series) => series.includes(id) ? series.filter((key) => key !== id) : [...series, id]);
  };
  const previousContext = record?.meeting.usePreviousContext
    ? meetings.find(({ id }) => id === record.meeting.previousMeetingId)
    : undefined;
  const interim = Object.values(captions).filter((caption) => caption.channel === "system").sort((a, b) => b.startMs - a.startMs)[0];
  const remote = useMemo(() => confirmedSegments?.slice().reverse().find((segment) => segment.channel === "system"), [confirmedSegments]);
  const newestInterim = interim && (!remote || interim.startMs >= remote.startMs) ? interim : undefined;
  const latestRemote = newestInterim ?? remote;
  shortcutActions.current = (event) => {
    if (event.defaultPrevented || event.repeat || event.isComposing || modal || review || preview || !event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.key === "Enter" && !busy) {
      if (!live || (event.shiftKey ? screenshotShortcut : globalShortcut)) return;
      event.preventDefault();
      if (event.shiftKey) captureScreen();
      else if (selected) requestLatestReply(selected);
    } else if (event.shiftKey && event.key.toLowerCase() === "j") {
      event.preventDefault();
      setPanel((current) => toggleLivePanel(current, "assistant", compact));
    }
  };
  captureForMeeting.current = (meetingId) => {
    if (live && screenshotShortcut && meetingId === selected && meetingId === activeMeeting.current) captureScreen();
  };
  answerLatest.current = (meetingId, segments) => {
    if (!live || meetingId !== selected || meetingId !== activeMeeting.current || busy) return;
    // A confirmed caption may have reached SQLite while the transcript view is still refreshing.
    const latest = [...segments].reverse().find((segment) => segment.channel === "system") ?? segments[segments.length - 1];
    if (latest) replyToTurn(latest);
    else setNotice(t("Aún no hay intervenciones.", "No turns yet."));
  };

  return <main className={`workspace ${live ? "live-mode" : ""} ${compact ? "compact-mode" : ""}`} style={{ "--overlay-opacity": overlayOpacity / 100 } as CSSProperties}>
    {live && compact && isTauri() && (["top", "bottom"] as const).map((edge) => <span key={edge}
      className={`overlay-resize overlay-resize-${edge}`} data-width-only={overlayResizeHeight === undefined || undefined} aria-hidden="true"
      onMouseDown={(event) => {
        if (event.button !== 0 || event.detail !== 1 || event.ctrlKey) return;
        event.preventDefault();
        void commands.startOverlayResize(edge === "top", overlayResizeHeight).catch(report);
      }} />)}
    <section className="main-area">
      {live && record ? <LiveSession title={record.meeting.title} startedAt={record.meeting.captureStartedMs} tracks={liveTracks}
        onRetryTranscription={(channel) => void commands.retryTranscription(record.meeting.id, channel).catch(report)}
        auto={auto} muted={muted} compact={compact} pinned={overlayPinned} showExcerpt={showExcerpt} chatActivity={chatActivity} panel={panel} shellRef={liveShell} busy={Boolean(busy)}
        privacyOff={windowPrivacy === false} onToggleAutoMute={() => {
          if (optionsWrite.current) return;
          if (auto) setMuted(!muted);
          else saveOptions({ autoAnswer: true });
        }}
        excerpt={latestRemote ? { text: latestRemote.text, provisional: Boolean(newestInterim) } : undefined}
        onPanel={setPanel} onAnswer={() => requestLatestReply(record.meeting.id)} onScreenshot={captureScreen}
        onPause={() => stopCapture(false)} onFinish={requestFinish} finishArmed={confirmFinish} onCompact={toggleCompact}
        onPin={() => setOverlayPinned(!overlayPinned)} onExcerpt={() => setShowExcerpt(!showExcerpt)}
        onDrag={() => { if (isTauri()) void getCurrentWindow().startDragging().catch(report); }}
        onMove={moveFloatingWindow}
        onSettings={() => void settings().catch(report)} /> :
        <header className="topbar" data-record={Boolean(record)}>
          <div className="topbar-heading">
            <div className="topbar-context">
              <div className="brand"><BrandIcon className="brand-icon" /><span>Whisper<span className="brand-end">Buddy</span></span></div>
              {record && <button type="button" className="library-return" onClick={() => {
                currentId.current = "";
                setRecord(undefined);
                setQuery("");
                requestAnimationFrame(() => document.getElementById("workspace-title")?.focus({ preventScroll: true }));
              }}><ArrowLeft size={16} aria-hidden="true" /> {t("Reuniones", "Meetings")}</button>}
            </div>
            <h1 id="workspace-title" className={record ? undefined : "visually-hidden"} tabIndex={record ? undefined : -1} title={record?.meeting.title}>{record?.meeting.title ?? t("Reuniones", "Meetings")}</h1>
            {record && <p className="meeting-heading-meta"><span>{meetingStatus(record.meeting, t)}</span><span aria-hidden="true">·</span><time dateTime={record.meeting.createdAt}>{fmtDate(record.meeting.createdAt, locale)}</time></p>}
            {previousContext && <p className="meeting-history-context">{t("Contexto anterior ·", "Previous context ·")} {previousContext.title}</p>}
          </div>
          <div className="top-actions">
            {record ? <>
              {!record.meeting.endedAt && <>
                <CaptureModelDownload className="capture-start-download" model={captureModel} available={readyModels.includes(captureModel)} download={download}
                  buttonLabel={t(`Descargar ${captureModels[captureModel].label}`, `Download ${captureModels[captureModel].label}`)} onDownload={downloadCaptureModel} onCancelDownload={cancelCaptureDownload} />
                <button className="primary" disabled={Boolean(busy) || !readyModels.includes(captureModel)} onClick={startCapture}><Play size={15} /> {record.meeting.captureStartedMs != null ? t("Reanudar", "Resume") : t("Iniciar captura", "Start capture")}</button>
                <button className={confirmFinish ? "confirm-finish" : undefined} disabled={Boolean(busy)} onClick={requestFinish}><Square size={14} /> {confirmFinish ? t("Confirmar fin", "Confirm end") : t("Terminar", "End meeting")}</button>
              </>}
              <button disabled={Boolean(busy)} onClick={showExports}><FolderDown size={17} /> {t("Entregables", "Deliverables")}</button>
              {record.meeting.endedAt && <button ref={summaryTrigger} className="primary" disabled={Boolean(busy)} onClick={() => setModal("summary")}><ListChecks size={17} aria-hidden="true" /> {t("Resumen", "Summary")}</button>}
            </> : <>
              <button disabled={Boolean(busy)} onClick={(event) => { calendarTrigger.current = event.currentTarget; setCalendarFromSetup(false); setModal("calendar"); }}><CalendarDays size={16} /> {t("Elegir del calendario", "Choose from Calendar")}</button>
              <button className="primary" disabled={Boolean(busy)} onClick={() => beginSetup()}><Plus size={17} /> {t("Nueva reunión", "New meeting")}</button>
            </>}
            <button type="button" className="icon-button" aria-label={t("Ajustes", "Settings")} title={t("Ajustes", "Settings")} onClick={() => void settings().catch(report)}><Settings2 size={17} aria-hidden="true" /></button>
          </div>
        </header>}
      {!modal && !preview && (failure || notice || providerFailure || busy) && <div ref={workspaceBanner} className={failure ? "banner warning" : "banner"}><span role={failure ? "alert" : "status"}>{failure || notice || (providerFailure && `${t("El asistente no está disponible.", "The assistant is unavailable.")} ${providerFailure}`) || `${busy}…`}</span>{(failure || notice || providerFailure) && <button className="icon-button" aria-label={t("Descartar aviso", "Dismiss notice")} onClick={() => { setFailure(""); setNotice(""); setProviderFailure(""); }}><X size={15} /></button>}</div>}
      {!record ? <section className="library">
        {libraryState === "ready" || meetings.length > 0 ? <div className="library-tools">
          <div className="search library-search"><Search size={16} aria-hidden="true" /><input ref={librarySearch} type="search" aria-label={t("Buscar reuniones", "Search meetings")} placeholder={t("Buscar reuniones", "Search meetings")} value={libraryQuery} onChange={(event) => {
            setLibraryQuery(event.target.value);
            setFoldedLibraryResults([]);
          }} />
            {libraryQuery && library.length > 0 && <button className="icon-button" type="button" aria-label={t("Limpiar búsqueda", "Clear search")} onClick={() => { setLibraryQuery(""); librarySearch.current?.focus(); }}><X size={16} aria-hidden="true" /></button>}
          </div>
          <span role="status">{meetingCount} {meetingCount === 1 ? t("reunión", "meeting") : t("reuniones", "meetings")}</span>
        </div> : null}
        {libraryState === "loading" ? <p className="library-loading muted-text" role="status">{t("Cargando reuniones…", "Loading meetings…")}</p> : libraryState === "error" && !meetings.length ? (
          <section className="empty-home"><h2>{t("No se pudo abrir el historial", "Could not open meeting history")}</h2><button type="button" onClick={() => { setFailure(""); setLibraryState("loading"); void list().catch(report); }}>{t("Volver a intentar", "Try again")}</button></section>
        ) : library.length ? <nav className="library-list" aria-label={t("Sesiones guardadas", "Saved sessions")}>
          {library.map(({ id, sessions, total, groupTitle }) => {
            const groupHeadingId = groupTitle ? `library-series-${id}` : undefined;
            const groupBodyId = groupTitle ? `library-sessions-${id}` : undefined;
            const expanded = !groupTitle || (libraryNeedle ? !foldedLibraryResults.includes(id) : expandedLibrarySeries.includes(id));
            return <div key={id} className="library-series" role={groupTitle ? "group" : undefined} aria-labelledby={groupHeadingId}>
              {groupTitle && <h2 className="library-series-heading" id={groupHeadingId}>
                <button type="button" className="library-series-toggle" aria-expanded={expanded} aria-controls={groupBodyId}
                  onClick={() => toggleLibrarySeries(id)}>
                  <span>{groupTitle}</span><span className="library-series-count">{sessions.length < total ? t(`${sessions.length} de ${total}`, `${sessions.length} of ${total}`) : total} {t("sesiones", "sessions")}</span><ChevronRight size={16} aria-hidden="true" />
                </button>
              </h2>}
              <div id={groupBodyId} className="library-sessions" hidden={!expanded}>{expanded && sessions.map((meeting) => {
                const titleId = `library-title-${meeting.id}`;
                const date = fmtDate(meeting.createdAt, locale);
                const profile = meeting.profile === "interview" ? t("Entrevista", "Interview") : t("Reunión", "Meeting");
                const sameTitle = meeting.title === groupTitle;
                const status = meetingStatus(meeting, t);
                return <div key={meeting.id} className="library-entry">
                  <button className="library-row" aria-label={`${meeting.title} · ${profile} · ${date} · ${status}`}
                    disabled={Boolean(busy)} onClick={() => void run(t("Abriendo reunión", "Opening meeting"), () => choose(meeting))}>
                    <span className="library-row-title"><strong id={titleId} title={meeting.title}>{sameTitle ? date : meeting.title}</strong><small>{profile}{!sameTitle && ` · ${date}`}</small></span>
                    <span className="library-row-status" data-ended={Boolean(meeting.endedAt)}><Circle size={6} fill="currentColor" aria-hidden="true" /> {status}</span>
                  </button>
                  <div className="library-actions">
                    <button className="icon-button" type="button" aria-label={t("Preparar otra sesión", "Set up another session")} aria-describedby={titleId} title={t("Preparar otra sesión", "Set up another session")}
                      disabled={Boolean(busy)} onClick={() => beginReuse(meeting)}><CalendarPlus size={16} aria-hidden="true" /></button>
                    <button className="icon-button library-delete" type="button" aria-label={t("Borrar la sesión", "Delete session")} aria-describedby={titleId} title={t("Borrar la sesión", "Delete session")}
                      disabled={Boolean(busy)} onClick={() => {
                        setFailure(""); setDeleteTarget(meeting); setModal("delete");
                      }}><Trash2 size={16} aria-hidden="true" /></button>
                  </div>
                </div>;
              })}</div>
            </div>;
          })}
        </nav> : <section className="empty-home">
          {!libraryNeedle && <BrandIcon className="empty-glyph" />}
          <h2>{libraryNeedle ? t("Sin reuniones que coincidan", "No matching meetings") : t("Aún no hay reuniones", "No meetings yet")}</h2>
          {libraryNeedle && <button type="button" onClick={() => { setLibraryQuery(""); librarySearch.current?.focus(); }}>{t("Limpiar búsqueda", "Clear search")}</button>}
        </section>}
      </section> : <>
        {!live && !record.meeting.endedAt && <div className="capture-bar">
          <AudioTrack channel="mic" tracks={liveTracks} />
          <AudioTrack channel="system" tracks={liveTracks} />
          <span className="local-label">{captureModels[captureModel].label} · {transcriptionLanguageLabel(language, t)}</span>
        </div>}
        <div className="panes" data-panel={live ? panel : assistantHidden ? "transcript" : "split"} hidden={live && panel === "none"}>
          <section id="meeting-transcript" className="transcript" aria-labelledby="meeting-transcript-title" hidden={live && panel === "assistant"}>
            <div className="pane-header"><h2 id="meeting-transcript-title">{t("Transcripción", "Transcript")}</h2>
              {compact ? <div className="floating-pane-controls">
                <button type="button" className="floating-search" aria-label={t("Buscar en la reunión", "Search this meeting")} title={t("Buscar en la vista completa", "Search in the full window")} onClick={() => expandForInput("transcript")}>
                  <Search size={15} aria-hidden="true" /> <span>{t("Buscar", "Search")}</span>
                </button>
                <button type="button" className="pane-close" aria-label={t("Cerrar panel de transcripción", "Close transcript panel")} onClick={() => closeFloatingPanel("transcript")}><X size={15} aria-hidden="true" /></button>
              </div> : <div className="transcript-tools">
                <label className="search"><Search size={16} aria-hidden="true" /><input ref={transcriptSearch} type="search" aria-label={t("Buscar en la reunión", "Search this meeting")} placeholder={t("Buscar en la reunión", "Search this meeting")} value={query} onChange={(event) => { setCitationReturn(undefined); setQuery(event.target.value); }} /></label>
                {assistantHidden && <button type="button" className="icon-button" aria-label={t("Abrir asistente", "Open assistant")} title={t("Abrir asistente", "Open assistant")} onClick={() => {
                  setHistoryAssistant(true);
                  requestAnimationFrame(() => assistantQuestion.current?.focus());
                }}><MessageSquare size={16} aria-hidden="true" /></button>}
              </div>}
            </div>
            {citationReturn && <button type="button" className="return-suggestion" onClick={returnToSuggestion}><ArrowLeft size={14} aria-hidden="true" /> {t("Volver a la sugerencia", "Back to suggestion")}</button>}
            <div ref={feed} className="feed" onScroll={(event) => {
              const element = event.currentTarget;
              setBottom(element.scrollHeight - element.scrollTop - element.clientHeight < 48);
            }}>
              {searchQuery ? <div className="search-results" aria-busy={search?.query !== searchQuery}>
                {search?.query !== searchQuery ? <p className="muted-text" role="status">{t("Buscando…", "Searching…")}</p> : <>
                  {(search.error || search.issue) && <div className="search-status">
                    <p className="warning" role="status">{search.error ? t("No se pudo completar la búsqueda.", "Could not complete the search.") : search.issue === "partial_timeout"
                      ? t("La búsqueda en notas y repositorios agotó el tiempo.", "Search in notes and repositories timed out.") : t("El índice de notas y repositorios no está disponible.", "The notes and repositories index is unavailable.")}</p>
                    <button type="button" onClick={() => { setSearch(undefined); setSearchAttempt((attempt) => attempt + 1); }}>{t("Reintentar búsqueda", "Retry search")}</button>
                  </div>}
                  {!search.error && !search.issue && !search.sources.length && <p className="muted-text" role="status">{t("Sin resultados para esta búsqueda.", "No results for this search.")}</p>}
                  {search.sources.map((source) => <button key={sourceKey(source)} className="search-result" onClick={() => jump(source)}><strong>{sourceLabel(source, t)}</strong><span>{source.text.slice(0, 220)}</span><ChevronRight size={15} aria-hidden="true" /></button>)}
                </>}
              </div> :
                !chronological.length ? <p className="muted-text transcript-empty">{live ? t("En espera de audio…", "Waiting for audio…") : t("Sin intervenciones guardadas.", "No saved turns.")}</p> :
                chronological.map(({ type, item }) => {
                  if (type === "gap") return <div className="gap" key={item.id}>{fmt(item.startMs)}{item.endMs != null && `–${fmt(item.endMs)}`} · {item.channel === "mic" ? t("Micrófono", "Microphone") : t("Audio remoto", "Remote audio")} · {gapLabel(item.reason, t)}</div>;
                  const segment = type === "segment" ? item : undefined;
                  const focused = focus?.id === item.id;
                  return <article id={`segment-${item.id}`} className={`turn ${type === "partial" ? "provisional" : ""} ${focused ? "focused" : ""}`} tabIndex={focused ? -1 : undefined} key={item.id}>
                    <time>{fmt(item.startMs)}</time><div><div className="turn-meta"><strong>{(segment?.reviewed ? item.speaker : displaySpeaker(item.speaker, t)) || (item.channel === "mic" ? t("Tú", "You") : t("Audio remoto", "Remote audio"))}</strong>{item.language && <span>{item.language.toUpperCase()}</span>}{type === "partial" ? <span>{t("Provisional", "Draft")}</span> : segment?.status !== "unreviewed" && <span className="status-label">{segment && `${statuses[segment.status]}${segment.reviewed ? "" : t(" · por revisar", " · needs review")}`}</span>}</div><p>{item.text}</p></div>
                    {segment && (live ? <div className="turn-actions">
                      <button className="turn-action" type="button" aria-label={t(`Sugerir respuesta · ${fmt(item.startMs)}`, `Suggest reply · ${fmt(item.startMs)}`)}
                        title={t("Sugerir una respuesta a esta intervención", "Suggest a reply to this turn")} onClick={() => replyToTurn(segment)}>
                        <MessageSquareReply size={15} aria-hidden="true" />
                      </button>
                      <button className="turn-action" type="button" aria-label={t(`Editar intervención · ${fmt(item.startMs)}`, `Edit turn · ${fmt(item.startMs)}`)}
                        title={t("Editar texto, hablante o clasificación", "Edit text, speaker, or classification")} onClick={() => setReview(segment)}>
                        <SquarePen size={15} aria-hidden="true" />
                      </button>
                    </div> : <button className="turn-edit" type="button" aria-label={t(`Revisar intervención ${fmt(item.startMs)}`, `Review turn ${fmt(item.startMs)}`)} onClick={() => setReview(segment)}>{t("Revisar", "Review")}</button>)}
                  </article>;
                })}
            </div>
            <footer className="transcript-footer"><span>{record.segments.length} {record.segments.length === 1 ? t("intervención confirmada", "confirmed turn") : t("intervenciones confirmadas", "confirmed turns")}</span>
              {!bottom && !query && <button onClick={() => setBottom(true)}>{t("Ir al final", "Go to latest")}</button>}
            </footer>
          </section>
          <section id="meeting-assistant" className="assistant-pane" aria-labelledby="meeting-assistant-title" hidden={assistantHidden || live && panel === "transcript"}>
            <div className="pane-header"><h2 id="meeting-assistant-title">{t("Asistencia", "Assistant")}</h2><label className="provider-select"><span className="visually-hidden">{t("Proveedor", "Provider")}</span><select ref={responseProviderSelect} title={providerLabel(provider, t)} value={provider} disabled={savingOptions} onChange={(event) => {
              const next = event.target.value as Provider;
              saveOptions({ provider: next, responseModel: modelNames[next], audioConsent: false });
            }}>{(Object.keys(providers) as Provider[]).map((key) => <option key={key} value={key}>{providerLabel(key, t)}</option>)}</select></label>
              <details className="assistant-options" name="assistant-disclosures" onKeyDown={dismissDisclosure}>
                <summary aria-label={t("Opciones de asistencia", "Assistant options")} title={t("Opciones de asistencia", "Assistant options")}><Settings2 size={16} aria-hidden="true" /></summary>
                <div className="assistant-options-body">
                  {providerKeyReady && <p className="provider-note" role="status">{t("Clave disponible", "Key available")}</p>}
                  {!meetingOptions.provider && <p className="provider-note">{t("Elige un proveedor para activar la asistencia en la nube.", "Choose a provider to enable cloud assistance.")}</p>}
                  {!record.meeting.endedAt && <div className="assist-controls">
                    <label><input type="checkbox" checked={auto} disabled={savingOptions}
                      onChange={(event) => saveOptions({ autoAnswer: event.target.checked })} /> Auto-Answer</label>
                    <label><input type="checkbox" checked={muted} onChange={(event) => setMuted(event.target.checked)} disabled={!auto} /> {t("Silenciar", "Mute")}</label>
                  </div>}
                  {provider === "gemini_live" && <>
                    <label className="provider-note"><input type="checkbox" checked={meetingOptions.audioConsent} disabled={savingOptions}
                      onChange={(event) => saveOptions({ audioConsent: event.target.checked })} /> {t("Enviar hasta 12 s de audio reciente", "Send up to 12 seconds of recent audio")}</label>
                    {failedAudioGrant !== undefined && <div className="row provider-note">
                      <p className="warning" role="alert">{t("No se pudo guardar el permiso de audio. Se ha detenido el envío.", "Could not save audio permission. Audio sharing stopped.")}</p>
                      <button type="button" disabled={savingOptions} onClick={() => saveOptions({ audioConsent: failedAudioGrant })}>{t("Reintentar", "Retry")}</button>
                    </div>}
                  </>}
                  <p className="provider-note source-access-note" role="status">{localSourceAvailability(localSources, provider, { error: Boolean(localSourceError) }, t)}</p>
                </div>
              </details>
              {compact && <button type="button" className="pane-close" aria-label={t("Cerrar panel de asistencia", "Close assistant panel")} onClick={() => closeFloatingPanel("assistant")}><X size={15} aria-hidden="true" /></button>}
            </div>
            <div className="visually-hidden" role="status">{assistantAnnouncement}</div>
            <div className="suggestions">
              {drafts.map((draft) => {
                const unanswered = draft.answer?.automaticOutcome === "unanswered";
                const completedRetry = unanswered ? completedRetries.get(draft.id) : undefined;
                const citations = new Map((draft.answer?.sources ?? []).flatMap((source) => source.citationNumber === undefined ? [] : [[source.citationNumber, { label: sourceLabel(source, t), open: () => jump(source, draft.id) }] as const]));
                const legacySources = draft.answer?.sources.filter((source) => source.citationNumber === undefined) ?? [];
                return <article id={`suggestion-${draft.id}`} aria-labelledby={`suggestion-question-${draft.id}`} tabIndex={-1} key={draft.id} className="suggestion"
                  data-arrived={draft.arrived || undefined} onAnimationEnd={(event) => {
                    if (event.animationName === "wb-answer-arrived") setDrafts((items) => items.map((item) => item.id === draft.id ? { ...item, arrived: false } : item));
                  }}><h3 id={`suggestion-question-${draft.id}`} title={draft.question}>{draft.question}</h3>
                {draft.error ? <p role="alert" className="warning">{draft.error}</p> : completedRetry ? (
                  <p>{t("Respondida en reintento.", "Answered on retry.")}</p>
                ) : unanswered ? (
                  <p className="suggestion-warning"><strong>{t("Sin respuesta.", "No answer.")}</strong> {t("El contexto disponible no bastó para responder.", "There was not enough context to answer.")}</p>
                ) : draft.text ? <div className={draft.answer?.proposal ? "suggestion-copy suggestion-proposal" : "suggestion-copy"}>
                  {draft.answer?.proposal && <span>{t("Propuesta", "Suggestion")}</span>}
                  <AnswerText text={draft.text} citations={citations} fallback={legacySources.length > 0 ? legacySources.map((source) =>
                    <button key={sourceKey(source)} type="button" onClick={() => jump(source, draft.id)}>{sourceLabel(source, t)}</button>) : undefined} />
                </div> : draft.pending ? <p>{t("Buscando respuesta…", "Looking for an answer…")}</p> : null}
                {draft.answer && !completedRetry && answerWarnings(draft.answer, t).map((warning) => <p key={warning} className="suggestion-warning">{warning}</p>)}
                {draft.answer && <details className="suggestion-details"><summary>{t("Detalles", "Details")}</summary>
                  <div className="suggestion-meta">{draft.automatic ? "Auto-Answer" : draft.reply ? t("Sugerencia para responder", "Suggested reply") : t("Pregunta", "Question")}
                    <span title={draft.createdAt ? new Date(draft.createdAt).toLocaleString(locale) : undefined}>{draft.answer.model} · {(draft.answer.elapsedMs / 1000).toLocaleString(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false })} s</span>
                  </div>
                  {draft.answer.contextByKind && <div className="suggestion-meta">{sentContext(draft.answer.contextByKind, t)}</div>}
                  {draft.answer.localSearchTimedOut && <div className="suggestion-meta">{t("Se agotó el tiempo para parte de la búsqueda local.", "Part of the local search timed out.")}</div>}
                  {draft.answer.localSearchFailed && <div className="suggestion-meta">{t("No se pudo consultar parte del índice local.", "Part of the local index was unavailable.")}</div>}
                </details>}
                {completedRetry && <button type="button" onClick={() => focusSuggestion(completedRetry)}>{t("Ver respuesta", "View answer")}</button>}
                {!completedRetry && draft.retryContext && (unanswered || (draft.error && (draft.automatic || draft === latestManualSuggestion))) && <button type="button" onClick={() => {
                  submit(draft.question, false, draft.retryContext?.focusSegmentId, draft);
                }}>{t("Reintentar", "Retry")}</button>}
                {draft.error && draft.retryContext && (draft.automatic || draft === latestManualSuggestion) &&
                  <button type="button" disabled={savingOptions} onClick={() => responseProviderSelect.current?.focus()}>{t("Cambiar proveedor", "Switch provider")}</button>}
                {draft.pending && <button onClick={() => { void commands.cancel(draft.id).catch(report); request.current = undefined; automaton.current?.settled(); setDrafts((items) => items.filter((item) => item.id !== draft.id)); }}>{t("Cancelar consulta", "Cancel request")}</button>}
                </article>;
              })}
            </div>
            <div className="assistant-footer">
            {compact ? <div className="floating-compose">
              <button type="button" aria-label={t("Escribir en vista completa", "Type in the full window")} title={t("Escribir en vista completa", "Type in the full window")} onClick={() => expandForInput("assistant")}><Maximize2 size={14} aria-hidden="true" /> {t("Escribir", "Type")}</button>
            </div> : <form className="ask" onSubmit={(event) => { event.preventDefault(); if (submit(question)) setQuestion(""); }}>
              <input ref={assistantQuestion} value={question} onChange={(event) => setQuestion(event.target.value)} aria-label={t("Pregunta para el asistente", "Question for the assistant")} placeholder={t("Escribe una pregunta…", "Enter a question…")} required />
              <button type="submit" className="primary icon-button" aria-label={t("Enviar pregunta", "Send question")} disabled={!question.trim() || savingOptions}><Send size={17} aria-hidden="true" /></button>
            </form>}
            <details className="documents" name="assistant-disclosures" onKeyDown={dismissDisclosure}><summary><FileText size={15} aria-hidden="true" /> {t("Fuentes y adjuntos", "Sources and attachments")} {attachmentCount !== undefined && <span>{attachmentCount}</span>}</summary>
              <div className="attachment-options">
              <div className="document-tools"><button onClick={() => setModal("local-sources")} disabled={Boolean(busy)}><FolderOpen size={14} aria-hidden="true" /> {t("Fuentes locales", "Local sources")}{localSourceCount !== undefined && <span>{localSourceCount}</span>}</button>{live && <button onClick={showExports}><FolderDown size={14} /> {t("Entregables", "Deliverables")}</button>}<button onClick={() => pdf("meeting")} disabled={Boolean(busy)}>{t("PDF para la reunión", "Meeting PDF")}</button><button onClick={() => pdf("profile")} disabled={Boolean(busy)}>{t("PDF para el perfil", "Profile PDF")}</button>
                {!live && <button onClick={captureScreen} disabled={Boolean(busy)}>{t("Capturar pantalla", "Take screenshot")}</button>}
              </div>
              {screenshot && selected && <div className="document-entry"><button onClick={() => showAttachedScreenshot(screenshot)}>{t("Ver captura adjunta", "View attached screenshot")}</button><button aria-label={t("Retirar captura", "Remove screenshot")} onClick={() => void run(t("Retirando captura", "Removing screenshot"), async () => { await commands.removeScreenshot(selected, screenshot.id); if (currentId.current === selected) setScreenshot(null); })}><X size={14} /></button></div>}
              {record.documents.map((doc) => <div key={doc.id} className="document-entry"><span title={doc.name}>{doc.name}<small>{doc.pageCount} p. · {doc.ocrPages} OCR · {doc.meetingId ? t("Reunión", "Meeting") : t("Perfil", "Profile")}</small></span><button aria-label={t(`Retirar ${doc.name}`, `Remove ${doc.name}`)} onClick={() => {
                if (!doc.meetingId) { setDeliveryFeedback(undefined); setProfilePdfRemoval(doc); return; }
                void run(t("Retirando PDF", "Removing PDF"), async () => { await commands.removePdf(selected!, doc.id); await load(selected!); });
              }}><X size={14} aria-hidden="true" /></button></div>)}
              </div>
            </details>
            </div>
          </section>
        </div>
      </>}
    </section>

    {(modal === "new" || (modal === "calendar" && calendarFromSetup)) && setup && <Modal title={setup.reuse ? t("Preparar otra sesión", "Set up another session") : t("Preparar reunión", "Set up meeting")} className="setup-modal" header={false} close={() => closeSetup()}>
      <SessionSetup draft={setup} onChange={setSetup} step={setupStep} onStep={setSetupStep} selectedEvent={selectedEvent}
        onCalendar={(opener) => { calendarTrigger.current = opener; setCalendarFromSetup(true); setModal("calendar"); }}
        onClearCalendar={() => setSelectedEvent(undefined)}
        onChoosePdf={pickSetupFiles} onSubmit={newMeeting} onClose={() => closeSetup()}
        busy={Boolean(busy)} error={failure} readyModels={readyModels} download={download}
        onDownload={downloadCaptureModel} onCancelDownload={cancelCaptureDownload} />
    </Modal>}
    {modal === "delete" && deleteTarget && <Modal title={t("Borrar sesión", "Delete session")} className="delete-meeting-modal" header={false} close={closeDelete}>
      <div className="stack">
        <h2>{t("Borrar sesión", "Delete session")}</h2>
        <p className="muted-text">{t(
          `Se borrará la sesión «${deleteTarget.title}» del ${fmtDate(deleteTarget.createdAt, locale)}, con su transcripción, grabaciones y adjuntos. Los seguimientos perderán acceso a esta conversación.`,
          `The session “${deleteTarget.title}” on ${fmtDate(deleteTarget.createdAt, locale)} and its transcript, recordings, and attachments will be deleted. Follow-ups will lose access to this conversation.`,
        )}</p>
        {failure && <p className="warning" role="alert">{failure}</p>}
        <div className="modal-actions">
          <button type="button" data-dialog-focus onClick={closeDelete} disabled={Boolean(busy)}>{t("Cancelar", "Cancel")}</button>
          <button className="danger" type="button" onClick={deleteMeeting} disabled={Boolean(busy)}>{busy ? t("Borrando…", "Deleting…") : t("Borrar sesión", "Delete session")}</button>
        </div>
      </div>
    </Modal>}
    {modal === "local-sources" && record && <Modal title={t("Fuentes locales", "Local sources")} close={() => setModal(undefined)}>
      <MeetingLocalSources key={record.meeting.id} meetingId={record.meeting.id} profile={record.meeting.profile} provider={provider} sources={localSources}
        listError={localSourceError} onRetry={() => setSourceRevision((value) => value + 1)} onChange={() => {
          if (currentId.current !== record.meeting.id) return;
          setSearch(undefined);
          setSourceRevision((value) => value + 1);
        }} />
    </Modal>}
    {modal === "calendar" && <CalendarPicker fromSetup={calendarFromSetup} busy={Boolean(busy)} restoreFocusTo={calendarTrigger.current}
      onManual={() => { if (calendarFromSetup) setModal("new"); else beginSetup(); }}
      actionFor={(event) => sessionForEvent(event) ? t("Abrir sesión de esta fecha", "Open this session")
        : !calendarFromSetup && sessionInCalendarSeries(event) ? t("Preparar otra sesión", "Set up another session") : undefined}
      onClose={() => setModal(calendarFromSetup ? "new" : undefined)} onChoose={chooseCalendarEvent} />}
    {setupExit && <Modal title={t("¿Descartar preparación?", "Discard setup?")} close={() => setSetupExit(undefined)}>
      <p className="muted-text">{t("Se perderán los cambios de esta preparación.", "The changes to this setup will be lost.")}</p>
      <div className="modal-actions">
        <button type="button" data-dialog-focus onClick={() => setSetupExit(undefined)}>{t("Seguir editando", "Keep editing")}</button>
        <button type="button" className="danger" onClick={() => finishSetupExit(setupExit.meeting)}>{t("Descartar preparación", "Discard setup")}</button>
      </div>
    </Modal>}
    {modal === "settings" && <Modal title={t("Ajustes", "Settings")} className="settings-modal" close={() => { if (!busy) setModal(undefined); }}>
        {failure && <p className="dialog-feedback warning" role="alert">{failure}</p>}
      <SettingsSection title={t("Apariencia", "Appearance")}>
        <label htmlFor="ui-language"><span id="ui-language-label">{t("Idioma de la interfaz", "Interface language")}</span>
          <select id="ui-language" aria-labelledby="ui-language-label" value={preference} disabled={Boolean(busy)} onChange={(event) => {
            const next = event.target.value;
            if (next === "system" || next === "es" || next === "en") setPreference(next);
          }}>
            <option value="system">{t("Sistema", "System")}</option>
            <option value="es" lang="es">Español</option>
            <option value="en" lang="en">English</option>
          </select>
        </label>
      </SettingsSection>
      <SettingsSection title={t("Ventana", "Window")}>
        <div className="window-privacy-settings wide">
          <div>
            <label id="window-privacy-label" htmlFor="window-privacy"><Shield size={16} aria-hidden="true" /> {t("Modo privacidad", "Privacy mode")}</label>
            {windowPrivacy === true && <p id="window-privacy-description">{t("Pide a macOS ocultar la ventana en capturas y al compartir pantalla.", "Asks macOS to hide the window from screenshots and screen sharing.")}</p>}
            {windowPrivacy === undefined && !privacyError && <p role="status">{t("Consultando el modo privacidad…", "Checking privacy mode…")}</p>}
            {privacyError && <p className="warning" role="alert">{privacyError.action === "read"
              ? t("No se pudo consultar el modo privacidad.", "Could not check privacy mode.")
              : t("No se pudo cambiar el modo privacidad.", "Could not change privacy mode.")} {privacyError.message}</p>}
          </div>
          {windowPrivacy !== undefined && <input id="window-privacy" className="session-toggle" type="checkbox" role="switch"
            checked={windowPrivacy} aria-describedby={windowPrivacy ? "window-privacy-description" : undefined} aria-disabled={privacyUpdating}
            onChange={(event) => void changeWindowPrivacy(event.target.checked)} />}
        </div>
        <label className="wide overlay-opacity">{t("Opacidad del fondo flotante", "Floating background opacity")}
          <div className="overlay-opacity-control">
            <input type="range" aria-label={t("Opacidad del fondo flotante", "Floating background opacity")} aria-valuetext={`${overlayOpacity}%`} min={minOverlayOpacity} max={100} value={overlayOpacity}
              onChange={(event) => setOverlayOpacity(event.target.valueAsNumber)} />
            <output aria-hidden="true">{overlayOpacity}%</output>
          </div>
        </label>
      </SettingsSection>
      <SettingsSection title={t("Fuentes de audio", "Audio sources")}>
        <label>{t("Micrófono", "Microphone")}<select disabled={Boolean(busy)} value={sourceSelection.micDevice} onChange={(event) => setSources({ micDevice: event.target.value })}><option value="default">{defaultInput ? `${t("Predeterminado", "Default")} · ${defaultInput.name}` : t("Predeterminado", "Default")}</option>{devices.inputs.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}</select></label>
        <label>{t("Fuente remota", "Remote source")}<select disabled={Boolean(busy)} value={sourceSelection.systemIsInput ? "input" : "output"} onChange={(event) => setSources({ systemIsInput: event.target.value === "input", systemDevice: event.target.value === "input" ? "" : "default", processId: undefined })}><option value="output">{t("Salida del sistema", "System output")}</option><option value="input">{t("Entrada virtual", "Virtual input")}</option></select></label>
        <label>{t("Dispositivo remoto", "Remote device")}<select disabled={Boolean(busy)} value={sourceSelection.systemDevice} onChange={(event) => setSources({ systemDevice: event.target.value })}>{sourceSelection.systemIsInput ? <option value="">{t("Elige otra entrada", "Choose another input")}</option> : <option value="default">{defaultOutput ? `${t("Predeterminado", "Default")} · ${defaultOutput.name}` : t("Predeterminado", "Default")}</option>}{(sourceSelection.systemIsInput ? devices.inputs : devices.outputs).map((item) => <option value={item.id} key={item.id} disabled={sourceSelection.systemIsInput && item.id === selectedMic}>{item.name}</option>)}</select></label>
        {!sourceSelection.systemIsInput && <label>{t("Aplicación de audio", "Audio app")}<select disabled={Boolean(busy)} value={sourceSelection.processId ?? ""} onChange={(event) => setSources({ processId: Number(event.target.value) || undefined })}><option value="">{t("Toda la salida elegida", "All audio from selected output")}</option>{processes.map((process) => <option value={process.pid} key={process.pid}>{process.name}</option>)}</select></label>}
        {invalidRemote && <p className="wide warning">{t("Elige una entrada virtual distinta del micrófono o usa la salida del sistema.", "Choose a virtual input other than the microphone or use system output.")}</p>}
        <div className="wide row">
          <button disabled={Boolean(busy)} onClick={() => setSources(macAudio)}>{t("Usar dispositivos predeterminados", "Use default devices")}</button>
          <button disabled={Boolean(busy)} onClick={() => void Promise.all([commands.processes().then(setProcesses), commands.devices().then(setDevices)]).catch(report)}>{t("Actualizar fuentes de audio", "Refresh audio sources")}</button>
        </div>
        {selected && <label className="wide check"><input type="checkbox" checked={meetingOptions.retainAudio} disabled={live || savingOptions}
          onChange={(event) => saveOptions({ retainAudio: event.target.checked })} /> {t("Guardar pistas WAV", "Save WAV tracks")}</label>}
      </SettingsSection>
      <SettingsSection title={t("Transcripción local", "Local transcription")}>
        <label>{t("Modelo de transcripción", "Transcription model")}<select value={captureModel} disabled={live || savingOptions || Boolean(busy)} onChange={(event) => {
          if (selected) saveOptions({ captureModel: event.target.value });
          else setCapture({ ...capture, model: event.target.value });
        }}>
          <CaptureModelOptions language={language} />
        </select></label>
        <CaptureModelDownload className="wide" model={captureModel} available={readyModels.includes(captureModel)} download={download}
          onDownload={downloadCaptureModel} onCancelDownload={cancelCaptureDownload} />
      </SettingsSection>
      <SettingsSection title={t("Asistencia", "Assistant")}>
        <label>{t("Proveedor", "Provider")}<select value={modelProvider} onChange={(event) => {
          const next = event.target.value as ConfigurableProvider;
          setModelProvider(next);
          setResponseModelDraft(undefined);
          if (!selected) setDefaultProvider(next);
        }}>
          {(Object.keys(modelDefaults) as ConfigurableProvider[]).map((kind) => <option key={kind} value={kind}>{providerLabel(kind, t)}</option>)}
        </select></label>
        <label>{t("Longitud de las respuestas", "Answer length")}<select value={responseLength} onChange={(event) => setResponseLength(event.target.value as ResponseLength)}>
          {Object.entries(responseLengths).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
        </select></label>
        <div className="wide"><ResponseModelSetting provider={modelProvider} value={editingMeetingModel ? responseModelDraft ?? settingsModel ?? "" : settingsModel ?? ""}
          onChange={(model) => {
            if (editingMeetingModel) setResponseModelDraft(model);
            else setModelNames((previous) => ({ ...previous, [modelProvider]: model }));
          }} />
          {editingMeetingModel && responseModelDraft !== undefined && responseModelDraft.trim() !== (settingsModel ?? "") &&
            <button type="button" disabled={savingOptions} onClick={() => saveOptions({ provider, responseModel: responseModelDraft.trim() || undefined })}>{t("Aplicar modelo a esta reunión", "Apply model to this meeting")}</button>}
        </div>
        {modelProvider !== "ollama" && credentialField("gemini")}
      </SettingsSection>
      <SettingsSection title={t("Publicación privada", "Private publishing")}>
        {credentialField("self_hosted")}
      </SettingsSection>
      {live && (sourceDraft || reconnectSource) && <footer className="settings-source-apply">
        <p className={sourceDraft ? "warning" : "muted-text"} role="status">{busy === t("Cambiando fuentes de audio", "Changing audio sources") ? t("Cambiando fuentes de audio…", "Changing audio sources…")
          : sourceDraft ? t("Cambios de audio sin aplicar", "Unapplied audio changes") : t("Puedes volver a conectar el audio", "You can reconnect audio")}</p>
        {sourceDraft && <button type="button" disabled={Boolean(busy)} onClick={() => { setSourceDraft(undefined); setFailure(""); }}>{t("Descartar cambios", "Discard changes")}</button>}
        <button type="button" className="primary" disabled={invalidRemote || Boolean(busy)} onClick={applySources}>{sourceDraft ? t("Aplicar cambios de audio", "Apply audio changes") : t("Reconectar audio", "Reconnect audio")}</button>
      </footer>}
    </Modal>}
    {profilePdfRemoval && selected && <Modal title={t("Retirar PDF del perfil", "Remove profile PDF")} closeDisabled={Boolean(busy)} close={() => setProfilePdfRemoval(undefined)}>
      <p>{t(`«${profilePdfRemoval.name}» dejará de estar disponible para todas las reuniones de este perfil.`, `“${profilePdfRemoval.name}” will no longer be available to any meeting in this profile.`)}</p>
      <DialogFeedback feedback={deliveryFeedback} busy={busy} />
      <div className="modal-actions">
        <button type="button" data-dialog-focus disabled={Boolean(busy)} onClick={() => setProfilePdfRemoval(undefined)}>{t("Cancelar", "Cancel")}</button>
        <button type="button" className="danger" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Retirando PDF", "Removing PDF"), async () => {
          await commands.removePdf(selected, profilePdfRemoval.id);
          await load(selected);
          setProfilePdfRemoval(undefined);
        })}>{t("Retirar PDF", "Remove PDF")}</button>
      </div>
    </Modal>}
    {modal === "summary" && record && <SummaryReview key={record.meeting.id} record={record} models={modelNames}
      restoreFocusTo={summaryTrigger.current} onClose={() => setModal(undefined)} />}
    {modal === "exports" && exports && <Modal title={t("Entregables de la reunión", "Meeting deliverables")} className="exports-modal" restoreFocusTo={exportsTrigger.current} closeDisabled={Boolean(busy)} close={() => setModal(undefined)}>
      <div className="delivery-toolbar">
        <div className="delivery-tabs" role="tablist" aria-label={t("Entregable", "Deliverable")}>{exportTabs.map((key) => <button type="button" role="tab" id={`delivery-tab-${key}`} aria-controls="delivery-panel" key={key} tabIndex={exportTab === key ? 0 : -1} data-dialog-focus={exportTab === key ? true : undefined}
          aria-selected={exportTab === key} disabled={Boolean(busy)} onKeyDown={(event) => navigateExportTabs(event, key)} onClick={() => setExportTab(key)}>{exportLabels[key]}</button>)}</div>
        <button type="button" className="delivery-raw" aria-pressed={exportRaw} onClick={() => setExportRaw((current) => !current)}>{t("Ver Markdown", "Show Markdown")}</button>
        {live && <div className="delivery-revision"><span>{t("Vista del minuto", "Snapshot at")} {fmt(exports.cutoffMs)}</span><button type="button" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Actualizando vista", "Refreshing snapshot"), async () => {
          setExports(await commands.exports(exports.meetingId));
          setSavedExportPath(undefined);
          setDeliveryFeedback({ text: t("Vista actualizada.", "Snapshot refreshed."), error: false });
        })}>{t("Actualizar vista", "Refresh snapshot")}</button></div>}
      </div>
      {exportRaw ? <pre key={exportTab} role="tabpanel" id="delivery-panel" aria-labelledby={`delivery-tab-${exportTab}`} className="export-preview" tabIndex={0}>{exports.documents[exportTab]}</pre> :
        <article key={exportTab} role="tabpanel" id="delivery-panel" aria-labelledby={`delivery-tab-${exportTab}`} className="summary-preview export-rendered" tabIndex={0}>
          <ReactMarkdown skipHtml disallowedElements={["img"]} components={{ a: ({ href, children, node }) => {
            const prefix = "transcripcion.md#segment-";
            const segment = href?.startsWith(prefix) ? record?.segments.find(({ id }) => id === href.slice(prefix.length)) : undefined;
            if (!segment) return <span>{children}</span>;
            const returnTo = `delivery-citation-${node?.position?.start.offset ?? segment.id}`;
            return <button id={returnTo} type="button" className="summary-citation" onClick={() => setExportExcerpt({ segment, returnTo })}>{children}</button>;
          } }}>{exports.documents[exportTab]}</ReactMarkdown>
        </article>}
      <footer>
        <DialogFeedback feedback={deliveryFeedback} busy={busy} />
        <div className="modal-actions">
          <button type="button" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Copiando Markdown", "Copying Markdown"), async () => {
            await navigator.clipboard.writeText(exports.documents[exportTab]); setDeliveryFeedback({ text: t("Markdown copiado.", "Markdown copied."), error: false });
          })}><Clipboard size={16} aria-hidden="true" /> {t("Copiar Markdown", "Copy Markdown")}</button>
          {savedExportPath && <button type="button" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Abriendo Finder", "Opening Finder"), async () => commands.revealExport(savedExportPath))}><FolderOpen size={16} aria-hidden="true" /> {t("Mostrar en Finder", "Show in Finder")}</button>}
          <button type="button" disabled={Boolean(busy)} onClick={() => { setPublished(""); setDeliveryFeedback(undefined); setModal("publish"); }}>{t("Publicar en servidor privado", "Publish to private server")}</button>
          <button type="button" className="primary" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Exportando", "Exporting"), async () => {
            const dir = await open({ directory: true, title: t("Carpeta de destino", "Destination folder") });
            if (typeof dir !== "string") return;
            const paths = await commands.save(exports.meetingId, dir, exports);
            setSavedExportPath(paths[0]);
            setDeliveryFeedback({ text: t(`Se guardaron ${paths.length} archivos.`, `Saved ${paths.length} files.`), error: false });
          })}><FolderDown size={16} aria-hidden="true" /> {t("Guardar los cuatro", "Save all four")}</button>
        </div>
      </footer>
    </Modal>}
    {exportExcerpt && <TranscriptCitation {...exportExcerpt} returnLabel={t("Volver a entregables", "Back to deliverables")} close={() => setExportExcerpt(undefined)} />}
    {modal === "publish" && <Modal title={t("Publicar en servidor privado", "Publish to private server")} className="publish-modal" closeDisabled={Boolean(busy)} close={() => { if (!busy) { setDeliveryFeedback(undefined); setModal("exports"); } }}>
      <form className="stack" onSubmit={(event) => {
        event.preventDefault();
        if (busy || !server.trim() || !exports) return;
        void runDelivery(t("Publicando reunión", "Publishing meeting"), async () => setPublished(await commands.publish(exports.meetingId, server.trim(), exports)));
      }}>
        <p>{t(`Se publicarán los cuatro archivos de «${record?.meeting.title}».`, `All four files for “${record?.meeting.title}” will be published.`)}</p>
        <ul className="publish-files" aria-label={t("Archivos que se publicarán", "Files to publish")}>{Object.values(exportNames).map((name) => <li key={name}><code>{name}</code></li>)}</ul>
        <label>{t("Dirección del servidor", "Server URL")}<input data-dialog-focus type="url" required value={server} disabled={Boolean(busy)} onChange={(event) => { setServer(event.target.value); setPublished(""); setDeliveryFeedback(undefined); }} /></label>
        <p className="muted-text">{t("Quienes tengan la credencial de lectura del servidor podrán abrir esta reunión y el resto del archivo.", "Anyone with the server’s read credential can open this meeting and the rest of the archive.")}</p>
        {published && <div className="publish-link"><label>{t("Enlace de la reunión", "Meeting link")}<input readOnly value={published} onFocus={(event) => event.currentTarget.select()} /></label><button type="button" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Copiando enlace", "Copying link"), async () => { await navigator.clipboard.writeText(published); setDeliveryFeedback({ text: t("Enlace copiado.", "Link copied."), error: false }); })}><Clipboard size={16} aria-hidden="true" /> {t("Copiar enlace", "Copy link")}</button></div>}
        <DialogFeedback feedback={deliveryFeedback} busy={busy} />
        <div className="modal-actions"><button type="button" disabled={Boolean(busy)} onClick={() => { setDeliveryFeedback(undefined); setModal("exports"); }}><ArrowLeft size={15} aria-hidden="true" /> {t("Volver a entregables", "Back to deliverables")}</button><button type="submit" className="primary" disabled={Boolean(busy) || !server.trim()}>{t("Publicar reunión", "Publish meeting")}</button></div>
      </form>
    </Modal>}
    {preview && <Modal title={preview.title} className="preview-modal" close={() => { if (!busy) setPreview(undefined); }}>
      {preview.citation && <div className="local-citation-meta">
        <p>{preview.citation.data.path} · {sourceLines(preview.citation.data.startLine, preview.citation.data.endLine, t)}</p>
        {preview.citation.data.heading && <p>{preview.citation.data.heading}{preview.citation.data.block && ` · ^${preview.citation.data.block}`}</p>}
        {preview.citation.data.dirty ? <p>{t("Cambios locales", "Local changes")}</p> : preview.citation.data.commit && <p>Commit <code>{preview.citation.data.commit.slice(0, 12)}</code></p>}
        {preview.citation.data.changed && <p className="warning" role="status">{t("La fuente cambió desde la consulta.", "The source has changed since the request.")}</p>}
      </div>}
      {preview.image ? <img className="screenshot" src={preview.image} alt={t("Vista previa de la pantalla seleccionada", "Preview of the selected screen")} /> : <pre className={`export-preview ${preview.citation?.kind === "git" ? "" : "text-preview"}`} tabIndex={0} aria-label={preview.title}>{preview.text}</pre>}
      {preview.citation && <div className="modal-actions">
        <button type="button" onClick={() => void actOnCitation(preview.citation!, "copy")}><Clipboard size={15} aria-hidden="true" /> {t("Copiar ruta y línea", "Copy path and line")}</button>
        <button type="button" onClick={() => void actOnCitation(preview.citation!, "open")}><ExternalLink size={15} aria-hidden="true" /> {t("Abrir archivo original", "Open original file")}</button>
        {preview.citation.feedback && <p className={preview.citation.feedback.error ? "warning" : "muted-text"} role={preview.citation.feedback.error ? "alert" : "status"}>{preview.citation.feedback.text}</p>}
      </div>}
      {preview.attachment && selected && <>
        {preview.attachment.text ? <details className="capture-text"><summary>{t("Texto reconocido", "Recognized text")}</summary><pre className="text-preview">{preview.attachment.text}</pre></details> :
          <p className="muted-text">{preview.attachment.ocrError ?? (preview.attachment.legacy ? t("Captura guardada antes de incluir el OCR.", "This screenshot was saved before text recognition was available.") : t("No se detectó texto en la captura.", "No text detected in the screenshot."))}</p>}
        {preview.attachment.text && <label className="check"><input type="checkbox" checked={preview.attachment.allowGemini} disabled={Boolean(busy)} onChange={(event) => {
          const current = preview.attachment!;
          const allow = event.target.checked;
          void runDelivery(t("Guardando permiso de captura", "Saving screenshot permission"), async () => {
            await commands.setScreenshotConsent(selected, current.id, allow);
            const updated = { ...current, allowGemini: allow };
            setScreenshot(updated);
            setPreview((existing) => existing?.attachment?.id === current.id ? { ...existing, attachment: updated } : existing);
          });
        }} /> {t("Permitir el envío del texto al proveedor remoto", "Allow sending the text to the remote provider")}</label>}
        {(preview.attachment.legacy || preview.attachment.ocrError) && <div className="modal-actions"><button type="button" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Reconociendo captura", "Recognizing screenshot text"), async () => {
          const current = preview.attachment!;
          const updated = await commands.attachScreenshot(selected, current.preview, current.id);
          setScreenshot(updated); showAttachedScreenshot(updated);
        })}>{t("Reconocer texto", "Recognize text")}</button></div>}
        <DialogFeedback feedback={deliveryFeedback} busy={busy} />
      </>}
      {preview.pending && <>{screenshot && <p className="muted-text">{t("La nueva captura sustituirá a la adjunta.", "The new screenshot will replace the attached one.")}</p>}<DialogFeedback feedback={deliveryFeedback} busy={busy} /><div className="modal-actions"><button type="button" disabled={Boolean(busy)} onClick={() => setPreview(undefined)}>{t("Descartar", "Discard")}</button><button type="button" className="primary" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Adjuntando captura", "Attaching screenshot"), async () => {
        const attached = await commands.attachScreenshot(selected!, preview.image!, screenshot?.id, preview.observedAt);
        setScreenshot(attached); setPreview(undefined);
      })}>{screenshot ? t("Reemplazar captura", "Replace screenshot") : t("Adjuntar a esta reunión", "Attach to this meeting")}</button></div></>}
    </Modal>}
    {review && record && <ReviewForm segment={review} all={record.segments} close={() => setReview(undefined)} onSave={async (change) => { await commands.review(selected!, review.id, change); await load(selected!); }} />}
  </main>;
}

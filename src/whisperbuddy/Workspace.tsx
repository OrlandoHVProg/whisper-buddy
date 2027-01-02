import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent, type MouseEvent } from "react";
import { useUpdates, UpdateDialog, UpdateNotice } from "./Updates";
import { SettingsDialog, SessionSettings, MeetingShortcuts } from "./SettingsDialog";
import ReactMarkdown from "react-markdown";
import { isTauri } from "@tauri-apps/api/core";
import { currentMonitor, getCurrentWindow, LogicalPosition, LogicalSize } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import type { ExportSnapshot, FileFocus, Screenshot, ReminderReference, UndecidedSource } from "./api";
import { ArrowLeft, Bookmark, CalendarDays, CalendarPlus, ChevronRight, Circle, Clipboard, ExternalLink, FileText, FolderDown, FolderOpen, ListChecks, Maximize2, MessageSquare, MessageSquareReply, Play, Plus, Search, Send, Settings2, Shield, Square, SquarePen, Trash2, X } from "lucide-react";
import { commands, on, type Answer, type CalendarEvent, type Caption, type CaptionEvent, type CaptureOptions, type CaptureStatus, type Device, type Download, type Exports, type GeminiAccess, type LocalGeminiStatus, type LocalSourceKind, type Meeting, type MeetingOptions, type MeetingRecord, type Provider, type ResolvedCitation, type ResponseLength, type Review, type Segment, type Source, type ScreenshotInfo } from "./api";
import { AutoAnswer, autoAnswerClock } from "./autoAnswer";
import { assistanceRoute, holdQuestion, replyTarget, turnInstruction, type DeferredTurn, type TurnAction, type Unattended } from "./liveAssistance";
import { AnswerText } from "./AnswerText";
import { ConsultedFiles, NextQuestionFiles } from "./ConsultedFiles";
import { eligibleSource, focusForQuestion, updateFileFocus, type FocusOption } from "./fileFocus";
import { PinAnswer } from "./PinnedAnswers";
import { Brand } from "./BrandIcon";
import { customTitlebar, useMainTitlebar } from "./WindowControls";
import { WhisperDevLink } from "./WhisperDevLink";
import { CalendarPicker } from "./CalendarPicker";
import { GeminiLocalStorageSetting } from "./GeminiLocalStorageSetting";
import { DialogFeedback, Modal, TranscriptCitation, type Feedback } from "./Dialog";
import { useI18n, type Translate } from "./i18n";
import { ReviewForm, statusLabels, displaySpeaker } from "./ReviewForm";
import { EvidenceSearch, FirstMeeting, SeriesAgenda, SessionDetails, useLibraryCounts } from "./Library";
import { asksToReadAhead, canReadAhead, leftOut, notesModels, validResponseModel, verifyCaptureSources } from "./setupPolicy";
import { RecordingControls } from "./RecordingControls";
import { uncitedDurations } from "./review";
import { AudioProbe } from "./AudioProbe";
import { TicketCopy } from "./TicketCopy";
import { SummaryReview } from "./SummaryReview";
import { PrivateNotesButton, PrivateNotesDialog, usePrivateNotes } from "./PrivateNotes";
import { AudioTrack, LiveSession, toggleLivePanel, type LivePanel } from "./LiveSession";
import { applyConfirmedTurn, createLiveTracks } from "./liveCapture";
import { countLocalSources, localOnly, localSourceAvailability, localSourceName, MeetingLocalSources, useMeetingLocalSources, WholeFilesRequest } from "./LocalSources";
import { effectiveTranscriptionLanguage, validateCaptureSource, CaptureModelDownload, CaptureModelOptions, NotesModelSelect, ResponseModelSetting, SessionSetup, captureModelFor, captureModels, alternateFlashLite, modelDefaults, notesModelDetail, modelDownloadActive, providerLabel, providers, transcriptionLanguageLabel, type CaptureModel, type SessionDraft } from "./SessionSetup";

type ConfigurableProvider = Exclude<Provider, "demo">;
const responseLengthLabels = (t: Translate): Record<ResponseLength, string> => ({
  brief: t("Breve", "Brief"), standard: t("Estándar", "Standard"), detailed: t("Detallada", "Detailed"),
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
  sessionModels?: Record<string, Partial<Record<Provider, string>>>;
  notesModel?: string;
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
function answerWarnings(answer: Answer, t: Translate, sourceChanged?: boolean) {
  const durations = answer.proposal || answer.uncited || sourceChanged
    ? [] : uncitedDurations(answer.text, answer.sources).slice(0, 3);
  const missing: string[] = [];
  if (answer.comparison && answer.contextByKind && !answer.uncited) {
    for (const kind of ["transcript", "obsidian", "git"] as const) {
      if (!answer.contextByKind[kind] || answer.sources.some((source) => source.kind === kind)) continue;
      missing.push(kind === "transcript" ? t("conversación", "conversation")
        : kind === "obsidian" ? t("notas", "notes") : t("repositorio", "repository"));
    }
  }
  return [
    missing.length > 0 && t(`Fuentes sin citar · ${missing.join(", ")}`, `Uncited sources · ${missing.join(", ")}`),
    durations.length > 0 && t(`Comprueba el plazo. No aparece en las citas · ${durations.join(", ")}`,
      `Check the duration. Not found in the citations · ${durations.join(", ")}`),
    sourceChanged && t("La fuente cambió. Comprueba la cita antes de usar esta respuesta.", "The source changed. Check the citation before using this answer."),
    answer.uncited && t("Sin cita verificable. Contrasta el dato antes de usarlo.", "No verifiable citation. Check the claim before relying on it."),
    answer.notesOnly && !answer.uncited && t("Solo cita tus notas. No se ha comprobado en el código.", "It only cites your notes. It was not checked against the code."),
    answer.truncated && t("El modelo llegó a su límite y la respuesta quedó cortada.", "The model reached its limit and cut the answer short."),
    (answer.localSearchTimedOut || answer.localSearchFailed) && t("Búsqueda local incompleta.", "Local search incomplete."),
  ].filter((warning): warning is string => Boolean(warning));
}

function sentContext({ transcript, pdf, screenshot = 0, obsidian, git }: NonNullable<Answer["contextByKind"]>, t: Translate) {
  const counts = [
    [transcript, t("turno", "turn"), t("turnos", "turns")],
    [pdf, t("página de PDF", "PDF page"), t("páginas de PDF", "PDF pages")],
    [screenshot, t("extracto de captura", "screenshot excerpt"), t("extractos de capturas", "screenshot excerpts")],
    [obsidian, t("fragmento de nota", "note passage"), t("fragmentos de notas", "note passages")],
    [git, t("fragmento de repositorio", "repository passage"), t("fragmentos de repositorios", "repository passages")],
  ] as const;
  const groups = counts.filter(([count]) => count > 0)
    .map(([count, singular, plural]) => `${count} ${count === 1 ? singular : plural}`);
  return groups.length ? `${t("Contexto enviado", "Context sent")} · ${groups.join(" · ")}` : t("Sin extractos enviados", "No excerpts sent");
}

interface Suggestion {
  id: string;
  sourceChanged?: boolean;
  reviewPinned?: boolean;
  focusSegmentId?: string;
  question: string;
  automatic: boolean;
  reply?: boolean;
  text: string;
  answer?: Answer;
  createdAt?: string;
  error?: string;
  pending: boolean;
  arrived?: boolean;
  usedFileFocus?: boolean;
  failedFlashModel?: string;
  retryContext?: { question: string; focusSegmentId?: string; focusedQuestion?: boolean; turnAction?: "clarify" | "compare"; previousReplyId?: string; retryOf?: string };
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

export function Workspace() {
  const { locale, language: uiLanguage, preference, setPreference, t } = useI18n();
  const statuses = statusLabels(t);
  const responseLengths = responseLengthLabels(t);
  const exportLabels = deliveryLabels(t);
  const [preferences] = useState(readPreferences);
  const [meetings, setMeetings] = useState<Meeting[]>([]);
  const [libraryState, setLibraryState] = useState<"loading" | "ready" | "error">("loading");
  const [record, setRecord] = useState<MeetingRecord>();
  const updates = useUpdates();
  const [modal, setModal] = useState<"updates" | "new" | "settings" | "exports" | "calendar" | "publish" | "local-sources" | "whole-files" | "private-notes" | "delete" | "summary">();
  const [sourcesOpen, setSourcesOpen] = useState(false);
  const [undecided, setUndecided] = useState<UndecidedSource[]>([]);
  const wholeFilesAsked = useRef(false);
  const [deleteTarget, setDeleteTarget] = useState<Meeting>();
  const [setup, setSetup] = useState<SessionDraft>();
  const [reminders, setReminders] = useState<ReminderReference[]>([]);
  const [setupStep, setSetupStep] = useState<1 | 2>(1);
  const setupBaseline = useRef<string>();
  const [setupExit, setSetupExit] = useState<{ meeting?: Meeting }>();
  const [calendarFromSetup, setCalendarFromSetup] = useState(false);
  const [libraryMode, setLibraryMode] = useState("meetings");
  const [marked, setMarked] = useState<string[]>([]);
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
  const [sessionModels, setSessionModels] = useState<NonNullable<Preferences["sessionModels"]>>(preferences.sessionModels ?? {});
  const [notesModel, setNotesModel] = useState(preferences.notesModel && preferences.notesModel in notesModels ? preferences.notesModel : undefined);
  const [meetingOptions, setMeetingOptions] = useState(defaultMeetingOptions);
  /** What a save in progress changes. No other option can change meanwhile, but only `answers` makes the questions wait. */
  const [optionsSaving, setOptionsSaving] = useState<"answers" | "notes">();
  const optionsWrite = useRef<typeof optionsSaving>();
  const savingOptions = Boolean(optionsSaving);
  const answersWait = optionsSaving === "answers";
  const [failedAudioGrant, setFailedAudioGrant] = useState<boolean>();
  const [responseModelDraft, setResponseModelDraft] = useState<string>();
  const [providerFailure, setProviderFailure] = useState("");
  const [providerUnavailable, setProviderUnavailable] = useState(false);
  const assistantOptions = useRef<HTMLDetailsElement>(null);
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
  const [fileChoices, setFileChoices] = useState<FileFocus[]>([]);
  const [drafts, setDrafts] = useState<Suggestion[]>([]);
  const [readingFrom, setReadingFrom] = useState<string>();
  const [unattended, setUnattended] = useState<Unattended[]>([]);
  const [waiting, setWaiting] = useState<DeferredTurn>();
  const waitingRef = useRef<DeferredTurn>();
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
  const [screenshots, setScreenshots] = useState<ScreenshotInfo[]>();
  const [replaceScreen, setReplaceScreen] = useState("");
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
  const lastFloatingPanel = useRef<LivePanel>("split");
  const appliedWindow = useRef(false);
  const focusOnExpand = useRef(false);
  const windowOperations = useRef(Promise.resolve());
  const latestWindowChange = useRef(0);
  const shortcutActions = useRef<((event: KeyboardEvent) => void)>();
  const answerLatest = useRef<(meetingId: string, action?: TurnAction) => void>();
  const captureForMeeting = useRef<(meetingId: string) => void>();
  const pickingScreen = useRef(false);
  const activeMeeting = useRef<string>();
  const stopping = useRef(false);
  const currentId = useRef("");
  const currentAuto = useRef(false);
  const autoCaptureStartedMs = useRef<number>();
  const request = useRef<{ id: string; automatic: boolean; focusSegmentId?: string; text: string }>();
  const askRef = useRef<(text: string, automatic: boolean, focusSegmentId?: string) => void>(() => {});
  const loadingTurns = useRef<{ meetingId: string; confirmed: Map<string, Segment> }>();
  const finishTimer = useRef<ReturnType<typeof setTimeout>>();
  const [confirmFinish, setConfirmFinish] = useState(false);
  function rememberUnattended(text: string, id: string) {
    setUnattended((previous) => holdQuestion(previous, { text, id }));
    setChatActivity(true);
  }
  function waitForTurn(target?: DeferredTurn) {
    waitingRef.current = target;
    setWaiting(target);
  }
  const automaton = useRef<AutoAnswer>();
  if (!automaton.current) automaton.current = new AutoAnswer((text, segmentId) => askRef.current(text, true, segmentId), () => {
    if (request.current?.automatic) {
      const id = request.current.id;
      request.current = undefined;
      void commands.cancel(id).catch(() => {});
      setDrafts((previous) => previous.filter((draft) => draft.id !== id));
    }
  }, 1_000, rememberUnattended);

  const selected = record?.meeting.id;
  const libraryStats = useLibraryCounts(meetings, selected);
  const provider = selected ? meetingOptions.provider ?? "ollama" : defaultProvider;
  const responseModel = selected ? meetingOptions.responseModel : modelNames[provider];
  const editingMeetingModel = Boolean(selected && modelProvider === provider);
  const settingsModel = editingMeetingModel ? responseModel : modelNames[modelProvider];
  const audioConsent = Boolean(selected && meetingOptions.audioConsent && failedAudioGrant === undefined);
  const auto = Boolean(selected && !record?.meeting.endedAt && meetingOptions.autoAnswer);
  const { sources: localSources, listError: localSourceError } = useMeetingLocalSources(selected, sourceRevision, modal === "local-sources");
  const focusSources = localSourceError ? undefined : localSources;
  const keepsBack = Boolean(record && record.meeting.id === selected && canReadAhead(record.meeting.profile, provider));
  const privateNotes = usePrivateNotes(keepsBack ? selected : undefined, sourcesOpen || modal === "private-notes",
    record?.documents, localSources, meetingOptions.readAhead, meetingOptions.notesModel);
  const selectedFlash = responseModel?.trim() || modelDefaults.gemini_flash;
  const canFocusFiles = provider === "gemini_flash" && responseLength === "standard"
    && [modelDefaults.gemini_flash, alternateFlashLite].includes(selectedFlash) && record?.meeting.brief == null;
  const filesBlocked = fileChoices.length > 0 && (!canFocusFiles || fileChoices.some((entry) => !eligibleSource(entry, focusSources)));
  useEffect(() => { setFileChoices([]); }, [selected, provider, responseModel, responseLength, sourceRevision]);
  function chooseFile(file: Pick<FileFocus, "sourceId" | "path">, option: FocusOption) {
    if (option !== "normal" && (!canFocusFiles || !eligibleSource(file, focusSources))) return;
    setFileChoices((current) => updateFileFocus(current, file, option));
  }
  const localSourceCount = localSources && !localSourceError ? countLocalSources(localSources) : undefined;
  const attachmentCount = record && localSourceCount !== undefined && screenshots !== undefined
    ? record.documents.length + localSourceCount + screenshots.length
    : undefined;
  const searchQuery = query.trim();
  activeMeeting.current = stopping.current ? undefined : active;
  const language = record?.meeting.language ?? "auto";
  const captureModel = captureModelFor(selected ? meetingOptions.captureModel ?? "" : capture.model, language);
  const sourceSelection = active && active === selected ? sourceDraft ?? capture : capture;
  const defaultInput = devices.inputs.find((device) => device.is_default);
  const defaultOutput = devices.outputs.find((device) => device.is_default);
  const selectedMic = (sourceSelection.micDevice === "default" ? defaultInput?.id : sourceSelection.micDevice) ?? "default";
  const invalidRemote = sourceSelection.systemIsInput && (!sourceSelection.systemDevice || sourceSelection.systemDevice === selectedMic);
  const reconnectSource = useSyncExternalStore(liveTracks.subscribe, liveTracks.hasMissingSignal);
  const missingConsent = provider === "gemini_live" && !audioConsent;
  const blockedReason = missingConsent ? t("Falta permiso de audio", "Audio permission needed")
    : providerUnavailable ? t("Proveedor no disponible", "Provider unavailable")
    : active && provider.startsWith("gemini_") && !providerKeyReady ? t("Comprobando clave", "Checking key")
    : answersWait ? t("Guardando ajustes", "Saving settings") : undefined;
  currentAuto.current = auto && !muted && !blockedReason && Boolean(selected && selected === activeMeeting.current);
  autoCaptureStartedMs.current = currentAuto.current && !reconnectSource
    ? autoAnswerClock(provider, record?.meeting.captureStartedMs) : undefined;
  const report = useCallback((error: unknown) => setFailure(errorText(error)), []);
  const titlebar = useMainTitlebar(compact, report);
  const requestLatestReply = useCallback((meetingId: string) => {
    answerLatest.current?.(meetingId);
  }, []);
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
      localStorage.setItem(preferencesKey, JSON.stringify({ capture: savedCapture, provider: defaultProvider, models: modelNames, sessionModels, notesModel, responseLength, server, overlayOpacity, expandedLibrarySeries }));
    } catch {
      // Preferences remain available during this run if the storage is unavailable.
    }
  }, [capture, defaultProvider, modelNames, sessionModels, notesModel, responseLength, server, overlayOpacity, expandedLibrarySeries]);

  useEffect(() => {
    setProviderFailure("");
    setProviderUnavailable(false);
    setProviderKeyReady(false);
    if (!selected || active !== selected) return;
    const revision = ++providerCheckRevision.current;
    const current = () => providerCheckRevision.current === revision && currentId.current === selected;
    void commands.prepareProvider(provider, responseModel, selected).then(() => {
      if (current() && (provider === "gemini_flash" || provider === "gemini_live")) setProviderKeyReady(true);
    }).catch((error) => {
      if (current()) {
        setProviderUnavailable(true);
        setProviderFailure(errorText(error));
      }
    });
    return () => { providerCheckRevision.current++; };
  }, [active, selected, provider, responseModel, meetingOptions.readAhead, providerCheckAttempt]);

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

  // Looked up each time the library is free, because a meeting can answer for some of them. Nothing
  // changes without an answer, so a failure waits for the next time.
  const libraryIdle = libraryState === "ready" && !record && !active && !modal && !preview && !busy && !modelDownloadActive(download);
  useEffect(() => {
    if (!libraryIdle || wholeFilesAsked.current) return;
    let current = true;
    void commands.undecidedLocalSources().then((sources) => {
      if (!current) return;
      wholeFilesAsked.current = true;
      if (!sources.length) return;
      setUndecided(sources);
      setModal("whole-files");
    }, () => {});
    return () => { current = false; };
  }, [libraryIdle]);

  useEffect(() => setSourceDraft(undefined), [active]);

  useEffect(() => {
    void list().catch(report);
    void updateModels().catch(report);
    void commands.devices().then(setDevices).catch(report);
    const unlisten = [
      on<CaptureStatus>("wb-capture", (status) => {
        if (status.meetingId !== currentId.current) return;
        if (status.channel === "system") {
          automaton.current?.liveLevel(autoCaptureStartedMs.current && status.state === "live" && !status.transcription
            ? status.level : undefined);
        }
        const interrupted = status.transcription?.state === "failed"
          && liveTracks.get(status.channel)?.transcription?.state !== "failed";
        liveTracks.update(status);
        if (interrupted) setCaptions((previous) => Object.fromEntries(
          Object.entries(previous).filter(([, caption]) => caption.channel !== status.channel)));
      }),
      on<{ meetingId: string }>("wb-gap", ({ meetingId }) => {
        if (meetingId !== currentId.current) return;
        automaton.current?.liveLevel();
        void load(meetingId).catch(report);
      }),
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
        if (currentAuto.current && optionsWrite.current !== "answers" && meetingId === activeMeeting.current && segment.text.trim()) {
          const recorded = confirmed?.id === segment.id && confirmed.endMs === segment.endMs;
          automaton.current?.feed(segment, isFinal, recorded ? autoCaptureStartedMs.current : undefined);
        }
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

  // The native panel changes size after React has switched views. Follow the
  // latest turn through reflow only when the user was already following it.
  useEffect(() => {
    const pane = feed.current;
    if (!active || active !== selected || !bottom || query || !pane) return;
    const observer = new ResizeObserver(() => {
      if (pane.clientHeight) pane.scrollTop = pane.scrollHeight;
    });
    observer.observe(pane);
    return () => observer.disconnect();
  }, [active, selected, bottom, query]);

  useEffect(() => {
    if (!focus) return;
    const turn = document.getElementById(`segment-${focus.id}`);
    turn?.scrollIntoView({ block: "center" });
    turn?.focus({ preventScroll: true });
  }, [focus]);

  useEffect(() => {
    if (!currentAuto.current) automaton.current?.reset();
  }, [selected, active, auto, muted, blockedReason]);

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
          if (!customTitlebar) await window.setDecorations(true);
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
            if (!customTitlebar) await window.setDecorations(false);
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
    lastFloatingPanel.current = "split";
    automaton.current?.reset();
    waitForTurn();
    setReadingFrom(undefined);
    setUnattended([]);
    if (request.current) void commands.cancel(request.current.id).catch(() => {});
    request.current = undefined;
    currentId.current = meeting.id;
    setFileChoices([]);
    setCaptions({}); setDrafts([]); liveTracks.reset(); setFocus(undefined); setQuery(""); setBottom(true);
    setCitationReturn(undefined); setHistoryAssistant(false);
    // What was chosen while preparing the meeting applies again when it is reopened.
    setMeetingOptions({ ...defaultMeetingOptions, ...meeting.options });
    setMuted(false); setFailedAudioGrant(undefined); setResponseModelDraft(undefined);
    setConfirmFinish(false); setScreenshots(undefined); setPreview(undefined); setPanel("split"); setCompact(false);
    setOverlayPinned(true); setShowExcerpt(true); setChatActivity(false);
    setMarked([]);
    setRecord({ meeting, segments: [], gaps: [], documents: [] });
    await load(meeting.id);
    await Promise.all([
      commands.markedTurns(meeting.id).then((ids) => {
        if (currentId.current === meeting.id) setMarked(ids);
      }).catch((error) => { if (currentId.current === meeting.id) report(error); }),
      commands.screenshots(meeting.id).then((attached) => {
        if (currentId.current === meeting.id) setScreenshots(attached);
      }).catch((error) => { if (currentId.current === meeting.id) report(error); }),
      commands.answers(meeting.id).then((answers) => {
        if (currentId.current !== meeting.id) return;
        setDrafts((current) => {
          const liveIds = new Set(current.map(({ id }) => id));
          const saved = answers.filter(({ id, answer }) => !liveIds.has(id) && answer.automaticOutcome !== "ignored").map((entry) => ({
            id: entry.id, question: entry.question, automatic: entry.automatic,
            sourceChanged: entry.sourceChanged, reviewPinned: entry.reviewPinned, focusSegmentId: entry.focusSegmentId ?? undefined,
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
      provider: defaultProvider, model: modelNames[defaultProvider] ?? "", auto: false, retainAudio: false, models: modelNames,
      audioConsent: false, notesModel, pdfPaths: [], localSources: [], ...values,
    };
    setupBaseline.current = JSON.stringify([draft, event]);
    setSetup(draft);
    setReminders([]);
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
        captureModelManual: true, captureModel: previous.meeting.options?.captureModel ?? captureModelFor("", previous.meeting.language ?? "auto"),
        provider: previous.meeting.options?.provider ?? "ollama", model: previous.meeting.options?.responseModel ?? "",
        notesModel: previous.meeting.options?.notesModel ?? notesModel,
        localSources: sources.filter((source) => source.scope.kind === "meeting" && source.scope.id === meeting.id)
          .map(({ kind, path, allowGemini, wholeFiles }) => ({ kind, path, scope: "meeting", ...localOnly, previously: { allowGemini, wholeFiles } })),
        // Repeat the files that session used, not everything saved to the profile since.
        includedSourceIds: sources.filter((source) => source.scope.kind === "profile").map(({ id }) => id),
        includedDocumentIds: previous.documents.filter((document) => document.meetingId !== meeting.id).map(({ id }) => id),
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
    if (reminders.length || JSON.stringify([setup, selectedEvent]) !== setupBaseline.current) setSetupExit({ meeting });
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
      setSessionModels((models) => {
        const { [target.id]: removed, ...rest } = models;
        return rest;
      });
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

  function newMeeting(start = false) {
    if (!setup || !setup.title.trim()) return;
    const draft = setup;
    void run(t("Creando reunión", "Creating meeting"), async () => {
      const model = captureModelFor(draft.captureModel, draft.language);
      if (start) preflight(model);
      // Extract all files first so a failed PDF leaves the setup editable.
      const attachments = await Promise.all(draft.pdfPaths.map(async (path) => {
        const name = path.split(/[\\/]/).pop() ?? t("Documento PDF", "PDF document");
        const pages = await commands.pdf(path);
        if (!pages.some((page) => page.text.trim())) {
          setSetupStep(1);
          throw new Error(t(`El PDF «${name}» no contiene texto que se pueda indexar.`, `The PDF “${name}” has no text to index.`));
        }
        return { name, pages, path };
      }));
      // Read the profile again: a file saved to it after this form opened stays out too.
      const [profileSources, profileDocuments] = await Promise.all([
        commands.localSources({ profile: draft.profile }), commands.profileDocuments(draft.profile),
      ]);
      const created = await commands.create({
        title: draft.title.trim(), profile: draft.profile, language: draft.language, brief: draft.brief.trim() || undefined,
        calendarEvent: selectedEvent ? JSON.stringify(selectedEvent) : undefined,
        geminiDocumentIds: draft.geminiDocumentIds, excludedDocumentIds: leftOut(profileDocuments, draft.includedDocumentIds),
        excludedSourceIds: leftOut(profileSources, draft.includedSourceIds), reminders: reminders.length ? reminders : undefined,
        options: {
          captureModel: model,
          provider: draft.provider, responseModel: draft.model.trim() || undefined,
          autoAnswer: draft.auto, retainAudio: draft.retainAudio,
          audioConsent: draft.provider === "gemini_live" && draft.audioConsent,
          readAhead: asksToReadAhead(draft, [...profileSources.filter(({ id }) => draft.includedSourceIds?.includes(id)), ...draft.localSources])
            && draft.readAhead,
          notesModel: draft.notesModel,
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
      for (const { name, pages, path } of attachments) {
        try {
          const doc = await commands.addPdf(name, pages, created.id);
          if (draft.geminiPdfPaths?.includes(path)) await commands.setDocumentConsent(created.id, doc.id, true);
        }
        catch (error) { failed.push(`${name} (${errorText(error)})`); }
      }
      if (attachments.length) await load(created.id);
      for (const { kind, path, allowGemini, wholeFiles, scope } of draft.localSources) {
        try {
          await commands.linkLocalSource({ kind, path, allowGemini, wholeFiles, ...(scope === "meeting" ? { meetingId: created.id } : { profile: draft.profile, currentMeetingId: created.id }) });
        } catch (error) { failed.push(`${localSourceName(path)} (${errorText(error)})`); }
      }
      if (draft.localSources.length) setSourceRevision((value) => value + 1);
      if (failed.length) throw new Error(`${t("Revisa estas fuentes desde la reunión.", "Review these sources in the meeting.")} ${failed.join(", ")}`);
      if (start && currentId.current === created.id) await beginCapture(created.id, model, draft.retainAudio);
    });
  }

  function preflight(model: CaptureModel) {
    const problem = validateCaptureSource(capture, t, defaultInput?.id);
    if (problem) throw new Error(problem);
    if (!readyModels.includes(model)) {
      throw new Error(t(`Descarga ${captureModels[model].label} para iniciar la captura.`, `Download ${captureModels[model].label} to start capture.`));
    }
  }

  async function beginCapture(id: string, model: CaptureModel, retainAudio: boolean) {
    await verifyCaptureSources(capture, t, processes.find(({ pid }) => pid === capture.processId)?.name);
    if (currentId.current !== id) return;
    const shortcut = await commands.start(id, { ...capture, model, retainAudio });
    stopping.current = false;
    setGlobalShortcut(shortcut?.globalShortcut ?? false);
    setScreenshotShortcut(shortcut?.screenshotShortcut ?? false);
    const errors = [shortcut?.shortcutError, shortcut?.screenshotShortcutError].filter(Boolean);
    if (errors.length) setNotice(errors.join(" "));
    setActive(id);
    setPanel("split");
    await load(id);
  }

  function startCapture() {
    if (!selected || optionsWrite.current === "answers") return;
    void run(t("Iniciando captura", "Starting capture"), async () => {
      preflight(captureModel);
      await beginCapture(selected, captureModel, meetingOptions.retainAudio);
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
    // Who reads the notes changes nothing of an answer in progress or of the queued turns.
    const changesAnswers = Object.keys(change).some((option) => option !== "notesModel");
    if (changesAnswers) {
      // Drop queued turns synchronously, before a saved provider can receive an older request.
      currentAuto.current = false;
      automaton.current?.reset();
      waitForTurn();
    }
    optionsWrite.current = changesAnswers ? "answers" : "notes";
    setOptionsSaving(optionsWrite.current);
    setFailure("");
    void commands.setMeetingOptions(meetingId, next).then((saved) => {
      setMeetings((items) => items.map((meeting) => meeting.id === meetingId ? { ...meeting, options: saved } : meeting));
      if (currentId.current !== meetingId) return;
      if (changingProvider || changingModel) {
        setSessionModels((models) => ({
          ...models,
          [meetingId]: {
            ...models[meetingId], [provider]: responseModel ?? "",
            [saved.provider ?? provider]: saved.responseModel ?? "",
          },
        }));
      }
      setMeetingOptions(saved);
      setRecord((entry) => entry?.meeting.id === meetingId ? { ...entry, meeting: { ...entry.meeting, options: saved } } : entry);
      if (change.audioConsent !== undefined || changingProvider) setFailedAudioGrant(undefined);
      if (change.autoAnswer) setMuted(false);
      // Without a capture, the notes are read when it starts.
      if (change.notesModel && activeMeeting.current === meetingId) void commands.readPrivateNotes(meetingId, false).catch(() => {});
    }).catch((error) => {
      if (currentId.current !== meetingId) return;
      if (changingProvider || changingModel) setProviderCheckAttempt((value) => value + 1);
      if (changingProvider || change.audioConsent === undefined) report(error);
      if (provider === "gemini_live" && change.audioConsent === false || !changingProvider && change.audioConsent === true) {
        setFailedAudioGrant(change.audioConsent);
      }
    }).finally(() => {
      optionsWrite.current = undefined;
      setOptionsSaving(undefined);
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
    stopping.current = true;
    activeMeeting.current = undefined;
    currentAuto.current = false;
    automaton.current?.reset();
    waitForTurn();
    if (request.current && provider === "gemini_live") {
      const { id } = request.current;
      request.current = undefined;
      void commands.cancel(id).catch(() => {});
      setDrafts((items) => items.map((item) => item.id === id
        ? { ...item, text: "", pending: false, error: t("Consulta Live cancelada al detener el audio.", "Live request canceled when audio stopped.") }
        : item));
    }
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

  async function markTurn(id: string, value: boolean) {
    if (!selected) return;
    await commands.markTurn(selected, id, value);
    if (selected === currentId.current) setMarked(ids =>
      value ? [...new Set([...ids, id])] : ids.filter(other => other !== id)
    );
  }

  async function saveReview(segment: Segment, change: Review) {
    if (!selected) return;
    await commands.review(selected, segment.id, change);
    if (currentId.current !== selected) return;
    invalidateChangedAnswers(segment.id);
    if (change.supersedesId) invalidateChangedAnswers(change.supersedesId);
    if (change.undoSupersession && segment.supersedesId) invalidateChangedAnswers(segment.supersedesId);
    await load(selected);
    setSourceRevision((revision) => revision + 1);
  }

  async function prepareDelivery(trigger: HTMLButtonElement | null) {
    if (!selected) return;
    const snapshot = await commands.exports(selected);
    if (currentId.current !== selected) return;
    exportsTrigger.current = trigger;
    setExports(snapshot);
    setSavedExportPath(undefined);
    setDeliveryFeedback(undefined);
    setExportTab(!record?.meeting.endedAt ? "transcript" : record.meeting.profile === "interview" ? "brief" : "minutes");
    setExportRaw(false);
    setModal("exports");
  }

  function showExports(event: MouseEvent<HTMLButtonElement>) {
    const trigger = event.currentTarget;
    void run(t("Preparando archivos", "Preparing files"), () => prepareDelivery(trigger));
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
        setReplaceScreen("");
        setPreview({ title: t("Vista previa de la captura", "Screenshot preview"), image, pending: true, observedAt: Date.now() });
      }
    }).finally(() => { pickingScreen.current = false; });
  }

  async function refreshScreenshots(id: string) {
    const items = await commands.screenshots(id);
    if (currentId.current === id) {
      setScreenshots(items);
      setSourceRevision((revision) => revision + 1);
    }
  }

  function showAttachedScreenshot(attached: Screenshot) {
    setDeliveryFeedback(undefined);
    setPreview({ title: attached.startMs == null ? t("Captura adjunta", "Screenshot attached") : t(`Captura · ${fmt(attached.startMs)}`, `Screenshot · ${fmt(attached.startMs)}`), image: attached.preview, attachment: attached });
  }

  function toggleCompact() {
    if (!compact) {
      previousPanel.current = panel;
      setPanel(lastFloatingPanel.current);
    } else {
      lastFloatingPanel.current = panel;
      focusOnExpand.current = true;
      setPanel(previousPanel.current);
    }
    setCompact(!compact);
  }

  function expandForInput(target: "transcript" | "assistant") {
    expandedInput.current = target;
    lastFloatingPanel.current = panel;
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

  function invalidateChangedAnswers(segmentId: string) {
    setDrafts((items) => items.map((item) => item.focusSegmentId === segmentId || item.answer?.sources.some((source) =>
      source.kind === "transcript" && (!source.meetingId || source.meetingId === selected) && source.id === segmentId)
      ? { ...item, sourceChanged: true } : item));
  }

  function openAssistanceOptions() {
    openAssistant();
    requestAnimationFrame(() => {
      if (!assistantOptions.current) return;
      assistantOptions.current.open = true;
      assistantOptions.current.querySelector("summary")?.focus({ preventScroll: true });
    });
  }

  function replyToTurn(turn: Segment, action: TurnAction = "reply") {
    openAssistant();
    const text = action === "reply" ? turn.text : turnInstruction(action, turn, t);
    submit(text, false, turn.id, undefined, action);
  }

  function submit(text: string, automatic = false, focusSegmentId?: string, retryOf?: Suggestion, action: TurnAction = "reply") {
    if (!text.trim() || !selected || optionsWrite.current === "answers" || (automatic && (!currentAuto.current || activeMeeting.current !== selected))) {
      if (automatic) automaton.current?.settled();
      return false;
    }
    const fileFocus = focusForQuestion(fileChoices, { automatic, focusSegmentId, retry: Boolean(retryOf), action });
    if (fileFocus && filesBlocked) return false;
    if (missingConsent) {
      if (automatic) automaton.current?.settled();
      else {
        openAssistanceOptions();
        report(t("Para usar Gemini Live, autoriza el audio o cambia de proveedor.", "To use Gemini Live, allow audio or switch providers."));
      }
      return false;
    }
    if (automatic && (request.current || waitingRef.current)) {
      if (focusSegmentId && focusSegmentId !== request.current?.focusSegmentId && focusSegmentId !== waitingRef.current?.id) {
        rememberUnattended(text, focusSegmentId);
      }
      automaton.current?.settled();
      return false;
    }
    if (!automatic) {
      waitForTurn();
      setReadingFrom(undefined);
      if (focusSegmentId) {
        automaton.current?.claim(focusSegmentId);
        setUnattended((items) => items.filter((item) => item.id !== focusSegmentId));
      }
    }
    if (request.current) {
      if (request.current.automatic) {
        if (request.current.focusSegmentId && request.current.focusSegmentId !== focusSegmentId) {
          rememberUnattended(request.current.text, request.current.focusSegmentId);
        }
        automaton.current?.settled();
      }
      const previous = request.current.id;
      void commands.cancel(previous).catch(() => {});
      setDrafts((items) => items.filter((item) => item.id !== previous));
    }
    const id = crypto.randomUUID();
    const requestQuestion = retryOf?.retryContext?.question ?? (focusSegmentId && !automatic && action === "reply" ? replyPrompt : text.trim());
    const retryContext = {
      question: requestQuestion,
      focusSegmentId,
      focusedQuestion: Boolean(focusSegmentId && (automatic || action !== "reply" || retryOf?.retryContext?.focusedQuestion)),
      turnAction: retryOf?.retryContext?.turnAction ?? (action === "reply" ? undefined : action),
      previousReplyId: fileFocus || automatic || action !== "reply" ? undefined : retryOf ? retryOf.retryContext?.previousReplyId : drafts.find((draft) =>
        draft.answer?.proposal && !draft.sourceChanged && draft.answer.provider === provider)?.id,
      retryOf: retryOf?.answer?.automaticOutcome === "unanswered" ? retryOf.id : retryOf?.retryContext?.retryOf,
    };
    request.current = { id, automatic, focusSegmentId, text };
    if (fileFocus) setFileChoices([]);
    setDrafts((previous) => [
      { id, question: text.trim(), automatic, focusSegmentId, reply: Boolean(focusSegmentId), text: "", pending: true, retryContext, usedFileFocus: Boolean(fileFocus) },
      ...previous.filter((draft) => draft.id !== retryOf?.id || draft.answer?.automaticOutcome === "unanswered"),
    ]);
    if (retryOf) focusSuggestion(id);
    void commands.ask({ requestId: id, meetingId: selected, provider, model: responseModel, question: requestQuestion, audioConsent, focusSegmentId, focusedQuestion: retryContext.focusedQuestion || undefined, turnAction: retryContext.turnAction, automatic: automatic || undefined, previousReplyId: retryContext.previousReplyId, responseLength, retryOf: retryContext.retryOf, fileFocus }).then((answer) => {
      if (request.current?.id === id) {
        if (providerUnavailable) setProviderCheckAttempt((value) => value + 1);
        const unanswered = answer.automaticOutcome === "unanswered";
        if (automatic && (answer.automaticOutcome === "ignored" || (!unanswered && !answer.text.trim()))) {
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
      if (request.current?.id === id) {
        const message = errorText(error);
        const failedFlashModel = provider === "gemini_flash" && message.includes("(503)") ? selectedFlash : undefined;
        setDrafts((previous) => previous.map((draft) => draft.id === id
          ? { ...draft, text: "", pending: false, error: message, failedFlashModel } : draft));
      }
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
    if (drafts[0]?.id !== suggestionId) setReadingFrom(drafts[0]?.id);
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
      commands.devices().then(setDevices), commands.processes().then(setProcesses).catch(() => setProcesses([])), updateModels(),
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
      await verifyCaptureSources(next, t, processes.find(({ pid }) => pid === next.processId)?.name);
      automaton.current?.reset();
      waitForTurn();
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
      if (scope === "meeting") await commands.addPdf(name, pages, selected);
      else await commands.addPdf(name, pages, undefined, record.meeting.profile, selected);
      await load(selected);
      setNotice(scope === "meeting"
        ? t(`${name} disponible para esta reunión.`, `${name} is available for this meeting.`)
        : t(`${name} disponible en esta sesión y para las nuevas del perfil.`, `${name} is available in this session and for new ones with this profile.`));
    });
  }

  function credentialField(kind: "gemini" | "self_hosted") {
    const gemini = kind === "gemini";
    const label = gemini ? t("Clave de Gemini", "Gemini API key") : t("Token de publicación", "Publishing token");
    const localLocked = gemini && localGemini?.enabled && !localGemini.unlocked;
    const configured = gemini ? !localLocked && (geminiAccess === "ready" || geminiAccess === "locked") : selfHostedConfigured;
    const recheckKey = () => {
      if (provider !== "gemini_flash" && provider !== "gemini_live") return;
      currentAuto.current = false;
      automaton.current?.reset();
      waitForTurn();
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
      {masked && <span className="credential-confirmation" id="gemini-key-saved" role="status">{t("Clave guardada", "Key saved")}</span>}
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
  const updateBlocked = Boolean(record || busy || (download && ["downloading", "cancelling"].includes(download.status)));
  const overlayResizeHeight = panel !== "none" || modal || review || preview ? overlayPanelMinimumHeight : undefined;
  const assistantHidden = Boolean(record?.meeting.endedAt && !historyAssistant && drafts.length === 0 && !unattended.length);
  const latestManualSuggestion = drafts.find((draft) => !draft.automatic);
  const latestAnswer = drafts[0]?.answer;
  const completedRetries = new Map<string, string>();
  for (const { id, answer, sourceChanged } of drafts) {
    if (!sourceChanged && answer?.retryOf && answer.text.trim() && (answer.proposal || answer.sources.length)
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
  const { confirmed: remote, provisional: newestInterim } = replyTarget(confirmedSegments, captions, waiting);
  const latestRemote = newestInterim ?? remote;
  const route = assistanceRoute(provider, audioConsent, t);
  const readingIndex = live && readingFrom ? drafts.findIndex(({ id }) => id === readingFrom) : -1;
  const visibleDrafts = !live ? drafts : readingIndex >= 0 ? drafts.slice(readingIndex) : drafts.slice(0, 1);
  const compareAvailable = provider !== "demo" && !localSourceError && localSources?.some((source) =>
    source.files > 0 && !source.error && (provider === "ollama" || source.allowGemini));
  // Keep the exact partial under the pointer, even if a newer turn arrives first.
  useEffect(() => {
    if (!waiting || waiting !== waitingRef.current || !live) return;
    if (newestInterim) return;
    waitForTurn();
    if (remote?.text.trim()) replyToTurn(remote, waiting.action);
    else setNotice(t("No se confirmó esa frase. Elige otra intervención en la transcripción.", "That phrase was not confirmed. Choose another turn in the transcript."));
  }, [waiting, live, newestInterim, remote, t]);
  useEffect(() => {
    if (!waiting) return;
    const timer = setTimeout(() => {
      if (waitingRef.current !== waiting) return;
      waitForTurn();
      setNotice(t("No se confirmó esa frase a tiempo. Prueba de nuevo desde la transcripción.", "That phrase was not confirmed in time. Retry from the transcript."));
    }, 15_000);
    return () => clearTimeout(timer);
  }, [waiting, t]);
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
  answerLatest.current = (meetingId, action = "reply") => {
    if (!live || meetingId !== selected || meetingId !== activeMeeting.current || busy || optionsWrite.current === "answers") return;
    if (missingConsent) {
      openAssistanceOptions();
      return;
    }
    if (waitingRef.current) {
      waitForTurn();
      return;
    }
    if (newestInterim) {
      automaton.current?.claim(newestInterim.id);
      waitForTurn({ id: newestInterim.id, startMs: newestInterim.startMs, action });
    } else if (remote) replyToTurn(remote, action);
    else setNotice(confirmedSegments?.length
      ? t("Aún no hay intervenciones remotas. Puedes elegir una de tus frases en la transcripción.", "No remote turns yet. You can choose your own turn in the transcript.")
      : t("Aún no hay intervenciones.", "No turns yet."));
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
      {live && record ? <LiveSession title={record.meeting.title} titlebar={titlebar} startedAt={record.meeting.captureStartedMs} tracks={liveTracks}
        onRetryTranscription={(channel) => void commands.retryTranscription(record.meeting.id, channel).catch(report)}
        auto={auto} muted={muted} compact={compact} pinned={overlayPinned} showExcerpt={showExcerpt} chatActivity={chatActivity} panel={panel} shellRef={liveShell} busy={Boolean(busy)}
        route={route} provider={provider} audioConsent={audioConsent}
        blockedReason={blockedReason} waiting={Boolean(waiting)} onOptions={openAssistanceOptions}
        opacity={overlayOpacity} onOpacity={setOverlayOpacity}
        targetTime={latestRemote ? fmt(latestRemote.startMs) : undefined}
        privacyOff={windowPrivacy === false} onToggleAutoMute={() => {
          if (optionsWrite.current === "answers") return;
          if (blockedReason) {
            if (providerUnavailable) setProviderCheckAttempt((value) => value + 1);
            openAssistanceOptions();
            return;
          }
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
        <header className="topbar" data-record={Boolean(record)} data-tauri-drag-region={titlebar?.dragRegion}>
          <div className="topbar-context">
            {titlebar?.controls}
            <Brand />
            {!record && <WhisperDevLink compact />}
            {record && <button type="button" className="library-return" onClick={() => {
              currentId.current = "";
              setRecord(undefined);
              setQuery("");
              requestAnimationFrame(() => document.getElementById("workspace-title")?.focus({ preventScroll: true }));
            }}><ArrowLeft size={16} aria-hidden="true" /> {t("Reuniones", "Meetings")}</button>}
            {!record && <h1 id="workspace-title" className="visually-hidden" tabIndex={-1}>{t("Reuniones", "Meetings")}</h1>}
          </div>
          <div className="top-actions">
            {record ? <>
              {!record.meeting.endedAt && <>
                <button className={confirmFinish ? "confirm-finish" : undefined} title={t("Terminar", "End meeting")} disabled={Boolean(busy)} onClick={requestFinish}><Square size={14} /> <span className="top-action-label">{confirmFinish ? t("Confirmar fin", "Confirm end") : t("Terminar", "End meeting")}</span></button>
                <button title={t("Entregables", "Deliverables")} disabled={Boolean(busy)} onClick={showExports}><FolderDown size={17} /> <span className="top-action-label">{t("Entregables", "Deliverables")}</span></button>
                <button className="primary" disabled={Boolean(busy) || !readyModels.includes(captureModel)} onClick={startCapture}><Play size={15} /> {record.meeting.captureStartedMs != null ? t("Reanudar", "Resume") : t("Iniciar captura", "Start capture")}</button>
              </>}
              {record.meeting.endedAt && <button ref={summaryTrigger} className="primary" disabled={Boolean(busy)} onClick={() => setModal("summary")}><ListChecks size={17} aria-hidden="true" /> {t("Revisar y entregar", "Review and deliver")}</button>}
            </> : <>
              <button disabled={Boolean(busy)} onClick={(event) => { calendarTrigger.current = event.currentTarget; setCalendarFromSetup(false); setModal("calendar"); }}><CalendarDays size={16} /> {t("Elegir del calendario", "Choose from Calendar")}</button>
              <button className="primary" disabled={Boolean(busy)} onClick={() => beginSetup()}><Plus size={17} /> {t("Nueva reunión", "New meeting")}</button>
            </>}
            <button type="button" className="icon-button" aria-label={t("Ajustes", "Settings")} title={t("Ajustes", "Settings")}
              onClick={event => {
                event.currentTarget.focus({ preventScroll: true });
                void settings().catch(report);
              }}><Settings2 size={17} aria-hidden="true" /></button>
          </div>
        </header>}
      {!modal && !preview && (failure || notice || providerFailure || busy) && <div ref={workspaceBanner} className={failure ? "banner warning" : notice || providerFailure ? "banner" : "banner busy"}><span role={failure ? "alert" : "status"}>{failure || notice || (providerFailure && `${t("El asistente no está disponible.", "The assistant is unavailable.")} ${providerFailure}`) || `${busy}…`}</span>{(failure || notice || providerFailure) && <button className="icon-button" aria-label={t("Descartar aviso", "Dismiss notice")} onClick={() => { setFailure(""); setNotice(""); setProviderFailure(""); }}><X size={15} /></button>}</div>}
      {!record && !modal && !preview && !busy && <UpdateNotice updates={updates} review={() => setModal("updates")} />}
      {!record ? <section className="library">
        {meetings.length > 0 ? <div className="library-tools">
          <div className="search library-search"><Search size={16} aria-hidden="true" /><input ref={librarySearch} type="search" aria-label={t("Buscar reuniones", "Search meetings")} placeholder={libraryMode === "meetings" ? t("Buscar reuniones", "Search meetings") : t("Buscar en la transcripción", "Search transcripts")} value={libraryQuery} onChange={(event) => {
            setLibraryQuery(event.target.value);
            setFoldedLibraryResults([]);
          }} />
            {libraryQuery && (libraryMode !== "meetings" || library.length > 0) && <button className="icon-button" type="button" aria-label={t("Limpiar búsqueda", "Clear search")} onClick={() => { setLibraryQuery(""); librarySearch.current?.focus(); }}><X size={16} aria-hidden="true" /></button>}
          </div>
          <select aria-label={t("Buscar en", "Search in")} value={libraryMode} onChange={(event) => setLibraryMode(event.target.value)}>
            <option value="meetings">{t("Reuniones", "Meetings")}</option>
            <option value="decisions">{t("Acuerdos confirmados", "Confirmed decisions")}</option>
            <option value="transcript">{t("Todas las citas", "All excerpts")}</option>
          </select>
          {libraryMode === "meetings" && <span role="status">{meetingCount} {meetingCount === 1 ? t("reunión", "meeting") : t("reuniones", "meetings")}</span>}
        </div> : null}
        {libraryState === "loading" ? <p className="library-loading muted-text" role="status">{t("Cargando reuniones…", "Loading meetings…")}</p> : libraryState === "error" && !meetings.length ? (
          <section className="empty-home"><h2>{t("No se pudo abrir el historial", "Could not open meeting history")}</h2><button type="button" onClick={() => { setFailure(""); setLibraryState("loading"); void list().catch(report); }}>{t("Volver a intentar", "Try again")}</button></section>
        ) : meetings.length && libraryMode !== "meetings" ? <EvidenceSearch meetings={meetings} query={libraryQuery.trim()}
          decisions={libraryMode === "decisions"} busy={Boolean(busy)}
          onJump={(meeting, id) => void run(t("Abriendo la cita", "Opening excerpt"), async () => {
            await choose(meeting);
            if (currentId.current === meeting.id) { setBottom(false); setFocus({ id }); }
          })} /> : library.length ? <nav className="library-list" aria-label={t("Sesiones guardadas", "Saved sessions")}>
          {library.map(({ id, sessions, total, groupTitle }) => {
            const groupHeadingId = groupTitle ? `library-series-${id}` : undefined;
            const groupBodyId = groupTitle ? `library-sessions-${id}` : undefined;
            const expanded = !groupTitle || (libraryNeedle ? !foldedLibraryResults.includes(id) : expandedLibrarySeries.includes(id));
            const latest = groupTitle && sessions.length === total ? sessions.map(({ createdAt }) => createdAt).sort().pop() : undefined;
            return <div key={id} className="library-series" role={groupTitle ? "group" : undefined} aria-labelledby={groupHeadingId}>
              {groupTitle && <h2 className="library-series-heading" id={groupHeadingId}>
                <button type="button" className="library-series-toggle" aria-expanded={expanded} aria-controls={groupBodyId}
                  onClick={() => toggleLibrarySeries(id)}>
                  <span className="library-row-title"><strong title={groupTitle}>{groupTitle}</strong>{" "}
                    <small>{sessions.length < total ? t(`${sessions.length} de ${total}`, `${sessions.length} of ${total}`) : total} {t("sesiones", "sessions")}{latest && ` · ${t("Última:", "Latest:")} ${fmtDate(latest, locale)}`}</small></span>
                  <ChevronRight size={16} aria-hidden="true" />
                </button>
              </h2>}
              <div id={groupBodyId} className="library-sessions" hidden={!expanded}>{expanded && sessions.map((meeting) => {
                const titleId = `library-title-${meeting.id}`;
                const date = fmtDate(meeting.createdAt, locale);
                const profile = meeting.profile === "interview" ? t("Entrevista", "Interview") : t("Reunión", "Meeting");
                const sameTitle = meeting.title === groupTitle;
                const status = meetingStatus(meeting, t);
                const counts = libraryStats.get(meeting.id);
                return <div key={meeting.id} className="library-entry">
                  <button className="library-row" aria-label={`${meeting.title} · ${profile} · ${date} · ${status}`}
                    disabled={Boolean(busy)} onClick={() => void run(t("Abriendo reunión", "Opening meeting"), () => choose(meeting))}>
                    <span className="library-row-title"><strong id={titleId} title={meeting.title}>{sameTitle ? date : meeting.title}</strong><small>{profile}{!sameTitle && ` · ${date}`}</small>
                      <SessionDetails data={counts} /></span>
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
        </nav> : libraryNeedle ? <section className="empty-home">
          <h2>{t("Sin reuniones que coincidan", "No matching meetings")}</h2>
          <button type="button" onClick={() => { setLibraryQuery(""); librarySearch.current?.focus(); }}>{t("Limpiar búsqueda", "Clear search")}</button>
        </section> : <FirstMeeting create={() => beginSetup()} busy={Boolean(busy)} />}
      </section> : <>
        {!live && <div className="meeting-heading">
          <h1 id="workspace-title" title={record.meeting.title}>{record.meeting.title}</h1>
          <p className="meeting-heading-meta"><span>{meetingStatus(record.meeting, t)}</span><span aria-hidden="true">·</span><time dateTime={record.meeting.createdAt}>{fmtDate(record.meeting.createdAt, locale)}</time>
            {previousContext && <><span aria-hidden="true">·</span><span className="meeting-history-context">{t("Contexto anterior:", "Previous context:")} {previousContext.title}</span></>}</p>
        </div>}
        {!live && !record.meeting.endedAt && <div className="capture-bar">
          <AudioTrack channel="mic" tracks={liveTracks} />
          <AudioTrack channel="system" tracks={liveTracks} />
          <CaptureModelDownload className="capture-start-download" model={captureModel} available={readyModels.includes(captureModel)} download={download}
                buttonLabel={t(`Descargar ${captureModels[captureModel].label}`, `Download ${captureModels[captureModel].label}`)} onDownload={downloadCaptureModel} onCancelDownload={cancelCaptureDownload} />
          <span className="local-label">{captureModels[captureModel].label} · {transcriptionLanguageLabel(effectiveTranscriptionLanguage(captureModel, language), t)}</span>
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
                    <div><time>{fmt(item.startMs)}</time>
                      {segment && <button className="mark-turn" type="button" disabled={Boolean(busy)}
                        aria-label={t(`Marcar para revisar · ${fmt(item.startMs)}`, `Mark for review · ${fmt(item.startMs)}`)}
                        title={marked.includes(item.id) ? t("Quitar marca", "Remove bookmark") : t("Marcar para revisar", "Mark for review")}
                        aria-pressed={marked.includes(item.id)}
                        onClick={() => void markTurn(item.id, !marked.includes(item.id)).catch(report)}>
                        <Bookmark size={14} fill={marked.includes(item.id) ? "currentColor" : "none"} aria-hidden="true" />
                      </button>}
                    </div><div><div className="turn-meta"><strong>{displaySpeaker(item.speaker, t) || (item.channel === "mic" ? t("Tú", "You") : t("Audio remoto", "Remote audio"))}</strong>{item.language && <span>{item.language.toUpperCase()}</span>}{type === "partial" ? <span>{t("Provisional", "Draft")}</span> : segment?.status !== "unreviewed" && <span className="status-label">{segment && `${statuses[segment.status]}${segment.reviewed ? "" : t(" · por revisar", " · needs review")}`}</span>}</div><p>{item.text}</p></div>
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
              {selected && record.meeting.previousMeetingId && <SeriesAgenda key={selected} meetingId={selected} />}
              {!bottom && !query && <button onClick={() => setBottom(true)}>{t("Ir al final", "Go to latest")}</button>}
            </footer>
          </section>
          <section id="meeting-assistant" className="assistant-pane" aria-labelledby="meeting-assistant-title" hidden={assistantHidden || live && panel === "transcript"}>
            <div className="pane-header"><h2 id="meeting-assistant-title">{t("Asistencia", "Assistant")}</h2><label className="provider-select"><span className="visually-hidden">{t("Proveedor", "Provider")}</span><select ref={responseProviderSelect} title={providerLabel(provider, t)} value={provider} disabled={savingOptions} onChange={(event) => {
              const next = event.target.value as Provider;
              const model = (sessionModels[record.meeting.id]?.[next] ?? modelNames[next])?.trim();
              saveOptions({ provider: next, responseModel: model || undefined, audioConsent: false });
            }}>{(Object.keys(providers) as Provider[]).map((key) => <option key={key} value={key}>{providerLabel(key, t)}</option>)}</select></label>
              <details ref={assistantOptions} className="assistant-options" name="assistant-disclosures" onKeyDown={dismissDisclosure}>
                <summary aria-label={t("Opciones de asistencia", "Assistant options")} title={t("Opciones de asistencia", "Assistant options")}><Settings2 size={16} aria-hidden="true" /></summary>
                <div className="assistant-options-body">
                  {blockedReason && <p className="warning" role="status">{blockedReason}</p>}
                  {providerUnavailable && <button type="button" onClick={() => setProviderCheckAttempt((value) => value + 1)}>{t("Comprobar proveedor", "Check provider")}</button>}
                  {providerKeyReady && <p className="provider-note" role="status">{t("Clave disponible", "Key available")}</p>}
                  {!meetingOptions.provider && <p className="provider-note">{t("Elige un proveedor para activar la asistencia en la nube.", "Choose a provider to enable cloud assistance.")}</p>}
                  {!record.meeting.endedAt && <div className="assist-controls">
                    <label><input type="checkbox" checked={auto} disabled={savingOptions}
                      onChange={(event) => saveOptions({ autoAnswer: event.target.checked })} /> Auto-Answer</label>
                    <label><input type="checkbox" checked={muted} onChange={(event) => setMuted(event.target.checked)} disabled={!auto} /> {t("Silenciar", "Mute")}</label>
                  </div>}
                  {canReadAhead(record.meeting.profile, provider) && <label className="provider-note"
                    title={t("Gemini lee enteras la sesión anterior y las notas autorizadas (carpetas de hasta 40) para apartar lo privado. Si no, solo recibe extractos.",
                      "Gemini reads the previous session and the authorized notes (folders of up to 40) in full to set aside what is private. Otherwise it only gets excerpts.")}>
                    <input type="checkbox" checked={Boolean(meetingOptions.readAhead)} disabled={savingOptions}
                      onChange={(event) => saveOptions({ readAhead: event.target.checked })} /> {t("Leer las notas antes de empezar", "Read notes before starting")}</label>}
                  {canReadAhead(record.meeting.profile, provider) && <label className="provider-note notes-model" title={notesModelDetail(t)}>{t("Modelo que lee las notas", "Model that reads the notes")}
                    <NotesModelSelect value={meetingOptions.notesModel} disabled={savingOptions} onChange={(notesModel) => saveOptions({ notesModel })} /></label>}
                  {provider === "gemini_live" && <>
                    <p className="provider-note">{live
                      ? t("Auto y las preguntas escritas pueden incluir audio. Las consultas sobre una intervención concreta solo usan texto.", "Auto and typed questions can include audio. Manual requests about a specific turn only use text.")
                      : t("La captura está detenida. Las preguntas solo usan texto.", "Capture stopped. Questions only use text.")}</p>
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
            {live && latestRemote && <div className="turn-assistance" role="group" aria-label={t("Asistencia para la última intervención", "Latest turn assistance")}>
              <time title={latestRemote.text}>{fmt(latestRemote.startMs)}</time>
              <button type="button" disabled={Boolean(waiting || busy || answersWait)} title={t("Sugerir una pregunta para el equipo", "Suggest a question to ask the team")}
                onClick={() => answerLatest.current?.(record.meeting.id, "clarify")}>{t("Aclarar", "Clarify")}</button>
              {compareAvailable && <button type="button" disabled={Boolean(waiting || busy || answersWait)}
                title={t("Contrastar con las notas y el código autorizados", "Compare against authorized notes and code")}
                onClick={() => answerLatest.current?.(record.meeting.id, "compare")}>{t("Contrastar", "Compare")}</button>}
              {readingIndex > 0 && <button className="new-suggestions" type="button" onClick={() => {
                setReadingFrom(undefined);
                focusSuggestion(drafts[0].id);
              }}>{t("Nuevas", "New")} · {readingIndex}</button>}
            </div>}
            <div className="suggestions">
              {visibleDrafts.map((draft) => {
                const unanswered = draft.answer?.automaticOutcome === "unanswered";
                const completedRetry = unanswered ? completedRetries.get(draft.id) : undefined;
                const latestError = Boolean(draft.error && draft.retryContext && (draft.automatic || draft === latestManualSuggestion));
                const editFocused = draft.error && draft.usedFileFocus && draft === latestManualSuggestion;
                const canRetry = !completedRetry && draft.retryContext && !draft.usedFileFocus && (unanswered || latestError);
                const switchFlash = latestError && provider === "gemini_flash" && draft.failedFlashModel === selectedFlash;
                const useAlternate = selectedFlash === modelDefaults.gemini_flash;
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
                  {draft.pending && <span className="pending-copy">{t("Borrador · generando respuesta", "Draft · generating answer")}</span>}
                  {draft.answer?.proposal && !draft.answer.sources.some(s => s.kind === "git") &&
                    <span>{t("Idea para responder", "Suggested wording")}</span>}
                  <AnswerText text={draft.text} citations={citations} answer={draft.answer} language={uiLanguage} fallback={legacySources.length > 0 ? legacySources.map((source) =>
                    <button key={sourceKey(source)} type="button" onClick={() => jump(source, draft.id)}>{sourceLabel(source, t)}</button>) : undefined} />
                </div> : draft.pending ? <p>{t("Buscando respuesta…", "Looking for an answer…")}</p> : null}
                {draft.answer && !completedRetry && answerWarnings(draft.answer, t, draft.sourceChanged).map((warning) => <p key={warning} className="suggestion-warning">{warning}</p>)}
                {draft.answer?.text && !unanswered && <PinAnswer meetingId={record.meeting.id} answerId={draft.id}
                  pinned={Boolean(draft.reviewPinned)} onSaved={(reviewPinned) => {
                    if (currentId.current === record.meeting.id) setDrafts((items) => items.map((item) =>
                      item.id === draft.id ? { ...item, reviewPinned } : item));
                  }} />}
                {draft.answer && <details className="suggestion-details"><summary>{t("Detalles", "Details")}</summary>
                  <div className="suggestion-meta">{draft.automatic ? "Auto-Answer" : draft.reply ? t("Sugerencia para responder", "Suggested reply") : t("Pregunta", "Question")}
                    <span title={draft.createdAt ? new Date(draft.createdAt).toLocaleString(locale) : undefined}>{draft.answer.model} · {(draft.answer.elapsedMs / 1000).toLocaleString(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false })} s</span>
                  </div>
                  {draft.answer.contextByKind && <div className="suggestion-meta">{sentContext(draft.answer.contextByKind, t)}</div>}
                  {draft.answer.localSearchTimedOut && <div className="suggestion-meta">{t("Se agotó el tiempo para parte de la búsqueda local.", "Part of the local search timed out.")}</div>}
                  {draft.answer.localSearchFailed && <div className="suggestion-meta">{t("No se pudo consultar parte del índice local.", "Part of the local index was unavailable.")}</div>}
                  {draft.answer.consultedFiles?.length ? <ConsultedFiles files={draft.answer.consultedFiles}
                    sources={focusSources} choices={fileChoices} onChange={chooseFile}
                    editable={canFocusFiles && !compact && !draft.sourceChanged && !answersWait} /> : null}
                </details>}
                {completedRetry && <button type="button" onClick={() => {
                  setReadingFrom(drafts[0]?.id);
                  focusSuggestion(completedRetry);
                }}>{t("Ver respuesta", "View answer")}</button>}
                {editFocused && <p className="suggestion-warning">{t("Vuelve a elegir los archivos en Detalles de una respuesta anterior antes de enviar.", "Select files again in the Details of an earlier answer before sending.")}</p>}
                {(canRetry || latestError || (editFocused && !compact && !question)) && <div className="suggestion-actions">
                  {editFocused && !compact && !question && <button type="button" onClick={() => {
                    setQuestion(draft.question);
                    assistantQuestion.current?.focus();
                  }}>{t("Editar pregunta", "Edit question")}</button>}
                  {canRetry && <button type="button" disabled={answersWait} onClick={() => {
                    submit(draft.question, false, draft.retryContext?.focusSegmentId, draft);
                  }}>{t("Reintentar", "Retry")}</button>}
                  {latestError && <button type="button" disabled={savingOptions} onClick={() => responseProviderSelect.current?.focus()}>{t("Cambiar proveedor", "Switch provider")}</button>}
                  {switchFlash && <button type="button" disabled={savingOptions || Boolean(request.current)}
                    title={t("Cambia el modelo de esta reunión sin reenviar la pregunta.", "Change this meeting’s model without resending the question.")}
                    onClick={() => saveOptions({ responseModel: useAlternate ? alternateFlashLite : modelDefaults.gemini_flash })}>
                    {useAlternate ? t("Usar Gemini 3.1 Flash-Lite", "Use Gemini 3.1 Flash-Lite") : t("Usar Gemini 3.5 Flash-Lite", "Use Gemini 3.5 Flash-Lite")}
                  </button>}
                </div>}
                {latestError && draft.failedFlashModel && provider === "gemini_flash" && draft.failedFlashModel !== selectedFlash &&
                  <p role="status" className="suggestion-meta">{t("Modelo de esta reunión", "Model for this meeting")} · {selectedFlash}</p>}
                {draft.pending && <button onClick={() => { void commands.cancel(draft.id).catch(report); request.current = undefined; automaton.current?.settled(); setDrafts((items) => items.filter((item) => item.id !== draft.id)); }}>{t("Cancelar consulta", "Cancel request")}</button>}
                </article>;
              })}
              {unattended.length > 0 && <details className="missed-questions">
                <summary>{t("Sin atender", "Not answered")} · {unattended.length}</summary>
                {unattended.map(({ id, text }) => {
                  const turn = record.segments.find((segment) => segment.id === id && segment.channel === "system");
                  return <div key={id}>
                    <button type="button" disabled={!turn || Boolean(busy || answersWait)}
                      title={t("Responder a esta intervención", "Reply to this turn")}
                      onClick={() => turn && replyToTurn(turn)}>{turn && fmt(turn.startMs)} · {turn?.text ?? text}</button>
                    <button type="button" aria-label={t("Descartar pregunta", "Dismiss question")}
                      onClick={() => setUnattended((items) => items.filter((item) => item.id !== id))}><X size={14} /></button>
                  </div>;
                })}
              </details>}
              {live && drafts.length > 1 && <button type="button" className="answer-history" aria-expanded={readingIndex >= 0}
                onClick={() => {
                  setReadingFrom(readingIndex >= 0 ? undefined : drafts[0].id);
                  if (readingIndex >= 0) focusSuggestion(drafts[0].id);
                }}>{readingIndex >= 0 ? t("Volver a la actual", "Back to latest") : t(`Anteriores · ${drafts.length - 1}`, `Earlier · ${drafts.length - 1}`)}</button>}
            </div>
            <div className="assistant-footer">
            {!compact && <NextQuestionFiles choices={fileChoices} sources={focusSources} onChange={chooseFile} blocked={filesBlocked}
              onClear={() => { setFileChoices([]); assistantQuestion.current?.focus(); }} />}
            {compact ? <div className="floating-compose">
              <button type="button" aria-label={t("Escribir en vista completa", "Type in the full window")} title={t("Escribir en vista completa", "Type in the full window")} onClick={() => expandForInput("assistant")}><Maximize2 size={14} aria-hidden="true" /> {t("Escribir", "Type")}</button>
            </div> : <form className="ask" onSubmit={(event) => { event.preventDefault(); if (submit(question)) setQuestion(""); }}>
              <input ref={assistantQuestion} value={question} onChange={(event) => setQuestion(event.target.value)} aria-label={t("Pregunta para el asistente", "Question for the assistant")} placeholder={t("Escribe una pregunta…", "Enter a question…")} required />
              <button type="submit" className="primary icon-button" aria-label={t("Enviar pregunta", "Send question")} disabled={!question.trim() || answersWait || filesBlocked}><Send size={17} aria-hidden="true" /></button>
            </form>}
            <details className="documents" name="assistant-disclosures" onKeyDown={dismissDisclosure} onToggle={(event) => setSourcesOpen(event.currentTarget.open)}><summary><FileText size={15} aria-hidden="true" /> {t("Fuentes y adjuntos", "Sources and attachments")} {attachmentCount !== undefined && <span>{attachmentCount}</span>}</summary>
              <div className="attachment-options">
              <div className="document-tools"><button onClick={() => setModal("local-sources")} disabled={Boolean(busy)}><FolderOpen size={14} aria-hidden="true" /> {t("Fuentes locales", "Local sources")}{localSourceCount !== undefined && <span>{localSourceCount}</span>}</button>{live && <button onClick={showExports}><FolderDown size={14} /> {t("Entregables", "Deliverables")}</button>}<button onClick={() => pdf("meeting")} disabled={Boolean(busy)}>{t("PDF para la reunión", "Meeting PDF")}</button><button onClick={() => pdf("profile")} disabled={Boolean(busy)}>{t("PDF para el perfil", "Profile PDF")}</button>
                {!live && <button onClick={captureScreen} disabled={Boolean(busy)}>{t("Capturar pantalla", "Take screenshot")}</button>}
              </div>
              {selected && screenshots?.map((screen, index) => <div key={screen.id} className="document-entry">
                <button disabled={Boolean(busy)} onClick={() => void run(t("Abriendo captura", "Opening screenshot"), async () => {
                  const existing = await commands.screenshot(selected, screen.id);
                  if (currentId.current !== selected) return;
                  if (existing) showAttachedScreenshot(existing);
                  else await refreshScreenshots(selected);
                })}>
                  {t("Ver captura adjunta", "View attached screenshot")} · {screen.startMs == null ? screenshots.length - index : fmt(screen.startMs)}
                </button>
                <small>{screen.allowGemini ? t("Texto para Gemini", "Text for Gemini") : t("Solo local", "Local only")}</small>
                <button disabled={Boolean(busy)} aria-label={t("Retirar captura", "Remove screenshot")} onClick={() => void run(t("Retirando captura", "Removing screenshot"), async () => {
                  await commands.removeScreenshot(selected, screen.id);
                  await refreshScreenshots(selected);
                })}><X size={14} /></button>
              </div>)}
              {record.documents.length > 0 && <p className="document-scope">{t("Autoriza el envío a Gemini de cada PDF, solo en esta sesión.", "Allow each PDF to be sent to Gemini for this session only.")}</p>}
              {record.documents.map((doc) => <div key={doc.id} className="document-entry"><span title={doc.name}>{doc.name}<small>{doc.pageCount} p. · {doc.ocrPages} OCR · {doc.meetingId ? t("Reunión", "Meeting") : t("Perfil", "Profile")}</small></span>
                <label className="check"><input type="checkbox" checked={Boolean(doc.allowGemini)} disabled={Boolean(busy) || !selected}
                  aria-label={t(`Permitir ${doc.name} en Gemini para esta sesión`, `Allow ${doc.name} in Gemini for this session`)}
                  onChange={(event) => {
                    const allow = event.target.checked;
                    void run(t("Guardando permiso de PDF", "Saving PDF permission"), async () => {
                      await commands.setDocumentConsent(selected!, doc.id, allow);
                      await load(selected!);
                    });
                  }} /> Gemini</label>
                <button aria-label={t(`Retirar ${doc.name}`, `Remove ${doc.name}`)} onClick={() => {
                if (!doc.meetingId) { setDeliveryFeedback(undefined); setProfilePdfRemoval(doc); return; }
                void run(t("Retirando PDF", "Removing PDF"), async () => { await commands.removePdf(selected!, doc.id); await load(selected!); });
              }}><X size={14} aria-hidden="true" /></button></div>)}
              {keepsBack && <PrivateNotesButton notes={privateNotes} open={() => setModal("private-notes")} />}
              </div>
            </details>
            </div>
          </section>
        </div>
      </>}
    </section>

    {(modal === "new" || (modal === "calendar" && calendarFromSetup)) && setup && <Modal title={setup.reuse ? t("Preparar otra sesión", "Set up another session") : t("Preparar reunión", "Set up meeting")} className="setup-modal" header={false} close={() => closeSetup()}>
      <SessionSetup draft={setup} onChange={(draft) => {
        if (draft.profile !== setup.profile || draft.reuse?.meetingId !== setup.reuse?.meetingId) setReminders([]);
        setSetup(draft);
      }}
        agenda={setup.reuse && meetings.find(row => row.id === setup.reuse?.meetingId)?.profile === setup.profile &&
          <SeriesAgenda key={setup.reuse.meetingId} meetingId={setup.reuse.meetingId} picker={{ value: reminders, onChange: setReminders }} />} step={setupStep} onStep={setSetupStep} selectedEvent={selectedEvent}
        onCalendar={(opener) => { calendarTrigger.current = opener; setCalendarFromSetup(true); setModal("calendar"); }}
        onClearCalendar={() => setSelectedEvent(undefined)}
        onChoosePdf={pickSetupFiles} onSubmit={() => newMeeting()} onStart={() => newMeeting(true)}
        capture={capture} defaultMic={defaultInput?.id} processName={processes.find(({ pid }) => pid === capture.processId)?.name}
        defaultProvider={defaultProvider} defaultModel={modelNames[defaultProvider] ?? ""}
        onSaveDefault={(kind, name) => {
          setDefaultProvider(kind);
          setModelNames((models) => ({ ...models, [kind]: name }));
        }} onClose={() => closeSetup()}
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
    {modal === "private-notes" && keepsBack && <PrivateNotesDialog key={selected} notes={privateNotes} close={() => setModal(undefined)} />}
    {modal === "whole-files" && <WholeFilesRequest sources={undecided} close={() => setModal(undefined)} />}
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
    {modal === "updates" && <UpdateDialog updates={updates} blocked={updateBlocked} close={() => {
      setModal(undefined);
      // The library notice remounts on return, unless the offer failed verification.
      requestAnimationFrame(() => {
        const target = document.getElementById("review-update") ?? document.getElementById("workspace-title");
        target?.focus({ preventScroll: true });
      });
    }} />}
    {modal === "settings" && <SettingsDialog updates={updates} updateBlocked={updateBlocked}
      busy={Boolean(busy)} error={failure} close={() => setModal(undefined)} showAbout={!live}
      session={record && {
        status: live ? t("En directo", "Live") : meetingStatus(record.meeting, t),
        needsAudio: live && Boolean(sourceDraft || reconnectSource),
        content: <SessionSettings record={record} capture={capture} devices={devices}
          processName={processes.find(({ pid }) => pid === capture.processId)?.name}
          transcription={captureModels[captureModel].label}
          provider={provider === "gemini_live" && audioConsent && !live ? t("Gemini Live · solo texto", "Gemini Live · text only") : route}
          model={provider === "demo" ? undefined : responseModel?.trim() || modelDefaults[provider]}
          blockedReason={blockedReason} live={live} allowAudio={provider === "gemini_live" && audioConsent}
          sources={localSourceError ? undefined : localSources} screenshots={screenshots} />,
      }}
      details={{
        audio: sourceSelection.systemIsInput ? t("Entrada virtual", "Virtual input") : t("Salida del sistema", "System output"),
        transcript: captureModels[captureModel].label,
        assistant: record ? t("Modelos y clave", "Models and key") : providerLabel(defaultProvider, t),
        window: preference === "system" ? t("Idioma del sistema", "System language") : preference === "es" ? "Español" : "English",
        publishing: selfHostedConfigured ? t("Token guardado", "Token saved") : t("Sin configurar", "Not configured"),
      }}
      footer={live && (sourceDraft || reconnectSource) && <footer className="settings-source-apply">
        <p className={sourceDraft ? "warning" : "muted-text"} role="status">{busy === t("Cambiando fuentes de audio", "Changing audio sources") ? t("Cambiando fuentes de audio…", "Changing audio sources…")
          : sourceDraft ? t("Cambios de audio sin aplicar", "Unapplied audio changes") : t("Puedes volver a conectar el audio", "You can reconnect audio")}</p>
        {sourceDraft && <button type="button" disabled={Boolean(busy)} onClick={() => { setSourceDraft(undefined); setFailure(""); }}>{t("Descartar cambios", "Discard changes")}</button>}
        <button type="button" className="primary" disabled={invalidRemote || Boolean(busy)} onClick={applySources}>{sourceDraft ? t("Aplicar cambios de audio", "Apply audio changes") : t("Reconectar audio", "Reconnect audio")}</button>
      </footer>}>
      {{audio: <>
        <label className="wide">{t("Micrófono", "Microphone")}<select disabled={Boolean(busy)} value={sourceSelection.micDevice} onChange={(event) => setSources({ micDevice: event.target.value })}><option value="default">{defaultInput ? `${t("Predeterminado", "Default")} · ${defaultInput.name}` : t("Predeterminado", "Default")}</option>{devices.inputs.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}</select></label>
        <label>{t("Fuente remota", "Remote source")}<select disabled={Boolean(busy)} value={sourceSelection.systemIsInput ? "input" : "output"} onChange={(event) => setSources({ systemIsInput: event.target.value === "input", systemDevice: event.target.value === "input" ? "" : "default", processId: undefined })}><option value="output">{t("Salida del sistema", "System output")}</option><option value="input">{t("Entrada virtual", "Virtual input")}</option></select></label>
        <label>{t("Dispositivo remoto", "Remote device")}<select disabled={Boolean(busy)} value={sourceSelection.systemDevice} onChange={(event) => setSources({ systemDevice: event.target.value })}>{sourceSelection.systemIsInput ? <option value="">{t("Elige otra entrada", "Choose another input")}</option> : <option value="default">{defaultOutput ? `${t("Predeterminado", "Default")} · ${defaultOutput.name}` : t("Predeterminado", "Default")}</option>}{(sourceSelection.systemIsInput ? devices.inputs : devices.outputs).map((item) => <option value={item.id} key={item.id} disabled={sourceSelection.systemIsInput && item.id === selectedMic}>{item.name}</option>)}</select></label>
        {!sourceSelection.systemIsInput && <label className="wide">{t("Aplicación de audio", "Audio app")}<select disabled={Boolean(busy)} value={sourceSelection.processId ?? ""} onChange={(event) => setSources({ processId: Number(event.target.value) || undefined })}><option value="">{t("Toda la salida elegida", "All audio from selected output")}</option>{processes.map((process) => <option value={process.pid} key={process.pid}>{process.name}</option>)}</select></label>}
        {invalidRemote && <p className="wide warning">{t("Elige una entrada virtual distinta del micrófono o usa la salida del sistema.", "Choose a virtual input other than the microphone or use system output.")}</p>}
        <div className="wide row audio-tools">
          <button disabled={Boolean(busy)} onClick={() => setSources(macAudio)}>{t("Usar dispositivos predeterminados", "Use default devices")}</button>
          <button disabled={Boolean(busy)} onClick={() => void Promise.all([commands.processes().then(setProcesses), commands.devices().then(setDevices)]).catch(report)}>{t("Actualizar fuentes de audio", "Refresh audio sources")}</button>
        </div>
        {!active && <AudioProbe key={JSON.stringify([capture.micDevice, capture.systemDevice, capture.systemIsInput, capture.processId])}
          options={capture} processName={processes.find(({ pid }) => pid === capture.processId)?.name}
          disabled={invalidRemote || Boolean(busy)} run={run} />}
        {selected && <label className="wide check"><input type="checkbox" checked={meetingOptions.retainAudio} disabled={live || savingOptions || Boolean(record?.meeting.endedAt)}
          onChange={(event) => saveOptions({ retainAudio: event.target.checked })} /> {t("Conservar audio en este Mac (WAV)", "Keep audio on this Mac (WAV)")}</label>}
        {selected && !live && <RecordingControls key={selected} meetingId={selected} resumeRecording={meetingOptions.retainAudio && !record?.meeting.endedAt} />}
      </>, transcript: <>
        <p className="wide muted-text">{t("La voz se transcribe en este Mac. El idioma se elige al preparar la reunión.", "Speech is transcribed on this Mac. Choose the language when setting up a meeting.")}</p>
        <label className="wide">{t("Modelo de transcripción", "Transcription model")}<select value={captureModel} disabled={live || savingOptions || Boolean(busy)} onChange={(event) => {
          if (selected) saveOptions({ captureModel: event.target.value });
          else setCapture({ ...capture, model: event.target.value });
        }}>
          <CaptureModelOptions language={language} />
        </select></label>
        <CaptureModelDownload className="wide" model={captureModel} available={readyModels.includes(captureModel)} download={download}
          onDownload={downloadCaptureModel} onCancelDownload={cancelCaptureDownload} />
      </>, assistant: <>
        <label>{t("Proveedor por defecto", "Default provider")}<select value={defaultProvider} onChange={(event) => {
          const next = event.target.value as ConfigurableProvider;
          setDefaultProvider(next);
          setModelProvider(next);
          setResponseModelDraft(undefined);
        }}>
          {(Object.keys(modelDefaults) as ConfigurableProvider[]).map((kind) => <option key={kind} value={kind}>{providerLabel(kind, t)}</option>)}
        </select></label>
        <label>{t("Longitud de las respuestas", "Answer length")}<select value={responseLength} onChange={(event) => setResponseLength(event.target.value as ResponseLength)}>
          {Object.entries(responseLengths).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
        </select></label>
        <div className="wide model-preferences">
        <label>{t("Configurar proveedor", "Configure provider")}<select value={modelProvider} onChange={(event) => {
          const next = event.target.value as ConfigurableProvider;
          setModelProvider(next);
          setResponseModelDraft(undefined);
        }}>
          {(Object.keys(modelDefaults) as ConfigurableProvider[]).map((kind) => <option key={kind} value={kind}>{providerLabel(kind, t)}</option>)}
        </select></label>
        <div className="wide"><ResponseModelSetting provider={modelProvider} value={responseModelDraft ?? settingsModel ?? ""}
          label={editingMeetingModel
            ? responseModelDraft !== undefined && responseModelDraft.trim() !== (settingsModel ?? "")
              ? t("Modelo sin aplicar", "Unapplied model") : t("Modelo de esta reunión", "Model for this session")
            : t("Modelo para nuevas reuniones", "Model for new meetings")}
          onChange={(model) => {
            setResponseModelDraft(model);
            if (!editingMeetingModel && validResponseModel(model)) {
              setModelNames((previous) => ({ ...previous, [modelProvider]: model.trim() }));
            }
          }} />
          {editingMeetingModel && responseModelDraft !== undefined && responseModelDraft.trim() !== (settingsModel ?? "") &&
            <button type="button" disabled={savingOptions || !validResponseModel(responseModelDraft)} onClick={() => saveOptions({ provider, responseModel: responseModelDraft.trim() || undefined })}>{t("Aplicar modelo a esta reunión", "Apply model to this meeting")}</button>}
        </div>
        {editingMeetingModel && <div className="wide">
          <button type="button" disabled={savingOptions || !validResponseModel(responseModelDraft ?? settingsModel ?? "")} onClick={() => {
            setDefaultProvider(modelProvider);
            setModelNames((models) => ({ ...models, [modelProvider]: (responseModelDraft ?? settingsModel ?? "").trim() }));
          }}>{t("Usar este proveedor y modelo en nuevas reuniones", "Use this provider and model for new meetings")}</button>
        </div>}
        </div>
        <p className="wide muted-text">{t("Cada sesión conserva su proveedor. Elegir Gemini no concede permisos de audio ni de archivos.", "Each session keeps its provider. Choosing Gemini does not grant audio or file access.")}</p>
        {modelProvider !== "ollama" && credentialField("gemini")}
        <label className="wide">{t("Modelo que lee las notas en nuevas entrevistas", "Model that reads the notes in new interviews")}
          <NotesModelSelect value={notesModel} aria-describedby="notes-model-detail" onChange={setNotesModel} /></label>
        <p className="wide muted-text" id="notes-model-detail">{notesModelDetail(t)} {t("Se usa con Gemini Flash, y en cada entrevista se puede cambiar en sus opciones de asistencia.",
          "It is used with Gemini Flash, and each interview can change it in its assistant options.")}</p>
      </>, window: <>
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
        <div className="window-privacy-settings wide">
          <div>
            <label id="window-privacy-label" htmlFor="window-privacy"><Shield size={16} aria-hidden="true" /> {t("Ocultar al compartir pantalla", "Hide when sharing the screen")}</label>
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
        <MeetingShortcuts />
      </>, publishing: <>
        <p className="wide muted-text">{t("Guarda el token de tu servidor en el Llavero. Solo se publican los documentos que elijas compartir.", "Save your server token in Keychain. Only documents you choose to share are published.")}</p>
        {credentialField("self_hosted")}
      </>}}
    </SettingsDialog>}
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
    {modal === "summary" && record && <SummaryReview key={record.meeting.id} record={record}
      models={{ ...modelNames, ...sessionModels[record.meeting.id], [provider]: responseModel }}
      preferredProvider={provider} marked={marked} onUnmark={(id) => markTurn(id, false)} onReview={saveReview} onDeliver={() => prepareDelivery(summaryTrigger.current)}
      restoreFocusTo={summaryTrigger.current} onClose={() => setModal(undefined)} />}
    {modal === "exports" && exports && <Modal title={t("Entregables de la reunión", "Meeting deliverables")} className="exports-modal" restoreFocusTo={exportsTrigger.current} closeDisabled={Boolean(busy)} close={() => setModal(undefined)}>
      <div className="delivery-toolbar">
        <div className="delivery-tabs" role="tablist" aria-label={t("Entregable", "Deliverable")}>{exportTabs.map((key) => <button type="button" role="tab" id={`delivery-tab-${key}`} aria-controls="delivery-panel" key={key} tabIndex={exportTab === key ? 0 : -1} data-dialog-focus={exportTab === key ? true : undefined}
          aria-selected={exportTab === key} disabled={Boolean(busy)} onKeyDown={(event) => navigateExportTabs(event, key)} onClick={() => setExportTab(key)}>{exportLabels[key]}</button>)}</div>
        <button type="button" className="delivery-raw" aria-pressed={exportRaw} onClick={() => setExportRaw((current) => !current)}>{t("Ver Markdown", "Show Markdown")}</button>
        {(exports.revision || record?.meeting.endedAt) && <div className="delivery-revision">
          <span>{exports.revision && t(`Revisión ${exports.revision.slice(0, 8)}`, `Revision ${exports.revision.slice(0, 8)}`)}
            {Boolean(exports.pendingReviews) && <strong className="warning">{t(` · Por revisar ${exports.pendingReviews}`, ` · To review ${exports.pendingReviews}`)}</strong>}</span>
          {record?.meeting.endedAt && <button type="button" disabled={Boolean(busy)} onClick={() => setModal("summary")}><ArrowLeft size={14} />{t("Volver a revisión", "Back to review")}</button>}
        </div>}
        {exportTab === "tickets" && !exportRaw && record && <TicketCopy snapshot={exports} record={record} disabled={Boolean(busy)} />}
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
    {exportExcerpt && <TranscriptCitation meetingId={selected} {...exportExcerpt} returnLabel={t("Volver a entregables", "Back to deliverables")} close={() => setExportExcerpt(undefined)} />}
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
            setScreenshots((items) => items?.map((item) => item.id === current.id ? { ...item, allowGemini: allow } : item));
            setPreview((existing) => existing?.attachment?.id === current.id ? { ...existing, attachment: updated } : existing);
          });
        }} /> {t("Permitir el envío del texto al proveedor remoto", "Allow sending the text to the remote provider")}</label>}
        {(preview.attachment.legacy || preview.attachment.ocrError) && <div className="modal-actions"><button type="button" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Reconociendo captura", "Recognizing screenshot text"), async () => {
          const current = preview.attachment!;
          const updated = await commands.attachScreenshot(selected, current.preview, current.id);
          showAttachedScreenshot(updated); await refreshScreenshots(selected);
        })}>{t("Reconocer texto", "Recognize text")}</button></div>}
        <DialogFeedback feedback={deliveryFeedback} busy={busy} />
      </>}
      {preview.pending && <>
        {Boolean(screenshots?.length) && <label>{t("Destino de la captura", "Screenshot destination")}
          <select value={replaceScreen} onChange={(event) => setReplaceScreen(event.target.value)} disabled={Boolean(busy)}>
            <option value="">{t("Añadir sin sustituir", "Add without replacing")}</option>
            {screenshots?.map((item, index) => <option key={item.id} value={item.id}>
              {t("Reemplazar captura", "Replace screenshot")} {screenshots.length - index} {item.startMs == null ? "" : " · " + fmt(item.startMs)}
            </option>)}
          </select>
        </label>}
        <DialogFeedback feedback={deliveryFeedback} busy={busy} />
        <div className="modal-actions"><button type="button" disabled={Boolean(busy)} onClick={() => setPreview(undefined)}>{t("Descartar", "Discard")}</button>
          <button type="button" className="primary" disabled={Boolean(busy)} onClick={() => void runDelivery(t("Adjuntando captura", "Attaching screenshot"), async () => {
            await commands.attachScreenshot(selected!, preview.image!, replaceScreen || undefined, preview.observedAt);
            setPreview(undefined);
            await refreshScreenshots(selected!);
          })}>{replaceScreen ? t("Reemplazar captura", "Replace screenshot") : t("Adjuntar a esta reunión", "Attach to this meeting")}</button>
        </div></>}
    </Modal>}
    {review && record && <ReviewForm segment={review} profile={record.meeting.profile} meetingId={live ? undefined : selected} all={record.segments}
      close={() => setReview(undefined)} onSave={(change) => saveReview(review, change)} />}
  </main>;
}

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Profile = "meeting" | "interview";
export type TranscriptionLanguage = "auto" | "es" | "en";
export type Channel = "mic" | "system";
export type Provider = "ollama" | "gemini_flash" | "gemini_live" | "demo";
export type GeminiAccess = "missing" | "locked" | "ready";
export interface LocalGeminiStatus { enabled: boolean; unlocked: boolean }
export type ResponseLength = "brief" | "standard" | "detailed";
export type Status = "unreviewed" | "requirement" | "agreed" | "proposed" | "superseded" | "action" | "question";
export interface Meeting {
  id: string;
  title: string;
  profile: Profile;
  language: TranscriptionLanguage;
  createdAt: string;
  captureStartedMs?: number;
  endedAt?: string;
  brief?: string;
  calendarEvent?: string;
  calendarOccurrence?: string;
  calendarSeries?: string;
  previousMeetingId?: string;
  seriesId?: string;
  seriesTitle?: string;
  usePreviousContext?: boolean;
  allowPreviousContextInGemini?: boolean;
  options?: MeetingOptions;
}
/** Choices made while preparing a meeting, restored whenever it is reopened. */
export interface MeetingOptions {
  autoAnswer: boolean;
  retainAudio: boolean;
  audioConsent: boolean;
  captureModel?: string;
  provider?: Provider;
  responseModel?: string;
  /** Gemini reads the authorized notes and the previous session in full before an interview. */
  readAhead?: boolean;
  /** The model that reads the material of an interview to set aside what is private. */
  notesModel?: string;
}
export interface Caption { id: string; startMs: number; endMs: number; channel: Channel; speaker?: string; language?: string; text: string }
export interface Review {
  text: string; speaker?: string; status: Status; summary?: string; owner?: string; due?: string; supersedesId?: string;
  topic?: string; confirm?: boolean; includeInTickets?: boolean; undoSupersession?: boolean;
}
export interface Segment extends Caption, Review {
  originalText: string; originalSpeaker?: string; reviewed: boolean; legacyReview?: boolean; possibleReplyId?: string | null; claims?: { status: Status; text: string }[];
}
export interface Gap { id: string; startMs: number; endMs?: number; channel: Channel; reason: string }
export interface Document { id: string; name: string; pageCount: number; ocrPages: number; meetingId?: string; profile?: Profile | null; allowGemini?: boolean }
export interface MeetingRecord { meeting: Meeting; segments: Segment[]; gaps: Gap[]; documents: Document[]; revision?: string }
export interface ReminderReference { meetingId: string; segmentId: string }
export interface LibraryEvidence extends ReminderReference { startMs: number; text: string; confirmed: boolean; topic?: string | null }
export interface Reminder extends ReminderReference {
  title: string; createdAt: string; startMs: number; text: string; reviewed: boolean; closed: boolean;
  status: "question" | "action" | "proposed";
}
export interface MeetingCounts { meetingId: string; open: number; unverified: number; decisions: number }
export type LocalSourceKind = "obsidian" | "git";
export interface LocalSource {
  id: string;
  kind: LocalSourceKind;
  label: string;
  path: string;
  scope: { kind: "meeting" | "profile" | "project"; id: string };
  allowGemini: boolean;
  /** Without it, the cloud provider gets excerpts only. */
  wholeFiles: boolean;
  files: number;
  updatedAt?: string;
  indexing?: boolean;
  error?: string;
}
/** A linked folder allowed to send excerpts before whole files had their own permission. */
export type UndecidedSource = Pick<LocalSource, "id" | "kind" | "label" | "path">;
export interface LocalSourceInput {
  kind: LocalSourceKind;
  path: string;
  allowGemini: boolean;
  wholeFiles: boolean;
  meetingId?: string;
  profile?: Profile;
  /** The session that adds a profile source. */
  currentMeetingId?: string;
}
export interface ResolvedCitation {
  title: string;
  label?: string;
  text: string;
  path: string;
  relativePath?: string;
  heading?: string;
  block?: string;
  startLine: number;
  endLine: number;
  revision: string;
  commit?: string;
  dirty?: boolean;
  changed: boolean;
}
export type Source = { id: string; text: string; citationNumber?: number } & (
  | { kind: "transcript"; startMs?: number; speaker?: string; meetingId?: string; meetingTitle?: string }
  | { kind: "pdf"; documentId?: string; documentName?: string; page?: number }
  | { kind: "screenshot"; startMs?: number }
  | (Omit<ResolvedCitation, "text" | "changed"> & { kind: LocalSourceKind; sourceId: string })
);
export interface Page { page: number; text: string; ocr: boolean }
export interface Screenshot { id: string; startMs?: number | null; preview: string; text: string; ocrError?: string | null; allowGemini: boolean; legacy: boolean }
export type ScreenshotInfo = Pick<Screenshot, "id" | "startMs" | "allowGemini" | "legacy">;
export interface CalendarEvent { id: string; title: string; startMs: number; endMs: number; calendar: string; allDay: boolean; occurrenceKey?: string; seriesKey?: string }
export interface CalendarResult { access: "granted" | "denied" | "restricted" | "writeOnly" | "notDetermined"; events: CalendarEvent[] }
export interface Exports { transcript: string; minutes: string; tickets: string; brief: string }
export interface ExportSnapshot { meetingId: string; cutoffMs: number; documents: Exports; revision?: string; pendingReviews?: number }
export type SummaryProvider = "local" | "ollama" | "gemini_flash";
export type SummaryFormat = "pdf" | "markdown" | "obsidian";
export interface ConsultedFile { sourceId: string; path: string; kind: LocalSourceKind; cited: boolean }
/** Where a hidden passage starts and ends in its sentence. */
export type PrivateMark = [start: number, end: number];
/** What Gemini marked and, once the person decided something about the sentence, what is hidden instead. */
export interface PrivateSentence { text: string; gemini: PrivateMark[]; yours: PrivateMark[] | null }
/** The place is the number of a page or when a turn starts. The marks are of `reader`, and `pending` is whether the chosen model still has to read it. */
export interface PrivatePage { place: number | null; speaker: string | null; reader: string | null; pending: boolean; sentences: PrivateSentence[] }
/** The preparation text of the interview has no kind. Without `ahead`, Gemini only gets excerpts. In `lost`, what was hidden and is not there with the same words. */
export interface PrivateDocument {
  id: string; name: string; kind: "pdf" | LocalSourceKind | "transcript" | null; ahead: boolean; pages: PrivatePage[];
  lost: { place: number | null; sentence: string }[];
}
export interface PrivateReview { reading: boolean; model: string; documents: PrivateDocument[]; tooLong: string[] }
/** Without `hidden` the sentence goes back to what Gemini marks. */
export interface PrivateDecision { document: string; place: number | null; sentence: string; hidden: PrivateMark[] | null }
export interface FileFocus { sourceId: string; path: string; action: "prefer" | "exclude" }
export interface Answer {
  text: string; sources: Source[]; proposal?: boolean; provider: Provider; model: string; elapsedMs: number; firstTokenMs?: number; retrievalMs?: number;
  automaticOutcome?: "unanswered" | "ignored";
  retryOf?: string;
  contextByKind?: { transcript: number; pdf: number; screenshot?: number; obsidian: number; git: number };
  /** Relative paths in this session's live answer. Not part of answer history. */
  consultedFiles?: ConsultedFile[];
  /** The provider stopped at its output limit. */
  truncated?: boolean;
  /** The text has no citation that can be opened. */
  uncited?: boolean;
  /** The question found code and the answer cites the notes alone. */
  notesOnly?: boolean;
  /** Compare checks which kinds of evidence have an openable citation. */
  comparison?: boolean;
  /** Notes and repositories did not answer in time and are missing from the evidence. */
  localSearchTimedOut?: boolean;
  localSearchFailed?: boolean;
}
export interface SavedAnswer {
  sourceChanged?: boolean;
  reviewPinned?: boolean;
  id: string;
  question: string;
  createdAt: string;
  automatic: boolean;
  focusSegmentId?: string | null;
  answer: Answer;
}
export interface SummaryResult { markdown: string; blocks: number; fallbackBlocks: number; suggested: number; synthesisFallback?: boolean }
export interface SummaryDraft { markdown: string | null; previous: string | null; needsReview?: boolean; revision?: string }
export interface Device { id: string; name: string; is_default: boolean }
export interface CaptureOptions { micDevice: string; systemDevice: string; systemIsInput: boolean; processId?: number; model: string; retainAudio: boolean }
export type AudioSignal = "missing" | "quiet" | "audible";
export interface CaptureStatus {
  meetingId: string; channel: Channel; state: "starting" | "live" | "gap" | "idle"; detail?: string; level: number;
  transcription?: { state: "failed" | "recovering"; detail: string; retryAvailable: boolean };
}
export interface CaptionEvent { meetingId: string; segment: Caption; isFinal: boolean; confirmed?: Segment }
export interface Download { engine: string; model_id: string; percent: number; status: string }

export const commands = {
  probeAudio: (options: CaptureOptions) => invoke<[AudioSignal, AudioSignal] | null>("wb_probe_audio", { options }),
  stopAudioProbe: () => invoke<void>("wb_stop_audio_probe"),
  librarySearch: (query: string, decisions: boolean, series?: string) => invoke<LibraryEvidence[]>("wb_library_search", { query, decisions, series }),
  markedTurns: (meetingId: string) => invoke<string[]>("wb_marked_turns", { meetingId }),
  markTurn: (meetingId: string, segmentId: string, marked: boolean) => invoke<void>("wb_mark_turn", { meetingId, segmentId, marked }),
  libraryCounts: () => invoke<MeetingCounts[]>("wb_library_counts"),
  seriesAgenda: (meetingId: string, selected: boolean) => invoke<Reminder[]>("wb_series_agenda", { meetingId, selected }),
  closeReminder: (reference: ReminderReference, closed: boolean) => invoke<void>("wb_close_reminder", { reference, closed }),
  list: () => invoke<Meeting[]>("wb_list_meetings"),
  create: (args: {
    title: string;
    profile: Profile;
    language?: TranscriptionLanguage;
    brief?: string;
    calendarEvent?: string;
    sourceMeetingId?: string;
    reuseDocumentIds?: string[];
    geminiDocumentIds?: string[];
    excludedDocumentIds?: string[];
    excludedSourceIds?: string[];
    reminders?: ReminderReference[];
    usePreviousContext?: boolean;
    allowPreviousContextInGemini?: boolean;
    options?: MeetingOptions;
  }) => invoke<Meeting>("wb_create_meeting", args),
  meeting: (meetingId: string) => invoke<MeetingRecord>("wb_meeting", { meetingId }),
  answers: (meetingId: string) => invoke<SavedAnswer[]>("wb_answers", { meetingId }),
  pinAnswer: (meetingId: string, answerId: string, pinned: boolean) => invoke<void>("wb_pin_answer", { meetingId, answerId, pinned }),
  deleteMeeting: (meetingId: string) => invoke<void>("wb_delete_meeting", { meetingId }),
  recordingInfo: (meetingId: string) => invoke<{ files: number; bytes: number }>("wb_recording_info", { meetingId }),
  segmentAudio: (meetingId: string, segmentId: string) => invoke<string | null>("wb_segment_audio", { meetingId, segmentId }),
  deleteRecordings: (meetingId: string) => invoke<void>("wb_delete_recordings", { meetingId }),
  start: (meetingId: string, options: CaptureOptions) => invoke<{
    globalShortcut: boolean;
    shortcutError?: string;
    screenshotShortcut: boolean;
    screenshotShortcutError?: string;
  }>("wb_start_capture", { meetingId, options }),
  windowPrivacy: () => invoke<boolean>("wb_get_window_privacy"),
  setWindowPrivacy: (enabled: boolean) => invoke<void>("wb_set_window_privacy", { enabled }),
  overlayMode: (enabled: boolean, focus = false) => invoke("wb_set_overlay_mode", { enabled, focus }),
  startOverlayResize: (upper: boolean, minimumHeight?: number) => invoke("wb_start_overlay_resize", { upper, minimumHeight }),
  changeSources: (meetingId: string, options: CaptureOptions) => invoke("wb_change_capture_sources", { meetingId, options }),
  retryTranscription: (meetingId: string, channel: Channel) => invoke<void>("wb_retry_transcription", { meetingId, channel }),
  pause: (meetingId: string) => invoke("wb_pause_capture", { meetingId }),
  end: (meetingId: string) => invoke("wb_end_capture", { meetingId }),
  devices: async () => JSON.parse(await invoke<string>("list_audio_devices")) as { inputs: Device[]; outputs: Device[] },
  processes: () => invoke<{ pid: number; name: string }[]>("wb_output_processes"),
  models: async () => JSON.parse(await invoke<string>("list_local_stt_engines")) as { engine: string; models: { definition: { model_id: string }; is_downloaded: boolean }[] }[],
  download: (engine: string, modelId: string) => invoke("download_local_stt_model", { engine, modelId }),
  cancelDownload: (engine: string, modelId: string) => invoke("cancel_model_download", { engine, modelId }),
  search: (meetingId: string, query: string) => invoke<{ sources: Source[]; issue?: "partial_timeout" | "index_unavailable" }>("wb_search", { meetingId, query }),
  review: (meetingId: string, segmentId: string, review: Review) => invoke("wb_review_segment", { meetingId, segmentId, review }),
  ask: (ask: { requestId: string; meetingId: string; provider: Provider; model?: string; question: string; audioConsent: boolean; focusSegmentId?: string; focusedQuestion?: boolean; turnAction?: "clarify" | "compare"; automatic?: boolean; previousReplyId?: string; responseLength: ResponseLength; retryOf?: string; fileFocus?: FileFocus[] }) => invoke<Answer>("wb_ask", { ask }),
  cancel: (requestId: string) => invoke("wb_cancel", { requestId }),
  calendar: (fromMs: number, toMs: number, requestAccess: boolean) => invoke<CalendarResult>("wb_calendar_events", { fromMs, toMs, requestAccess }),
  openCalendarSettings: () => invoke<void>("wb_open_calendar_settings", {}),
  pdf: (path: string) => invoke<Page[]>("wb_pdf_pages", { path }),
  profileDocuments: (profile: Profile) => invoke<Document[]>("wb_profile_documents", { profile }),
  setDocumentConsent: (meetingId: string, documentId: string, allow: boolean) => invoke<void>("wb_set_document_consent", { meetingId, documentId, allow }),
  addPdf: (name: string, pages: Page[], meetingId?: string, profile?: Profile, currentMeetingId?: string) => invoke<Document>("wb_add_document", { name, pages, meetingId, profile, currentMeetingId }),
  removePdf: (meetingId: string, documentId: string) => invoke("wb_remove_document", { meetingId, documentId }),
  page: (meetingId: string, documentId: string, page: number) => invoke<Page>("wb_document_page", { meetingId, documentId, page }),
  localSources: (scope: { meetingId?: string; profile?: Profile }) => invoke<LocalSource[]>("wb_local_context_list", scope),
  linkLocalSource: (source: LocalSourceInput) => invoke<LocalSource>("wb_local_context_link", { source }),
  setLocalSourceAccess: (sourceId: string, access: Pick<LocalSource, "allowGemini" | "wholeFiles">) => invoke<LocalSource>("wb_local_context_update", { sourceId, ...access }),
  undecidedLocalSources: () => invoke<UndecidedSource[]>("wb_local_context_undecided", {}),
  decideWholeFiles: (choices: { id: string; wholeFiles: boolean }[]) => invoke<void>("wb_local_context_decide", { choices }),
  reindexLocalSource: (sourceId: string) => invoke("wb_local_context_reindex", { sourceId }),
  unlinkLocalSource: (sourceId: string) => invoke("wb_local_context_unlink", { sourceId }),
  suggestRepo: (path: string) => invoke<{ path: string; label: string } | null>("wb_local_context_suggest_repo", { path }),
  resolveLocalCitation: (meetingId: string, citationId: string) => invoke<ResolvedCitation>("wb_local_context_resolve", { meetingId, citationId }),
  openLocalCitation: (meetingId: string, citationId: string) => invoke("wb_local_context_open", { meetingId, citationId }),
  exports: (meetingId: string) => invoke<ExportSnapshot>("wb_preview_exports", { meetingId }),
  save: (meetingId: string, directory: string, snapshot: ExportSnapshot) => invoke<string[]>("wb_export", { meetingId, directory, snapshot }),
  revealExport: (path: string) => invoke<void>("wb_reveal_export", { path }),
  summaryDraft: (meetingId: string) => invoke<SummaryDraft>("wb_summary_draft", { meetingId }),
  saveSummaryDraft: (meetingId: string, markdown: string, preservePrevious = false, reviewRevision?: string) =>
    invoke<void>("wb_save_summary_draft", { meetingId, markdown, preservePrevious, reviewRevision }),
  generateSummary: (meetingId: string, provider: SummaryProvider, model: string | undefined, allowRemote: boolean) =>
    invoke<SummaryResult>("wb_generate_summary", { meetingId, provider, model, allowRemote }),
  cancelSummary: (meetingId: string) => invoke<void>("wb_cancel_summary", { meetingId }),
  setMeetingOptions: (meetingId: string, options: MeetingOptions) => invoke<MeetingOptions>("wb_set_meeting_options", { meetingId, options }),
  privateNotes: (meetingId: string) => invoke<PrivateReview>("wb_private_notes", { meetingId }),
  readPrivateNotes: (meetingId: string, again: boolean) => invoke<void>("wb_read_private_notes", { meetingId, again }),
  choosePrivate: (meetingId: string, decisions: PrivateDecision[]) => invoke<void>("wb_choose_private", { meetingId, decisions }),
  prepareProvider: (provider: Provider, model: string | undefined, meetingId: string) => invoke<void>("wb_prepare_provider", { choice: { provider, model, meetingId } }),
  exportSummary: (meetingId: string, markdown: string, format: SummaryFormat) =>
    invoke<string | null>("wb_export_summary", { meetingId, markdown, format }),
  screenshotPreview: () => invoke<string | null>("wb_screenshot_preview"),
  screenshots: (meetingId: string) => invoke<ScreenshotInfo[]>("wb_screenshots", { meetingId }),
  screenshot: (meetingId: string, screenshotId?: string) => invoke<Screenshot | null>("wb_screenshot", { meetingId, screenshotId }),
  attachScreenshot: (meetingId: string, preview: string, replaceId?: string, observedAt?: number) => invoke<Screenshot>("wb_attach_screenshot", { meetingId, preview, replaceId, observedAt }),
  removeScreenshot: (meetingId: string, screenshotId: string) => invoke("wb_remove_screenshot", { meetingId, screenshotId }),
  setScreenshotConsent: (meetingId: string, screenshotId: string, allow: boolean) => invoke<void>("wb_set_screenshot_consent", { meetingId, screenshotId, allow }),
  setSecret: (kind: string, value: string) => invoke("wb_set_secret", { kind, value }),
  hasSecret: (kind: string) => invoke<boolean>("wb_has_secret", { kind }),
  geminiAccess: () => invoke<GeminiAccess>("wb_gemini_access_status"),
  authorizeGemini: () => invoke<void>("wb_authorize_gemini"),
  localGeminiStatus: () => invoke<LocalGeminiStatus>("wb_local_gemini_status"),
  configureLocalGemini: (passphrase: string, importExisting: boolean, value?: string) =>
    invoke<void>("wb_configure_local_gemini", { passphrase, importExisting, value }),
  unlockLocalGemini: (passphrase: string) => invoke<void>("wb_unlock_local_gemini", { passphrase }),
  lockLocalGemini: () => invoke<void>("wb_lock_local_gemini"),
  publish: (meetingId: string, server: string, snapshot: ExportSnapshot) => invoke<string>("wb_publish", { meetingId, server, snapshot }),
};
export const on = <T,>(name: string, callback: (payload: T) => void) => listen<T>(name, (event) => callback(event.payload));

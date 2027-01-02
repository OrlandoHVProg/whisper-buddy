import { commands, type CaptureOptions, type Document, type LocalSource, type Profile, type Provider, type TranscriptionLanguage } from "./api";
import type { Translate } from "./i18n";
import type { DraftLocalSource } from "./LocalSources";

export interface SessionDraft {
  title: string;
  profile: Profile;
  language: TranscriptionLanguage;
  brief: string;
  captureModel: string;
  captureModelManual?: boolean;
  provider: Provider;
  model: string;
  models?: Partial<Record<Provider, string>>;
  auto: boolean;
  retainAudio: boolean;
  audioConsent: boolean;
  /** Undefined until the person answers. It counts as no. */
  readAhead?: boolean;
  notesModel?: string;
  pdfPaths: string[];
  geminiPdfPaths?: string[];
  geminiDocumentIds?: string[];
  // Profile files are offered, never added on their own. Only the ones chosen here reach the session.
  includedDocumentIds?: string[];
  includedSourceIds?: string[];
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

export function selectDraftProvider(draft: SessionDraft, provider: Provider): SessionDraft {
  if (provider === draft.provider) return draft;
  const models = { ...draft.models, [draft.provider]: draft.model };
  return { ...draft, models, provider, model: models[provider] ?? "", audioConsent: false };
}

export function selectDraftProfile(draft: SessionDraft, profile: Profile): SessionDraft {
  if (profile === draft.profile) return draft;
  // A new destination must not inherit the previous profile's grants or publish a draft source to it.
  return {
    ...draft, profile, audioConsent: false, readAhead: undefined,
    geminiPdfPaths: [], geminiDocumentIds: [], includedDocumentIds: [], includedSourceIds: [],
    localSources: draft.localSources.map(source => ({
      ...source, scope: "meeting", allowGemini: false, wholeFiles: false, previously: undefined,
    })),
    reuse: draft.reuse && { ...draft.reuse, usePreviousContext: false, allowPreviousContextInGemini: false },
  };
}

/** Only an interview keeps something back from who listens, and only Gemini Flash reads ahead. */
export function canReadAhead(profile: Profile, provider: Provider) {
  return profile === "interview" && provider === "gemini_flash";
}

/** The question has no answer chosen beforehand, and it only appears if there is something to read. */
export function asksToReadAhead(draft: SessionDraft, sources: readonly Pick<LocalSource, "kind" | "allowGemini">[]) {
  return canReadAhead(draft.profile, draft.provider) && (
    sources.some(source => source.kind === "obsidian" && source.allowGemini)
    || !!(draft.reuse?.usePreviousContext && draft.reuse.allowPreviousContextInGemini));
}

/** Match MODELS in private_notes.rs. The first one is for who did not choose. */
export const notesModels: Record<string, string> = {
  "gemini-3.5-flash-lite": "Gemini 3.5 Flash-Lite",
  "gemini-4-hydrogen": "Gemini 4 Hydrogen",
};

export function effectiveTranscriptionLanguage(model: string, language: TranscriptionLanguage) {
  return model === "parakeet-ultra" ? "auto" : language;
}

/** Match response_model in providers.rs. An empty field requests the provider default. */
export function validResponseModel(value: string) {
  return /^[a-zA-Z0-9._:-]{0,100}$/.test(value.trim());
}

type AudioSources = Pick<CaptureOptions, "micDevice" | "systemDevice" | "systemIsInput" | "processId">;

export function validateCaptureSource(capture: AudioSources, t: Translate, defaultMic?: string) {
  const mic = capture.micDevice === "default" ? defaultMic : capture.micDevice;
  if (capture.systemIsInput && (!capture.systemDevice || capture.systemDevice === "default" || capture.systemDevice === mic)) {
    return t("En Ajustes, elige una entrada virtual distinta del micrófono o usa la salida del sistema.",
      "In Settings, choose a virtual input other than the microphone or use system output.");
  }
}

/** Recheck only explicit choices. macOS resolves the current defaults at capture time. */
export async function verifyCaptureSources(capture: AudioSources, t: Translate, processName?: string): Promise<void> {
  const { micDevice, systemDevice, systemIsInput, processId } = capture;
  const explicitMic = micDevice && micDevice !== "default";
  const explicitRemote = systemDevice && systemDevice !== "default";
  if (systemIsInput || explicitMic || explicitRemote) {
    const { inputs, outputs } = await commands.devices();
    if (explicitMic && !inputs.some(input => input.id === micDevice)) {
      throw new Error(t(`El micrófono «${micDevice}» ya no está disponible. Elige otro en Ajustes.`,
        `Microphone “${micDevice}” is unavailable. Choose another in Settings.`));
    }
    const problem = validateCaptureSource(capture, t, inputs.find(input => input.is_default)?.id);
    if (problem) throw new Error(problem);
    if (explicitRemote && !(systemIsInput ? inputs : outputs).some(device => device.id === systemDevice)) {
      throw new Error(t(`El dispositivo «${systemDevice}» ya no está disponible. Revisa la fuente remota en Ajustes.`,
        `Device “${systemDevice}” is unavailable. Check your remote source in Settings.`));
    }
  }
  if (!systemIsInput && processId != null) {
    const processes = await commands.processes();
    if (!processName || !processes.some(app => app.pid === processId && app.name === processName)) {
      throw new Error(t("La aplicación de audio ya no coincide. Actualiza las fuentes y vuelve a elegirla en Ajustes.",
        "The audio app no longer matches. Refresh the sources and select it again in Settings."));
    }
  }
}

export interface DraftDocument {
  kind: "profile" | "copy" | "file";
  key: string;
  name: string;
  included: boolean;
  allowed: boolean;
}

export function draftDocuments(draft: SessionDraft, inherited: readonly Document[]): DraftDocument[] {
  const document = ({ id, name }: Document, kind: "profile" | "copy"): DraftDocument => {
    const included = kind === "copy" || !!draft.includedDocumentIds?.includes(id);
    // Never use allowGemini from the previous meeting. Consent belongs to the new meeting.
    return { kind, key: id, name, included, allowed: included && !!draft.geminiDocumentIds?.includes(id) };
  };
  return [
    ...inherited.map(doc => document(doc, "profile")),
    ...(draft.reuse?.documents ?? []).map(doc => document(doc, "copy")),
    ...draft.pdfPaths.map(path => ({
      kind: "file" as const, key: path, name: path.split(/[\\/]/).pop() || path,
      included: true, allowed: !!draft.geminiPdfPaths?.includes(path),
    })),
  ];
}

/** The backend stores what a session leaves out of its profile. */
export function leftOut(profileFiles: readonly { id: string }[], included: readonly string[] = []) {
  return profileFiles.filter(({ id }) => !included.includes(id)).map(({ id }) => id);
}

export function withSelection(values: readonly string[] = [], id: string, selected: boolean) {
  if (selected) return values.includes(id) ? [...values] : [...values, id];
  return values.filter(value => value !== id);
}

export function toggleDraftDocument(draft: SessionDraft, doc: DraftDocument, field: "include" | "allow", checked: boolean): SessionDraft {
  const { key, kind } = doc;
  const consent = kind === "file" ? "geminiPdfPaths" : "geminiDocumentIds";
  const allowed = field === "allow" && checked && doc.included;
  const next = { ...draft, [consent]: withSelection(draft[consent], key, allowed) };
  if (field === "include") {
    if (kind === "profile") next.includedDocumentIds = withSelection(draft.includedDocumentIds, key, checked);
    if (kind === "file") next.pdfPaths = withSelection(draft.pdfPaths, key, checked);
    if (kind === "copy" && draft.reuse && !checked) {
      next.reuse = { ...draft.reuse, documents: draft.reuse.documents.filter(item => item.id !== key) };
    }
  }
  return next;
}

import { afterEach, describe, expect, it, vi } from "vitest";
import { commands, type CalendarEvent, type CaptureOptions, type Document } from "./api";
import { nearestCalendarEvent } from "./CalendarPicker";
import catalog from "../../src-tauri/src/stt/local_engines/model_registry.rs?raw";
import { asksToReadAhead, draftDocuments, effectiveTranscriptionLanguage, leftOut, selectDraftProfile, selectDraftProvider,
  toggleDraftDocument, validResponseModel, validateCaptureSource, verifyCaptureSources, type SessionDraft } from "./setupPolicy";
import { captureModels, draftLanguage } from "./SessionSetup";

const pdf: Document = { id: "p", name: "Proposal.pdf", pageCount: 1, ocrPages: 0, allowGemini: false };
const draft: SessionDraft = {
  title: "Test", profile: "meeting", language: "auto", brief: "", captureModel: "parakeet-ultra",
  provider: "gemini_live", model: "custom-live", models: { gemini_flash: "custom-flash" },
  auto: true, retainAudio: true, audioConsent: true,
  pdfPaths: ["/new.pdf"], geminiPdfPaths: ["/new.pdf"], geminiDocumentIds: ["p", "copy"],
  localSources: [{ kind: "git", path: "/demo", scope: "profile", allowGemini: true, wholeFiles: true, previously: { allowGemini: true, wholeFiles: true } }],
  includedSourceIds: ["repo"], includedDocumentIds: ["p"],
  reuse: {
    meetingId: "previous", title: "Sprint", createdAt: "2026-01-01", hasConversation: true,
    documents: [{ ...pdf, id: "copy", meetingId: "previous", allowGemini: true }],
    usePreviousContext: true, allowPreviousContextInGemini: true,
  },
};

describe("session setup", () => {
  afterEach(() => { vi.restoreAllMocks(); });
  it("shows approximate decimal download sizes in sync with the native model catalog", () => {
    for (const model of Object.values(captureModels)) {
      const entry = catalog.split("ModelDefinition {").find(part => part.includes(`engine: "${model.engine}"`));
      const bytes = entry?.match(/size_bytes:\s*([\d_]+)/)?.[1];
      expect(bytes).toBeDefined();
      expect(model.sizeMB).toBe(Math.round(Number(bytes?.replaceAll("_", "")) / 1_000_000));
    }
  });

  it("highlights a single current or upcoming occurrence without changing calendar order", () => {
    const base: CalendarEvent = { id: "series", title: "Sprint", calendar: "Work", seriesKey: "work",
      startMs: 100, endMs: 200, allDay: false };
    const next = { ...base, startMs: 300, endMs: 400 };
    const events = [{ ...base, allDay: true, endMs: 800 }, next, base];
    expect(nearestCalendarEvent(events, 99)).toBe(base);
    expect(nearestCalendarEvent(events, 100)).toBe(base);
    expect(nearestCalendarEvent(events, 200)).toBe(next);
    expect(nearestCalendarEvent(events, 401)).toBeUndefined();
    expect(events[1]).toBe(next);
  });
  it("recalls model overrides, including an explicit reset, without granting Live audio on return", () => {
    const flash = selectDraftProvider(draft, "gemini_flash");
    expect(flash.model).toBe("custom-flash");
    const local = selectDraftProvider({ ...flash, model: "" }, "ollama");
    const live = selectDraftProvider({ ...local, model: "local:2" }, "gemini_live");
    expect(live).toMatchObject({ model: "custom-live", audioConsent: false });
    expect(selectDraftProvider(live, "ollama").model).toBe("local:2");
    expect(selectDraftProvider(live, "gemini_flash").model).toBe("");
  });

  it("resets sharing and the files chosen from the profile on a profile change without discarding the user's files", () => {
    const next = selectDraftProfile({ ...draft, readAhead: true }, "interview");
    expect(next).toMatchObject({ profile: "interview", audioConsent: false, readAhead: undefined, pdfPaths: draft.pdfPaths,
      geminiPdfPaths: [], geminiDocumentIds: [], includedSourceIds: [], includedDocumentIds: [],
      reuse: { usePreviousContext: false, allowPreviousContextInGemini: false },
      localSources: [{ path: "/demo", scope: "meeting", allowGemini: false, wholeFiles: false, previously: undefined }],
    });
    expect(draftDocuments(next, [pdf]).every(doc => !doc.allowed)).toBe(true);
    expect(draft.localSources[0]).toMatchObject({ allowGemini: true, wholeFiles: true });
  });

  it("revokes grants on exclusion, removal and re-add, even for equal file names", () => {
    const initial = { ...draft, pdfPaths: ["/Proposal.pdf"], geminiPdfPaths: ["/Proposal.pdf"] };
    const [profile, copy, picked] = draftDocuments(initial, [pdf]);
    expect([profile, copy, picked].every(doc => doc.allowed)).toBe(true);
    const excluded = toggleDraftDocument(initial, profile, "include", false);
    expect(excluded.geminiDocumentIds).toEqual(["copy"]);
    expect(draftDocuments(excluded, [pdf])[0]).toMatchObject({ included: false, allowed: false });
    const readded = toggleDraftDocument(excluded, profile, "include", true);
    expect(draftDocuments(readded, [pdf])[0]).toMatchObject({ included: true, allowed: false });
    const withoutCopy = toggleDraftDocument(readded, copy, "include", false);
    expect(withoutCopy.geminiDocumentIds).toEqual([]);
    expect(withoutCopy.reuse?.documents).toEqual([]);
    const withoutFile = toggleDraftDocument(withoutCopy, picked, "include", false);
    expect(withoutFile.geminiPdfPaths).toEqual([]);
    expect(withoutFile.pdfPaths).toEqual([]);
  });

  it("asks whether Gemini may read the notes only when an interview has some it may receive", () => {
    const interview = { ...selectDraftProfile(draft, "interview"), provider: "gemini_flash" as const };
    const notes = { kind: "obsidian" as const, allowGemini: true };
    expect(asksToReadAhead(interview, [notes])).toBe(true);
    expect(asksToReadAhead(interview, [{ ...notes, allowGemini: false }, { kind: "git", allowGemini: true }])).toBe(false);
    expect(asksToReadAhead({ ...interview, provider: "ollama" }, [notes])).toBe(false);
    expect(asksToReadAhead({ ...interview, profile: "meeting" }, [notes])).toBe(false);
    const previous = { ...interview.reuse!, usePreviousContext: true, allowPreviousContextInGemini: true };
    expect(asksToReadAhead({ ...interview, reuse: previous }, [])).toBe(true);
    expect(asksToReadAhead({ ...interview, reuse: { ...previous, allowPreviousContextInGemini: false } }, [])).toBe(false);
  });

  it("offers profile files without adding them until they are chosen", () => {
    const fresh = { ...draft, pdfPaths: [], geminiDocumentIds: [], includedDocumentIds: undefined, reuse: undefined };
    expect(draftDocuments(fresh, [pdf])).toMatchObject([{ included: false, allowed: false }]);
    expect(leftOut([{ id: "repo" }, { id: "notes" }])).toEqual(["repo", "notes"]);
    expect(leftOut([{ id: "repo" }, { id: "added later" }], ["repo", "unlinked"])).toEqual(["added later"]);
    const chosen = toggleDraftDocument(fresh, draftDocuments(fresh, [pdf])[0], "include", true);
    expect(draftDocuments(chosen, [pdf])).toMatchObject([{ included: true, allowed: false }]);
    expect(leftOut([pdf], chosen.includedDocumentIds)).toEqual([]);
  });

  it("follows language until a model is chosen manually and reports the decoder language", () => {
    expect(draftLanguage(draft, "en")).toMatchObject({ language: "en", captureModel: "whisper-turbo" });
    const preferred = draftLanguage({ ...draft, captureModelManual: true }, "es");
    expect(preferred.captureModel).toBe("parakeet-ultra");
    expect(effectiveTranscriptionLanguage(preferred.captureModel, preferred.language)).toBe("auto");
    expect(effectiveTranscriptionLanguage("whisper-turbo", "es")).toBe("es");
  });

  it("mirrors the backend model and virtual-input constraints", () => {
    expect(validResponseModel("")).toBe(true);
    expect(validResponseModel(" test-model_1.2:3 ")).toBe(true);
    for (const invalid of ["custom/name", "a".repeat(101), "abc def", "máquina"]) expect(validResponseModel(invalid)).toBe(false);
    const capture: CaptureOptions = { micDevice: "default", systemDevice: "", systemIsInput: true,
      model: "whisper-turbo", retainAudio: false };
    const t = (_es: string, en: string) => en;
    for (const systemDevice of ["", "default", "mic"]) {
      expect(validateCaptureSource({ ...capture, systemDevice }, t, "mic")).toBeTruthy();
    }
    expect(validateCaptureSource({ ...capture, systemDevice: "virtual" }, t, "mic")).toBeUndefined();
    expect(validateCaptureSource({ ...capture, systemIsInput: false }, t, "mic")).toBeUndefined();
  });

  it("rechecks the selected input and output before starting, including a changed default mic", async () => {
    const t = (_es: string, en: string) => en;
    const capture = { micDevice: "default", systemDevice: "wire", systemIsInput: true };
    vi.spyOn(commands, "devices").mockResolvedValue({
      inputs: [{ id: "wire", name: "wire", is_default: true }, { id: "mic", name: "mic", is_default: false }],
      outputs: [{ id: "speaker", name: "speaker", is_default: true }],
    });
    await expect(verifyCaptureSources(capture, t)).rejects.toThrow("virtual input");
    await expect(verifyCaptureSources({ ...capture, micDevice: "mic" }, t)).resolves.toBeUndefined();
    await expect(verifyCaptureSources({ ...capture, systemDevice: "gone", systemIsInput: false }, t)).rejects.toThrow("gone");
    await expect(verifyCaptureSources({ ...capture, micDevice: "gone" }, t)).rejects.toThrow("gone");
  });

  it("requires a fresh PID and matching application name, without querying processes for system audio", async () => {
    const t = (_es: string, en: string) => en;
    const capture = { micDevice: "default", systemDevice: "default", systemIsInput: false };
    const apps = vi.spyOn(commands, "processes").mockResolvedValue([{ pid: 7, name: "Conference" }]);
    await verifyCaptureSources(capture, t);
    expect(apps).not.toHaveBeenCalled();
    await expect(verifyCaptureSources({ ...capture, processId: 7 }, t, "Conference")).resolves.toBeUndefined();
    await expect(verifyCaptureSources({ ...capture, processId: 7 }, t, "Other")).rejects.toThrow("audio app");
    await expect(verifyCaptureSources({ ...capture, processId: 10 }, t, "Conference")).rejects.toThrow("audio app");
    await expect(verifyCaptureSources({ ...capture, processId: 7 }, t)).rejects.toThrow("audio app");
  });
});

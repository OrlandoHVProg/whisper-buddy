import type { FileFocus, LocalSource } from "./api";

export const maxFocusedFiles = 8;
type FileRef = Pick<FileFocus, "sourceId" | "path">;
export type FocusOption = FileFocus["action"] | "normal";

export const fileKey = (file: FileRef) => JSON.stringify([file.sourceId, file.path]);

export function updateFileFocus(current: FileFocus[], file: FileRef, action: FocusOption): FileFocus[] {
  const pos = current.findIndex((entry) => fileKey(entry) === fileKey(file));
  if (action === "normal") return current.filter((_, index) => pos !== index);
  const choice: FileFocus = { sourceId: file.sourceId, path: file.path, action };
  if (pos >= 0) return current.map((entry, index) => index === pos ? choice : entry);
  return current.length < maxFocusedFiles ? [...current, choice] : current;
}

export function eligibleSource(file: FileRef, sources?: LocalSource[]) {
  return sources?.find((source) => source.id === file.sourceId && source.allowGemini && source.files > 0);
}

/** Only an independent typed submission can consume these one-shot choices. */
export function focusForQuestion(choices: FileFocus[], request: {
  automatic: boolean; focusSegmentId?: string; retry: boolean; action: "reply" | "clarify" | "compare";
}) {
  if (request.automatic || request.focusSegmentId || request.retry || request.action !== "reply") return undefined;
  return choices.length ? choices : undefined;
}

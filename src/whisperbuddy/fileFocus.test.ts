import { describe, expect, it } from "vitest";
import type { ConsultedFile, FileFocus, LocalSource } from "./api";
import { eligibleSource, focusForQuestion, maxFocusedFiles, updateFileFocus } from "./fileFocus";

const file: ConsultedFile = { sourceId: "repo-a", path: "src/queue.ts", kind: "git", cited: true };
const source: LocalSource = {
  id: "repo-a", kind: "git", label: "Queue", path: "project",
  scope: { kind: "meeting", id: "one" }, allowGemini: true, wholeFiles: false, files: 2,
};
const request = { automatic: false, retry: false, action: "reply" } as const;

describe("next written question", () => {
  it("only sends the relative file reference and action, separating identical paths across sources", () => {
    const a = updateFileFocus([], file, "prefer");
    const b = updateFileFocus(a, { ...file, sourceId: "repo-b" }, "exclude");
    expect(a).toEqual([{ action: "prefer", sourceId: "repo-a", path: "src/queue.ts" }]);
    expect(b).toEqual([...a, { action: "exclude", sourceId: "repo-b", path: "src/queue.ts" }]);
    expect(updateFileFocus(b, file, "normal")).toEqual([b[1]]);
    expect(updateFileFocus(b, file, "exclude")).toEqual([{ ...a[0], action: "exclude" }, b[1]]);
  });

  it("allows edits at the eight-file limit without silently discarding an exclusion", () => {
    const choices: FileFocus[] = Array.from({ length: 8 }, (_, i) => ({
      action: "exclude", path: `f${i}.md`, sourceId: "manual",
    }));
    expect(maxFocusedFiles).toBe(8);
    expect(updateFileFocus(choices, file, "prefer")).toBe(choices);
    expect(updateFileFocus(choices, choices[0], "prefer")[0].action).toBe("prefer");
    expect(updateFileFocus(choices, choices[0], "normal")).toHaveLength(7);
  });

  it("never applies the next typed question's preferences to streaming replies, turn actions or retries", () => {
    const choices = updateFileFocus([], file, "exclude");
    expect(focusForQuestion(choices, request)).toEqual(choices);
    expect(focusForQuestion([], request)).toBeUndefined();
    expect(focusForQuestion(choices, { ...request, automatic: true })).toBeUndefined();
    expect(focusForQuestion(choices, { ...request, focusSegmentId: "turn" })).toBeUndefined();
    expect(focusForQuestion(choices, { ...request, retry: true })).toBeUndefined();
    expect(focusForQuestion(choices, { ...request, action: "clarify" })).toBeUndefined();
    expect(focusForQuestion(choices, { ...request, action: "compare" })).toBeUndefined();
  });

  it("requires a loaded, indexed source with current Gemini permission", () => {
    expect(eligibleSource(file, [source])).toBe(source);
    expect(eligibleSource(file)).toBeUndefined();
    expect(eligibleSource(file, [{ ...source, allowGemini: false }])).toBeUndefined();
    expect(eligibleSource(file, [{ ...source, id: "other" }])).toBeUndefined();
    expect(eligibleSource(file, [{ ...source, files: 0 }])).toBeUndefined();
  });
});

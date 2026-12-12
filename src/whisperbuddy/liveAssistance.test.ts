import { describe, expect, it } from "vitest";
import type { Segment } from "./api";
import { assistanceRoute, holdQuestion, replyTarget, turnInstruction } from "./liveAssistance";

const turn = (id: string, startMs: number, overrides?: Partial<Segment>): Segment => ({
  id, startMs, endMs: startMs + 1_000, text: id, originalText: id,
  status: "unreviewed", reviewed: false, channel: "system", ...overrides,
});
const a = turn("a", 0), b = turn("b", 1500), c = turn("c", 3500);
const own = turn("own", 1700, { channel: "mic" });
const waiting = { id: b.id, startMs: b.startMs, action: "reply" } as const;

describe("reply target", () => {
  it("uses only remote speech, even when the most recent turn is the user's", () => {
    expect(replyTarget([own], {})).toEqual({});
    expect(replyTarget([a, own], {}).confirmed).toBe(a);
    expect(replyTarget([a, own], { b })).toEqual({ provisional: b });
    expect(replyTarget([a, b], { b })).toEqual({ confirmed: b });
  });
  it("pins a partial by ID until the matching commit and never falls back when it is dropped", () => {
    expect(replyTarget([a, own, c], { b }, waiting)).toEqual({ provisional: b });
    expect(replyTarget([a, b, own, c], {}, waiting)).toEqual({ confirmed: b });
    expect(replyTarget([a, own, c], {}, waiting)).toEqual({});
    expect(replyTarget([a, { ...own, id: "b" }], {}, waiting)).toEqual({});
  });
  it("keeps the selected language and effective route explicit", () => {
    const es = (spanish: string) => spanish;
    expect(turnInstruction("clarify", { ...b, language: "en-US" }, es)).toContain("one short question");
    expect(turnInstruction("compare", b, es)).toContain("código autorizados");
    expect(assistanceRoute("gemini_live", false, es)).toContain("bloqueado");
    expect(assistanceRoute("gemini_flash", false, es)).toContain("texto");
    expect(assistanceRoute("ollama", false, es)).toContain("local");
  });
  it("retains unresolved items, replacing duplicate IDs without mutating prior state", () => {
    const before = [{id: "a", text: "partial"}, {id: "b", text: "saved"}];
    expect(holdQuestion(before, {id: "a", text: "complete"})).toEqual([{id: "a", text: "complete"}, before[1]]);
    expect(before[0].text).toBe("partial");
  });
});

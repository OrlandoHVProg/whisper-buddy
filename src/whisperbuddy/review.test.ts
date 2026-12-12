import { describe, expect, it } from "vitest";
import type { ExportSnapshot, MeetingRecord, Segment } from "./api";
import { asReview, copyableTickets, differingDurations, isCandidate, nearbyAnswers, needsReview, reviewPriority, reviewQueue, reviewValues, summaryProvider, topics, uncitedDurations } from "./review";

const turn = (id: string, values: Partial<Segment> = {}): Segment => ({
  id, status: "agreed", reviewed: false, text: "30 days.", originalText: "30 days.",
  startMs: 1_000, endMs: 2_000, channel: "system", ...values,
});

describe("decision review", () => {
  it("flags a duration if Live cites the rejection without the proposed value", () => {
    const cited = [{ text: "Approved for 30 days." }, { text: "The change is pending." }];
    const text = "Thirty days were approved [1]. Ninety days remain pending [2].";
    expect(uncitedDurations(text, cited)).toEqual(["Ninety days"]);
    expect(uncitedDurations(text, [...cited, { text: "Propongo 90 días." }])).toEqual([]);
  });

  it("preserves units and avoids claims about missing or unloaded evidence", () => {
    expect(uncitedDurations("72 horas [1]", [{ text: "72 days" }])).toEqual(["72 horas"]);
    expect(uncitedDurations("72 horas [1]", [])).toEqual([]);
    expect(uncitedDurations("72 horas [1]", [{ text: "" }])).toEqual([]);
    expect(uncitedDurations("2 semanas [1]", [{ text: "two weeks" }])).toEqual([]);
  });
  it("saves a speaker correction without validating content or copying capture metadata", () => {
    const source = turn("s", { speaker: "Alex", includeInTickets: true });
    const review = asReview(source, { ...reviewValues(source), speaker: "Lucía" }, false);
    expect(review).toMatchObject({ speaker: "Lucía", confirm: false, includeInTickets: false });
    expect(review).not.toHaveProperty("reviewed");
    expect(review).not.toHaveProperty("originalText");
    expect(needsReview(source)).toBe(true);
    expect(isCandidate(source)).toBe(false);
  });

  it("requires opt-in and a human decision, including for previously reviewed meetings", () => {
    const source = turn("s", { reviewed: true, legacyReview: true, includeInTickets: true });
    expect(isCandidate(source)).toBe(false);
    expect(needsReview(source)).toBe(true);
    expect(asReview(source, reviewValues(source), true).includeInTickets).toBe(false);
    const approved = { ...reviewValues(source), includeInTickets: true };
    expect(asReview(source, approved, true).includeInTickets).toBe(true);
    expect(asReview(source, { ...approved, status: "proposed" }, true).includeInTickets).toBe(false);
  });

  it("explicitly removes a saved link only after confirmation", () => {
    const source = turn("s", { supersedesId: "old" });
    const noLink = { ...reviewValues(source), supersedesId: undefined };
    expect(asReview(source, noLink, false).undoSupersession).toBe(false);
    expect(asReview(source, noLink, true).undoSupersession).toBe(true);
    expect(asReview(source, { ...noLink, supersedesId: "other" }, true).undoSupersession).toBe(false);
  });

  it("groups matching topic names, keeping unrelated turns independent and ordered", () => {
    const groups = topics([turn("1", { topic: " Data   retention " }), turn("2"),
      turn("3", { topic: "data retention", status: "question" }), turn("4")]);
    expect(groups.map(({ turns }) => turns.map(t => t.id))).toEqual([["1", "3"], ["2"], ["4"]]);
  });

  it("flags distinct durations in a shared topic without changing approvals", () => {
    const turns = [
      turn("a", { topic: "Retention", text: "30 days.", reviewed: true }),
      turn("b", { topic: "Retention", text: "¿Ampliamos a 90 días?", status: "question" }),
      turn("c", { topic: "Retention", text: "Keep it for 15 days.", status: "superseded" }),
      turn("d", { text: "20 hours." }),
    ];
    const groups = topics(turns);
    expect(differingDurations(groups[0].turns)).toEqual(["30 days", "90 días"]);
    expect(reviewPriority(groups[0])).toBeLessThan(reviewPriority(groups[1]));
    expect(differingDurations([turns[0], turns[3]])).toEqual([]);
    expect(turns[1].reviewed).toBe(false);
  });

  it("recognizes bilingual spoken durations and keeps the original evidence", () => {
    const agreed = turn("a", { text: "We agree to retain customer data for thirty days.", reviewed: true });
    const proposed = turn("b", { text: "Propongo ampliar el plazo a noventa días.", status: "proposed" });
    expect(differingDurations([agreed, proposed])).toEqual(["thirty days", "noventa días"]);
    expect(differingDurations([agreed, turn("c", { text: "30-day retention" })])).toEqual([]);
    expect(differingDurations([turn("d", { text: "Treinta y dos días, thirty-two days, 32 días." })])).toEqual([]);
    expect(differingDurations([turn("e", { text: "Veintitrés horas, 23.0 hours, 23,0 horas." })])).toEqual([]);
    expect(differingDurations([turn("f", { text: "Two weeks or tres semanas?" })])).toEqual(["Two weeks", "tres semanas"]);
    expect(proposed).toMatchObject({ status: "proposed", reviewed: false });
  });

  it("prioritizes local marks without granting approval or hiding pending classifications when unmarked", () => {
    const turns = [turn("pending"), turn("later", { status: "unreviewed" }), turn("checked", { reviewed: true })];
    const groups = topics(turns);
    const marks = new Set(["later", "checked", "missing"]);
    expect([...reviewQueue(turns, marks)]).toEqual(["pending", "later", "checked"]);
    expect(reviewPriority(groups[1], marks)).toBeLessThan(reviewPriority(groups[0], marks));
    marks.clear();
    expect([...reviewQueue(turns, marks)]).toEqual(["pending"]);
    expect(turns[1]).toMatchObject({ status: "unreviewed", reviewed: false });
    expect(turns.every(turn => !isCandidate(turn))).toBe(true);
  });

  it("keeps the configured text model family and never chooses live audio for a summary", () => {
    expect(summaryProvider("gemini_live")).toBe("gemini_flash");
    expect(summaryProvider("gemini_flash")).toBe("gemini_flash");
    expect(summaryProvider("ollama")).toBe("ollama");
    expect(summaryProvider("demo")).toBe("local");
  });

  it("keeps interview speech separate by question, channel and two-minute window", () => {
    const answers = nearbyAnswers([
      turn("remote", { status: "question" }), turn("one", { channel: "mic" }), turn("remote-2", { text: "Why?" }),
      turn("two", { channel: "mic" }), turn("late", { channel: "mic", startMs: 123000 }),
    ]);
    expect(answers.get("remote")?.map(turn => turn.id)).toEqual(["one"]);
    expect(answers.get("remote-2")?.map(turn => turn.id)).toEqual(["two"]);
  });
});

describe("single ticket clipboard", () => {
  const record: MeetingRecord = {
    meeting: { id: "m", title: "Test", language: "en", profile: "meeting", createdAt: "2026-03-01" },
    gaps: [], documents: [], segments: [turn("a", { text: "Changed after export." })],
  };
  const snapshot: ExportSnapshot = {
    meetingId: "m", cutoffMs: 90000, revision: "r3",
    documents: {
      transcript: '# Transcript · Test\n\n<a id="segment-a"></a>\n\n**01:00 · Alex** · Remote\n\nThirty days.\n\n<a id="segment-b"></a>\n\n**01:30 · Joe**\n\nReady.\n',
      tickets: '# Draft tickets · Test\n\n> Review r3\n\n## Retention\n\n### Acceptance criteria\n\n- [ ] **AC1** · 30 days — [01:00 · Alex](transcripcion.md#segment-a)\n\n## Delivery\n\n- [ ] **AC1** · Ship — [01:30 · Joe](transcripcion.md#segment-b)\n',
      brief: "", minutes: "",
    },
  };
  it("carries the exact cited quote from the same revision without swallowing Markdown checklists", () => {
    const items = copyableTickets(snapshot, record);
    expect(items.map(i => i.title)).toEqual(["Retention", "Delivery"]);
    expect(items[0].markdown).toContain("- [ ] **AC1** · 30 days — (01:00 · Alex)");
    expect(items[0].markdown).toContain("Test · r3");
    expect(items[0].markdown).toContain("Thirty days.");
    expect(items[0].markdown).not.toMatch(/\.md#|Ready\.|Changed after export/);
  });
  it("omits tickets with missing evidence or a mismatched meeting", () => {
    expect(copyableTickets({ ...snapshot, meetingId: "other" }, record)).toEqual([]);
    const documents = { ...snapshot.documents, transcript: "" };
    expect(copyableTickets({ ...snapshot, documents }, record)).toEqual([]);
  });
});

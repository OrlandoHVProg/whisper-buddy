import { describe, expect, it, vi } from "vitest";
import type { Segment } from "./api";
import { applyConfirmedTurn, createLiveTracks } from "./liveCapture";

const turn = (id: string, startMs: number, overrides?: Partial<Segment>): Segment => ({
  id, startMs, endMs: startMs + 1_000, text: id, originalText: id,
  status: "unreviewed", reviewed: false, channel: "system", ...overrides,
});

describe("live transcript continuity", () => {
  it("reconciles delayed turns by meeting time and replaces a stable ID in place", () => {
    const later = turn("mic-turn", 2_000, { channel: "mic" });
    const first = turn("remote-turn", 500);
    const together = applyConfirmedTurn([later], first);
    expect(together).toEqual([first, later]);
    const corrected = { ...first, text: "Requisito confirmado", endMs: 1_600 };
    const confirmed = applyConfirmedTurn(together, corrected);
    expect(confirmed).toEqual([corrected, later]);
    expect(applyConfirmedTurn(confirmed, first)).toBe(confirmed);
  });

  it("keeps a local review and rejects a conflicting replay from another track", () => {
    const reviewed = turn("remote-turn", 0, { reviewed: true, text: "Revisión humana" });
    const saved = [reviewed];
    expect(applyConfirmedTurn(saved, turn(reviewed.id, 0))).toBe(saved);
    expect(applyConfirmedTurn(saved, { ...reviewed, channel: "mic" })).toBe(saved);
  });

  it("updates only the active track snapshot and keeps decoder outages separate from signal loss", () => {
    const tracks = createLiveTracks();
    const notify = vi.fn();
    const unsubscribe = tracks.subscribe(notify);
    const mic = { meetingId: "daily", channel: "mic", state: "live", level: 340 } as const;
    tracks.update(mic);
    tracks.update({ meetingId: "daily", channel: "system", state: "live", level: 480,
      transcription: { state: "failed", detail: "Decoder closed", retryAvailable: true } });
    expect(tracks.get("mic")).toBe(mic);
    expect(tracks.get("system")?.level).toBe(480);
    expect(tracks.hasMissingSignal()).toBe(false);
    tracks.update({ meetingId: "daily", channel: "system", state: "gap", level: 0 });
    expect(tracks.hasMissingSignal()).toBe(true);
    expect(notify).toHaveBeenCalledTimes(3);
    unsubscribe();
    tracks.reset();
    expect(tracks.get("mic")).toBeUndefined();
    expect(notify).toHaveBeenCalledTimes(3);
  });
});

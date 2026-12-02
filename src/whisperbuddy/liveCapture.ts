import type { CaptureStatus, Channel, Segment } from "./api";

export function createLiveTracks() {
  const listeners = new Set<() => void>();
  let tracks: Partial<Record<Channel, CaptureStatus>> = {};
  const notify = () => listeners.forEach((listen) => listen());

  return {
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
    get: (channel: Channel) => tracks[channel],
    hasMissingSignal: () => Object.values(tracks).some(({ state }) => state === "gap"),
    update: (status: CaptureStatus) => {
      tracks[status.channel] = status;
      notify();
    },
    reset: () => { tracks = {}; notify(); },
  };
}

export type LiveTracks = ReturnType<typeof createLiveTracks>;

/** Use the already-persisted row, keeping any more recent manual review. */
export function applyConfirmedTurn(segments: Segment[], confirmed: Segment): Segment[] {
  const index = segments.findIndex(({ id }) => id === confirmed.id);
  if (index !== -1) {
    const previous = segments[index];
    if (previous === confirmed || previous.channel !== confirmed.channel || previous.endMs > confirmed.endMs
      || (previous.reviewed && !confirmed.reviewed)) return segments;
    const next = [...segments];
    next[index] = confirmed;
    return next;
  }
  const later = segments.findIndex(({ startMs }) => startMs > confirmed.startMs);
  return later === -1
    ? [...segments, confirmed]
    : [...segments.slice(0, later), confirmed, ...segments.slice(later)];
}

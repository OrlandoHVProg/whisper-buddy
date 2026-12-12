import type { ExportSnapshot, MeetingRecord, Provider, Review, Segment, Status, SummaryProvider } from "./api";

export function summaryProvider(provider?: Provider): SummaryProvider {
  if (provider === "gemini_flash" || provider === "gemini_live") return "gemini_flash";
  return provider === "ollama" ? "ollama" : "local";
}

export const timestamp = (ms: number) => [Math.floor(ms / 60000), Math.floor(ms / 1000) % 60]
  .map(part => part.toString().padStart(2, "0")).join(":");

export const topicKey = (text?: string | null) => text?.trim().replace(/\s+/gu, " ").toLowerCase() || "";
export const isDecision = (status: Status) => status === "agreed" || status === "requirement";
export const needsReview = (s: Segment) => s.status !== "unreviewed" && (!s.reviewed || s.legacyReview === true);
export const isOpen = (s: Segment) => s.status === "question" || s.status === "proposed";
export const isCandidate = (s: Segment) => isDecision(s.status) && s.reviewed && !s.legacyReview && s.includeInTickets === true;

export function reviewValues(segment: Segment): Review {
  const { text, speaker, status, summary, owner, due, supersedesId, topic } = segment;
  return { text, speaker, status, summary, owner, due, supersedesId, topic: topic ?? undefined,
    includeInTickets: isCandidate(segment) };
}

export function asReview(segment: Segment, values: Review, confirm: boolean): Review {
  // A text-only save must never accidentally approve a suggested classification.
  const undoSupersession = Boolean(segment.supersedesId && !values.supersedesId);
  return {
    ...values, confirm,
    undoSupersession: confirm && undoSupersession,
    includeInTickets: confirm && isDecision(values.status) && values.includeInTickets === true,
  };
}

export interface Topic {
  id: string;
  title: string;
  turns: Segment[];
}

// Speech engines may spell out a number on one track and use digits on the
// other. Compare common spoken counts up to 100 while displaying the quote.
const wordCounts = new Map<string, number>();
for (const words of [
  "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen",
  "cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciséis diecisiete dieciocho diecinueve veinte veintiuno veintidós veintitrés veinticuatro veinticinco veintiséis veintisiete veintiocho veintinueve",
]) words.split(" ").forEach((word, value) => wordCounts.set(word, value));
for (const words of [
  "twenty thirty forty fifty sixty seventy eighty ninety",
  "veinte treinta cuarenta cincuenta sesenta setenta ochenta noventa",
]) words.split(" ").forEach((word, index) => wordCounts.set(word, 20 + 10 * index));
for (const word of ["un", "una"]) wordCounts.set(word, 1);
for (const word of ["veintiún", "veintiuna"]) wordCounts.set(word, 21);
wordCounts.set("cien", 100);
wordCounts.set("one hundred", 100);

function durationCount(amount: string) {
  if (/^\d/.test(amount)) return String(Number(amount.replace(",", ".")));
  const words = amount.toLowerCase().replace(/\s+/gu, " ");
  const simple = wordCounts.get(words);
  if (simple !== undefined) return String(simple);
  const [first, second] = words.split(/(?: y |[- ])/u);
  const tens = wordCounts.get(first);
  if (!second || tens === undefined) return;
  const ones = wordCounts.get(second);
  if (ones && ones < 10) return String(tens + ones);
}

const duration = /\b(\d+(?:[.,]\d+)?|one\s+hundred|(?:twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety)[-\s]+\p{L}+|(?:treinta|cuarenta|cincuenta|sesenta|setenta|ochenta|noventa)\s+y\s+\p{L}+|\p{L}+)(?:\s*|[-‑])(horas?|hours?|d[ií]as?|days?|semanas?|weeks?|mes(?:es)?|months?)\b/giu;

function* durationValues(text: string) {
  for (const match of text.matchAll(duration)) {
    const count = durationCount(match[1]);
    if (count === undefined) continue;
    const label = match[2].toLowerCase();
    const unit = label.startsWith("h") ? "h" : label.startsWith("d") ? "d" : label.startsWith("m") ? "m" : "w";
    yield { count, unit, quote: match[0] };
  }
}

/** Compare literal amounts and units without inferring approval or adding citations. */
export function uncitedDurations(text: string, sources: { text: string }[]): string[] {
  if (!sources.length || sources.some(source => !source.text?.trim())) return [];
  const missing = new Map<string, string>();
  for (const { count, unit, quote } of durationValues(text)) missing.set(count + unit, quote);
  for (const source of sources) {
    if (!missing.size) break;
    for (const { count, unit } of durationValues(source.text)) missing.delete(count + unit);
  }
  return Array.from(missing.values());
}

// Surface possible ambiguities without reclassifying the evidence. Only compare
// durations within one topic the user grouped, never across unrelated decisions.
export function differingDurations(turns: Segment[]): string[] {
  const found = new Map<string, Map<string, string>>();
  for (const turn of turns) {
    if (turn.status === "superseded") continue;
    for (const { unit, count, quote } of durationValues(turn.text)) {
      const numbers = found.get(unit) ?? new Map<string, string>();
      numbers.set(count, quote);
      found.set(unit, numbers);
    }
  }
  return Array.from(found.values()).filter(values => values.size > 1)
    .flatMap(values => Array.from(values.values()));
}

export function reviewQueue(segments: Segment[], marks: ReadonlySet<string>) {
  return new Set(segments.filter(turn => needsReview(turn) || marks.has(turn.id)).map(turn => turn.id));
}

export function reviewPriority(group: Topic, marks?: ReadonlySet<string>) {
  if (marks && group.turns.some(s => marks.has(s.id))) return -1;
  if (group.turns.some(s => s.legacyReview || (s.claims?.length ?? 0) > 1) || differingDurations(group.turns).length) return 0;
  if (group.turns.some(s => isDecision(s.status))) return 1;
  return 2;
}

export function topics(segments: Segment[]): Topic[] {
  const groups = new Map<string, Topic>();
  for (const turn of segments) {
    const key = topicKey(turn.topic);
    const id = key ? "topic:" + key : "turn:" + turn.id;
    const topic = groups.get(id) ?? { id, title: turn.topic?.trim() || turn.summary?.trim() || turn.text, turns: [] };
    topic.turns.push(turn);
    groups.set(id, topic);
  }
  return Array.from(groups.values());
}

// Interview answers are shown as nearby speech, never as proof that the question was answered.
export function nearbyAnswers(segments: Segment[]): Map<string, Segment[]> {
  const answers = new Map<string, Segment[]>();
  let question: Segment | undefined;
  for (const segment of segments) {
    if (segment.channel === "system") {
      if (segment.status === "question" || /[?¿]/.test(segment.text)) {
        question = segment;
        answers.set(question.id, []);
      }
    } else if (question && segment.startMs - question.endMs <= 120000) {
      answers.get(question.id)!.push(segment);
    }
  }
  return answers;
}

// Copy the reviewed snapshot, never reconstruct a ticket from a newer transcription.
// Its companion transcript carries the exact wording seen when exports were opened.
export function copyableTickets(snapshot: ExportSnapshot, record: MeetingRecord) {
  if (record.meeting.id !== snapshot.meetingId) return [];
  const sources = new Map<string, string>();
  for (const match of snapshot.documents.transcript.matchAll(/^<a id="segment-([^"]+)"><\/a>\n\n\*\*[^\n]*\n\n([^\n]+)/gm)) {
    sources.set(match[1], match[2]);
  }
  const heading = snapshot.documents.tickets.split("\n", 1)[0].replace(/^# Draft tickets · /, "");
  return snapshot.documents.tickets.split(/^## /m).slice(1).flatMap(section => {
    const title = section.split("\n", 1)[0].trim();
    let unresolved = false;
    const citations = new Map<string, string>();
    const body = section.replace(/\[((?:\\[^\n]|[^\[\]\\\n])*)\]\(transcripcion\.md#segment-([^\s)]+)\)/g, (_, label: string, id: string) => {
      const excerpt = sources.get(id);
      if (!excerpt) { unresolved = true; return ""; }
      citations.set(id, `- ${label} — ${excerpt}`);
      return `(${label})`;
    });
    if (!title || !citations.size || unresolved || body.includes("transcripcion.md#segment-")) return [];
    const origin = [heading, snapshot.revision].filter(Boolean).join(" · ");
    return [{ title, markdown: `## ${body.trim()}\n\n### Evidence · ${origin}\n\n${Array.from(citations.values()).join("\n")}\n` }];
  });
}

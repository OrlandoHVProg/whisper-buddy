import { describe, expect, it } from "vitest";
import type { PrivateDocument, PrivateReview, PrivateSentence } from "./api";
import { countHidden, decided, decision, hiddenMarks, hiddenWith, isUnread, joined, otherReader, parts, toggled, withCopies } from "./privateMarks";

const sentence = (text: string, gemini: PrivateSentence["gemini"] = [], yours: PrivateSentence["yours"] = null): PrivateSentence => ({ text, gemini, yours });
const shown = (value: PrivateSentence) => parts(value).map(({ start, end, hidden }) => `${hidden ? "-" : "+"}${value.text.slice(start, end)}`);

describe("what is not told", () => {
  const salary = "Ask for 30, never under 27.5, and smile.";

  it("cuts a sentence where something starts or stops being hidden", () => {
    expect(shown(sentence(salary))).toEqual([`+${salary}`]);
    expect(shown(sentence(salary, [[12, 28]]))).toEqual(["+Ask for 30, ", "-never under 27.5", "+, and smile."]);
    expect(shown(sentence(salary, [[0, salary.length]]))).toEqual([`-${salary}`]);
    expect(shown(sentence(""))).toEqual([]);
    // A lone full stop is not something to press.
    expect(parts(sentence("Smile.", [[0, 5]])).map((part) => part.words)).toEqual([true, false]);
  });

  it("joins marks that touch and leaves the spaces out", () => {
    expect(joined(salary, [[11, 18], [18, 28], [0, 3], [5, 5], [3, 4]])).toEqual([[0, 3], [12, 28]]);
    expect(joined(salary, [[0, 20], [4, 7]])).toEqual([[0, 20]]);
  });

  it("changes one part and keeps the rest", () => {
    const marked = sentence(salary, [[0, 3], [12, 28]]);
    const [first, middle] = parts(marked);
    expect(toggled(marked, first)).toEqual([[12, 28]]);
    expect(toggled(marked, middle)).toEqual([[0, 28]]);
    const whole = sentence(salary);
    expect(toggled(whole, parts(whole)[0])).toEqual([[0, salary.length]]);
  });

  it("hides whole words and figures of a selection", () => {
    const from = salary.indexOf("27");
    expect(hiddenWith(sentence(salary), from, from + 2).map(([a, b]) => salary.slice(a, b))).toEqual(["27.5,"]);
    expect(hiddenWith(sentence(salary), 8, 15).map(([a, b]) => salary.slice(a, b))).toEqual(["30, never"]);
    expect(hiddenWith(sentence(salary), 3, 4)).toEqual([]);
    expect(hiddenWith(sentence(salary, [[0, 3]]), 5, 6)).toEqual([[0, 7]]);
  });

  it("keeps what the person hid even if Gemini marked the same, and forgets a click that was taken back", () => {
    const marked = sentence(salary, [[12, 28]]);
    expect(decision("notes", 1, marked, [])).toEqual({ document: "notes", place: 1, sentence: salary, hidden: [] });
    expect(decision("notes", 1, { ...marked, yours: [] }, [[12, 28]]).hidden).toEqual([[12, 28]]);
    // Gemini can still mark it when it reads the notes.
    expect(decision("notes", 1, sentence(salary, [], [[0, 3]]), []).hidden).toBeNull();
  });

  it("applies a decision to the same sentence of the same page", () => {
    const page = (place: number | null, ...sentences: PrivateSentence[]) => ({ place, speaker: null, reader: "chosen", pending: false, sentences });
    const document = (id: string, ...pages: PrivateDocument["pages"]): PrivateDocument => ({ id, name: id, kind: "pdf", ahead: true, pages, lost: [] });
    const review: PrivateReview = { reading: false, model: "chosen", tooLong: [], documents: [
      document("notes", page(1, sentence("Smile.", [[0, 6]]), sentence("Wave."), sentence("Smile.", [[0, 6]])), page(2, sentence("Smile.", [[0, 6]]))),
      document("copy", page(1, sentence("Smile.", [[0, 6]]))),
    ] };
    expect(review.documents.map(countHidden)).toEqual([3, 1]);
    const open = decided(review, [{ document: "notes", place: 1, sentence: "Smile.", hidden: [] }]);
    expect(open.documents.map(countHidden)).toEqual([1, 1]);
    expect(open.documents[1]).toBe(review.documents[1]);
    expect(hiddenMarks(open.documents[0].pages[0].sentences[0])).toEqual([]);
    const back = decided(open, [{ document: "notes", place: 1, sentence: "Smile.", hidden: null }]);
    expect(back.documents.map(countHidden)).toEqual([3, 1]);
    // Only a page with the same words is a copy.
    const wave = { document: "notes", place: 2, sentence: "Smile.", hidden: [] };
    expect(withCopies(review, [{ ...wave, place: 1 }])).toHaveLength(1);
    const twice = { ...review, documents: [...review.documents, document("again", page(2, sentence("Smile."))), document("other", page(3, sentence("Smile.")))] };
    expect(withCopies(twice, [wave]).map((made) => made.document)).toEqual(["notes", "again"]);
    // Two notes that share a part are not copies of each other in the rest.
    const notes = { ...review, documents: ["plan", "ideas"].map((id) => document(id, page(null, sentence("Be on time.")), page(null, sentence(`From ${id}.`), sentence("Smile.")))) };
    expect(withCopies(notes, [{ document: "plan", place: null, sentence: "Smile.", hidden: [] }])).toHaveLength(1);
    expect(withCopies(notes, [{ document: "plan", place: null, sentence: "Be on time.", hidden: [] }])).toHaveLength(2);
  });

  it("tells what nobody read from what another model read", () => {
    const document = (reader: string | null, pending: boolean): PrivateDocument =>
      ({ id: "a", name: "a", kind: "obsidian", ahead: true, lost: [], pages: [{ place: null, speaker: null, reader, pending, sentences: [] }] });
    const review = (...documents: PrivateDocument[]): PrivateReview => ({ reading: false, model: "chosen", tooLong: [], documents });
    // Of a document that is not read beforehand, nothing is pending until an answer uses it.
    const [read, other, unread, excerpt] = [document("chosen", false), document("other", true), document(null, true), document(null, false)];
    expect([read, other, unread, excerpt].map(isUnread)).toEqual([false, false, true, false]);
    expect(otherReader(review(read, unread, excerpt))).toBeUndefined();
    expect(otherReader(review(unread, read, other))).toBe("other");
  });
});

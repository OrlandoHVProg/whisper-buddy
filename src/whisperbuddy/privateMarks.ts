import type { PrivateDecision, PrivateDocument, PrivateMark, PrivatePage, PrivateReview, PrivateSentence } from "./api";

export interface Part { start: number; end: number; hidden: boolean; words: boolean }

const blank = (text: string) => !text.trim();

/** Marks in order, without the spaces around them and with those that touch made one. */
export function joined(text: string, marks: readonly PrivateMark[]): PrivateMark[] {
  const result: PrivateMark[] = [];
  for (let [start, end] of [...marks].sort((a, b) => a[0] - b[0] || a[1] - b[1])) {
    while (start < end && blank(text[start])) start++;
    while (end > start && blank(text[end - 1])) end--;
    if (start === end) continue;
    const last = result[result.length - 1];
    if (last && (start <= last[1] || blank(text.slice(last[1], start)))) last[1] = Math.max(last[1], end);
    else result.push([start, end]);
  }
  return result;
}

/** What is hidden of a sentence. What the person decided counts more than what Gemini marked. */
export function hiddenMarks({ text, gemini, yours }: PrivateSentence) {
  return joined(text, yours ?? gemini);
}

/** The sentence cut wherever something starts or stops being hidden. */
export function parts(sentence: PrivateSentence): Part[] {
  const result: Part[] = [];
  const add = (start: number, end: number, hidden: boolean) => {
    if (start < end) result.push({ start, end, hidden, words: /[\p{L}\p{N}]/u.test(sentence.text.slice(start, end)) });
  };
  let at = 0;
  for (const [start, end] of hiddenMarks(sentence)) {
    add(at, start, false);
    add(start, end, true);
    at = end;
  }
  add(at, sentence.text.length, false);
  return result;
}

/** What stays hidden after changing one part. */
export function toggled(sentence: PrivateSentence, part: Part): PrivateMark[] {
  const marks = hiddenMarks(sentence);
  return part.hidden ? marks.filter(([start]) => start !== part.start) : joined(sentence.text, [...marks, [part.start, part.end]]);
}

/** What stays hidden after adding a selection, which never leaves half a word or half a figure. */
export function hiddenWith(sentence: PrivateSentence, start: number, end: number): PrivateMark[] {
  const { text } = sentence;
  const marks = hiddenMarks(sentence);
  const [selection] = joined(text, [[start, end]]);
  if (!selection) return marks;
  let [from, to] = selection;
  while (from > 0 && !blank(text[from - 1])) from--;
  while (to < text.length && !blank(text[to])) to++;
  return joined(text, [...marks, [from, to]]);
}

export const sameMarks = (a: readonly PrivateMark[], b: readonly PrivateMark[]) => JSON.stringify(a) === JSON.stringify(b);

/** The decision to save. Leaving open what Gemini did not mark is none, because it can still mark it. */
export function decision(document: string, place: number | null, sentence: PrivateSentence, marks: PrivateMark[]): PrivateDecision {
  return { document, place, sentence: sentence.text, hidden: marks.length === 0 && sentence.gemini.length === 0 ? null : marks };
}

/** The same decisions also for the other copies of those pages, such as a PDF of the profile that was attached again. */
export function withCopies({ documents }: PrivateReview, decisions: readonly PrivateDecision[]): PrivateDecision[] {
  const words = (page: PrivatePage) => JSON.stringify(page.sentences.map(({ text }) => text));
  return decisions.flatMap((made) => {
    const own = documents.find(({ id }) => id === made.document)?.pages
      .filter(({ place, sentences }) => place === made.place && sentences.some(({ text }) => text === made.sentence)).map(words) ?? [];
    return [made, ...documents.filter(({ id, pages }) => id !== made.document
      && pages.some((page) => page.place === made.place && own.includes(words(page)))).map(({ id }) => ({ ...made, document: id }))];
  });
}

/** The review with some decisions. The same sentence can be more than once in a page. */
export function decided(review: PrivateReview, decisions: readonly PrivateDecision[]): PrivateReview {
  return { ...review, documents: review.documents.map((document) => {
    const own = decisions.filter((made) => made.document === document.id);
    return own.length === 0 ? document : { ...document, pages: document.pages.map((page) => ({
      ...page, sentences: page.sentences.map((sentence) => {
        const made = own.find((made) => made.place === page.place && made.sentence === sentence.text);
        return made ? { ...sentence, yours: made.hidden } : sentence;
      }),
    })) };
  }) };
}

export function countHidden(document: PrivateDocument) {
  return document.pages.reduce((total, page) => total + page.sentences.filter((sentence) => hiddenMarks(sentence).length > 0).length, 0);
}

/** Whether something that Gemini has to read has no marks of any model. */
export const isUnread = ({ pages }: PrivateDocument) => pages.some(({ pending, reader }) => pending && !reader);

/** The model whose marks count while the chosen one cannot read. */
export function otherReader({ documents }: PrivateReview) {
  return documents.flatMap(({ pages }) => pages).find(({ pending, reader }) => pending && reader)?.reader ?? undefined;
}

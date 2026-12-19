import type { Caption, Provider } from "./api";

/** Reuse the local meter for Gemini text and audio without changing what is sent. */
export function autoAnswerClock(provider: Provider, captureStartedMs?: number) {
  return provider === "gemini_flash" || provider === "gemini_live" ? captureStartedMs : undefined;
}

const continuationMs = 2_400;
const contextMs = 6_000;
const duplicateMs = 8_000;

const acknowledgements = /^(?:(?:oh|ok(?:ay)?|uh|um|well|so|yeah|yes|vale|bueno|claro|sí|a ver|qué bien|qué bueno|está bien)[,;: ]+)+/iu;
const conversational = /^(?:how (?:are|have) you (?:doing|been)|how are you|how's it going|can (?:you|everyone) (?:hear|see) me|you know(?: what i mean)?|do you know what i mean|do you see what i mean|does that make sense|isn't that (?:nice|great|interesting)|who (?:cares|knows)|why not|how about that|cómo (?:estás|están|vas|va todo)|qué tal(?: (?:todo|vas|estás))?|qué (?:bueno|bien)|(?:me escuchas|me oyes|se me escucha|me podéis oír)|sabes(?: a qué me refiero)?|me explico|(?:no )?te parece|no sé|verdad|cierto|right|correct|no)$/iu;
const englishQuestion = /^(?:(?:what|which|how|why|when|where|who|whose)(?:['’](?:s|re|d|ll)|\s+\p{L})|(?:can|could|would|will|shall|should|do|does|did|is|are|was|were|have|has|had)(?:n['’]t)? (?:you|we|i|it|he|she|they|this|that|there|the|any|a|an)\b)/iu;
// Without a question mark, an English wh- word opens a question only when the verb
// comes before its subject: «how do we…», not «which is based on…» or «what we have is…».
const invertedQuestion = /^(?:(?:what|how|why|when|where|who|whose)['’](?:s|re|d|ll)|(?:what|how|why|when|where|who)|(?:what|which|whose)(?: (?!(?:i|you|we|they|he|she|it|this|that|these|those|there)\b)\p{L}+){1,4}|how (?!(?:i|you|we|they|he|she|it|this|that|these|those|there|the|to)\b)\p{L}+(?: \p{L}+){0,2}) (?:is|are|was|were|do|does|did|can|could|would|will|shall|should|have|has|had)(?:n['’]t)?\b/iu;
const spanishQuestion = /^(?:por qu[eé]|qu[eé]|cu[aá](?:l(?:es)?|ndo|nt[oa]s?)|c[oó]mo|qui[eé]n(?:es)?|d[oó]nde|ad[oó]nde)\s+[\p{L}\p{N}]/iu;
const spanishDirect = /^(?:(?:pued[eo]s?|pueden|pod[eé]is|podemos|podr[ií]a(?:s|mos|n|is)?) (?:explicar|describir|contar|decir|compartir|aclarar|mostrar|confirmar|dar)\b|(?:sabes|sab[eé]is) (?:por qu[eé]|qu[eé]|c[oó]mo|cu[aá]ndo|d[oó]nde)\b)/iu;
const spanishPolar = /^(?:pued[eo]s?|pueden|pod[eé]is|podemos|podr[ií]a(?:s|mos|n|is)?|sabes|sab[eé]is|saben|hay|habr[aá]|tenemos|tienes|debemos|deber[ií]amos|vamos a|vas a|vais a|te parece|les parece|quieres|quieren|has|hab[eé]is|han|usas|trabajas|crees|consideras|recuerdas)\s+\p{L}/iu;
const interviewPrompt = /^(?:(?:please )?(?:walk me through|tell (?:me|us) (?:about|how|why|what|whether|if)|describe (?:a|an|the|your|how)|explain (?:how|why|what|the|your)|give (?:me|us) an example|share an example|talk about a time)|(?:por favor[, ]+)?(?:cu[eé]nta(?:me|nos)|expl[ií]ca(?:me|nos)|descr[ií]be(?:me|nos)?|h[aá]bla(?:me|nos) de|di(?:me|nos)|dame un ejemplo|ponme un ejemplo))\s+\p{L}/iu;
const conditionalLead = /^(?:what if|how about|and|y|pero)\s+/iu;
const reportedOrEmbedded = /^(?:(?:how|when|where|why) (?:you|we|they|i) (?!can\b|could\b|would\b|should\b)|(?:como (?:ya|si|es sabido)|(?:que|qu[eé]) (?:bueno|bien|pena|l[aá]stima|alegr[ií]a|raro|interesante))\b)/iu;
const trailingFragment = /(?:\.{2,}|…|[-–—])\s*[?？!]*$|(?:^|[^\p{L}\p{N}])(?:the|a|an|of|to|and|or|because|about|with|for|your|de|del|la|el|los|las|un|una|y|o|para|por|con|que|en|sobre|tu|su)[?？!.,;:\s]*$/iu;
// «What are you looking for?» is complete; «what are the benefits of…» is not.
const strandedPreposition = /^(?:what|which|who|where)\b.*\p{L}\s(?:of|to|about|with|for|on)\?$/iu;
const correctionLead = /^(?:actually\b|rather\b|sorry\b|instead\b|wait\b|no[,;:]|mejor\b|perd[oó]n\b|rectifico\b|quiero decir\b)/iu;
const withdrawn = /^(?:(?:actually|sorry|wait|no|perd[oó]n|mejor)[, ]+)?(?:never ?mind|forget (?:that|it)|ignore (?:that|it)|ya no importa|no importa|olvida eso|olvídalo|d[eé]jalo)(?:[.! ]|$)/iu;
// Questions phrased as a statement: «me gustaría saber cómo…», «I was wondering if…».
const indirectQuestion = /^(?:i was wondering|i(?:['’]d| would) (?:like|love) to (?:know|understand|hear)|i(?:['’]m| am) curious|we(?:['’]d| would) like to (?:know|understand)|(?:we|i) need to (?:know|understand)|it would be (?:great|good|helpful|useful) to (?:hear|know|understand)|let me ask(?: you)?|any idea|help (?:me|us) understand|talk (?:me|us) through|me gustar[ií]a (?:saber|entender|conocer)|quisiera (?:saber|entender|preguntar)|(?:te |les |le )?quer[ií]a (?:saber|preguntar|consultar)(?:te|les|le)?|necesit(?:o|amos) (?:saber|entender)|ay[uú]da(?:me|nos) a entender|me interesa (?:saber|entender|conocer)|no me queda claro|(?:por favor[, ]+)?expl[ií]ca(?:me|nos)?)\s+\p{L}/iu;
// Talk about the call itself, small talk, rhetorical remarks and questions the speaker
// asks themselves. An answer from the assistant would not help with any of them.
const aboutTheCall = /\b(?:can (?:you|everyone|you all|you guys) (?:hear|see)|(?:is|are) (?:everyone|everybody|we all) here|are we good on time|shall we (?:get )?start(?:ed)?|how (?:are|have) you|how was your|how['’]s it going|(?:can|could) you (?:repeat|scroll|mute|unmute|zoom|speak up|say that again|share your screen)|who would have thought|who knew|where did i|what was i|what am i|did i\b|(?:me|nos|se me|se) (?:escuch|oy|ve)\p{L}*(?: bien)?$|se (?:ve|corta|congela) (?:mi|tu|la|el) (?:pantalla|audio|v[ií]deo|voz)\b|estamos todos|vamos bien de tiempo|^(?:empezamos|comenzamos|arrancamos)$|qu[eé] tal (?:el|la|tu|tus|las|los)\b|(?:puedes|podr[ií]as|pueden|podr[ií]an) (?:repetir|bajar|subir|silenciar|(?:des)?activar (?:(?:el|la|tu|su|mi) )?(?:micr[oó](?:fono)?|c[aá]mara|audio|v[ií]deo)\b|compartir pantalla|hablar m[aá]s)|me lo repites|qui[eé]n (?:iba a pensar|lo dir[ií]a)|d[oó]nde (?:dej[eé]|puse)|qu[eé] (?:iba a decir|estaba diciendo))/iu;
// «And», «pero» or «entonces» introduce the question without being part of it.
const lead = /^(?:and|but|also|y|pero|entonces|adem[aá]s|ahora)[,\s]+(?:¿\s*)?/iu;
const pauseLead = /^(?:(?:wait|hold on|hang on)(?: (?:a|one) (?:sec(?:ond)?|moment|minute))?|(?:just (?:a|one)|one) (?:sec(?:ond)?|moment|minute)|(?:espera|esp[eé]rate|esperen|aguarda)(?: un (?:segundo|momento|minuto))?|un (?:segundo|momento|minuto))[,;:\s]+/iu;
const bareFollowup = /^(?:why|how|when|where|which one|what about it|por qué|cómo|cuándo|dónde|cuál)(?:\s*[?？])?$/iu;
const namingFollowup = /^(?:c[oó]mo se llama|what(?:['’]s| is) (?:it|this|that) called)(?:\s*[?？])?$/iu;
const ambiguousSpanishOpening = /^(?:que|como|cuando|donde)\b/iu;
// Without a question mark or accent, «que es/son» also starts relative clauses
// in Spanish. Require an interrogative mark or accent for those openings.
const unaccentedInquiry = /^(?:que (?:pasa|pas[oó]|hacemos|hago|debo|debemos|necesito|necesitamos|significa)|como (?:pued[eo]s?|pueden|podemos|podr[ií]a\p{L}*|debo|debemos|funciona\p{L}*)|(?:cuando|donde) (?:pued[eo]s?|pueden|podemos|podr[ií]a\p{L}*|debo|debemos))\b/iu;
const thinkingAloud = /^(?:qu[eé] m[aá]s|what else)[,;:]/iu;
const explanatoryQuestion = /^(?:qu[eé] (?:significa (?:eso|esto)|hace (?:eso|esto)|es lo que dice)|what (?:does (?:it|this|that) (?:mean|do|say)|do you mean))$/iu;
const explanationLead = /^(?:(?:basically|essentially|in other words|i guess|i suppose|it means|b[aá]sicamente|en esencia|es decir|supongo que|significa que)\b[,;: ]*)/iu;
const answerLead = /^(?:the answer is|la respuesta es)\s+\p{L}/iu;
const clarificationLead = /^(?:(?:i(?:['’]m| am) asking|i (?:want|need) to (?:know|understand))|(?:pregunto|(?:quiero|necesito) (?:saber|entender)))\b/iu;
const trailingTag = /[,;]\s*¿?\s*(?:no|cierto|verdad|right|correct)\s*[?？]$/iu;
const questionEnd = /[?？]\s*$/u;
// In Spanish the problem can precede the opening question mark, including
// in mixed requests ("qué ocurre y cómo lo resolverías").
const asksForApproach = /\b(?:c[oó]mo|qu[eé])\s+(?:(?:lo|la|los|las|me|nos|te|se|t[uú])\s+)*(?:\p{L}+r[ií]a(?:s|mos)?|podemos|propones|recomiendas)\b/iu;
const reportedConversation = /(?:^|[^\p{L}])(?:(?:habl(?:ar|ando|é|amos|aba)|convers(?:ar|ando|é|amos|aba)|me reun[ií]) con|(?:spoke|talked|was talking) (?:to|with)|met with)\s+\p{L}/iu;
const reportedOutcome = /^(?:al final|finalmente|in the end|ultimately|as it turned out)[, ]+(?:[\p{L}\p{M}’'-]+\s+){0,5}(?:(?:me|nos) (?:dice[n]?|dijo|dijeron|explic[óoa]|explicaron|confirm[óoa]|confirmaron) que|(?:told|said to|confirmed to|explained to) (?:me|us)(?: that)?)\s+\p{L}/iu;

function spokenWords(text: string) {
  return text.toLowerCase().match(/[\p{L}\p{N}]+(?:['’][\p{L}\p{N}]+)?/gu) ?? [];
}

function sentences(text: string): string[] {
  // Keep decimals and dotted versions intact until the actual sentence boundary.
  return text.trim().match(/(?:[^.!?？…\n]|(?<=\d)\.(?=\d))+(?:[.!?？…]+|(?=\n)|$)/gu) ?? [];
}

/** Leaves out cut-off words and immediate repetitions: «wh- what- what is the…». */
function withoutStumbles(text: string) {
  return text.replace(/(?<![\p{L}\p{N}])\p{L}{1,4}-(?:\s+-)?\s+/gu, "")
    .replace(/(?<![\p{L}\p{N}'’])(\p{L}+(?:['’]\p{L}+)?(?:\s+\p{L}+)?)(?:(?:\s+[-–—]|,)?\s+\1(?![\p{L}\p{N}'’]))+/giu, "$1");
}

function sentenceBody(sentence: string) {
  return withoutStumbles(sentence).trim().replace(/^[¿¡\s]+/u, "").replace(acknowledgements, "").replace(/^[¿¡\s]+/u, "");
}

/** The clause between «¿» and «?» when the speech-to-text model marked one. */
function markedQuestion(sentence: string) {
  const match = sentence.match(/¿([^¿?？]+)[?？]\s*$/u);
  if (match && !/[“"'«]\s*$/u.test(sentence.slice(0, match.index))) return match[1].trim();
}

function asksInEnglish(body: string) {
  return englishQuestion.test(body)
    && (questionEnd.test(body) || !/^wh|^how/iu.test(body) || invertedQuestion.test(body));
}

function asks(body: string) {
  return asksInEnglish(body) || spanishQuestion.test(body) || spanishDirect.test(body) || interviewPrompt.test(body)
    || (/[?？]$/.test(body) && (spanishPolar.test(body) || /^(?:what if|how about)\s+/iu.test(body)));
}

/** English has no opening mark: «we have the notes, so why do we need this?» asks in its last clause. */
function closingClause(body: string) {
  if (!questionEnd.test(body) || asks(body)) return body;
  const clauses = body.split(/(?:[,;:]|\s[-–—])\s+/u);
  for (let index = 1; index < clauses.length; index++) {
    const clause = sentenceBody(clauses.slice(index).join(", ")).replace(lead, "");
    if (englishQuestion.test(clause) && (!/^(?:wh|how)/iu.test(clause) || invertedQuestion.test(clause))) return clause;
  }
  return body;
}

function questionBody(sentence: string, marked = markedQuestion(sentence)) {
  const body = closingClause(sentenceBody(marked ? `${marked}?` : sentence).replace(lead, ""));
  // A request to pause can also introduce a statement. Only strip it from
  // punctuated questions, then apply the usual filters to the remaining text.
  return questionEnd.test(body) ? body.replace(pauseLead, "") : body;
}

function answersQuestion(question: string, next: string) {
  const answer = sentenceBody(next);
  if (answerLead.test(answer)) return true;
  const explanation = answer.replace(explanationLead, "");
  return explanatoryQuestion.test(spokenWords(question).join(" ")) && explanation !== answer
    && !clarificationLead.test(explanation) && !indirectQuestion.test(explanation);
}

function recountsQuestions(parts: string[], index: number) {
  if (!questionEnd.test(parts[index])) return false;
  let first = index;
  while (first > 0 && questionEnd.test(parts[first - 1])) first--;
  // A conversation being reported in the same sentence is distinct from a
  // question introduced with a new detail or a question at the end of a story.
  const introduction = parts[first].split(/[¿:]/u, 1)[0];
  if (!reportedConversation.test(introduction)) return false;
  let next = index + 1;
  while (next < parts.length && questionEnd.test(parts[next])) next++;
  return reportedOutcome.test(sentenceBody(parts[next] ?? ""));
}

function actionableQuestion(sentence: string, index: number, parts: string[]) {
  // A tag such as «¿no?» does not turn the statement before it into a question.
  const marked = markedQuestion(sentence);
  const body = questionBody(sentence, marked);
  const words = spokenWords(body);
  if (words.length < 3 || (trailingFragment.test(body) && !strandedPreposition.test(body)) || /^[“"'«]/u.test(body)) return false;
  const spoken = words.join(" ");
  if (conversational.test(spoken) || reportedOrEmbedded.test(body) || aboutTheCall.test(spoken)
    || namingFollowup.test(body) || thinkingAloud.test(body)) return false;
  if (!/[?？]$/.test(body) && ambiguousSpanishOpening.test(body)
    && (!unaccentedInquiry.test(body) || /[,;:]/u.test(body))) return false;
  if (answersQuestion(body, parts[index + 1] ?? "") || recountsQuestions(parts, index)) return false;
  // A marked Spanish question can start with its subject, e.g. «¿La API soporta paginación?».
  return Boolean(marked) || asks(body) || (words.length >= 5 && indirectQuestion.test(body));
}

export function isQuestion(text: string): boolean {
  return sentences(text).some(actionableQuestion);
}

function detectedQuestion(text: string): string | undefined {
  const parts = sentences(text);
  const indices = parts.flatMap((part, index) => actionableQuestion(part, index, parts) ? [index] : []);
  if (indices.length === 0) return;
  if (indices.length !== 1) return text;
  const index = indices[0];
  const part = parts[index];
  const marked = markedQuestion(part);
  // The original turn is sent as evidence. Keep longer clarifications in the
  // question itself and separate short trailing acknowledgements.
  const tail = parts.slice(index + 1).join(" ").trim();
  if (!marked || spokenWords(tail).length > 3) return text;
  if (asksForApproach.test(marked)) {
    const start = text.lastIndexOf(part);
    const premise = sentenceBody(text.slice(0, start + part.lastIndexOf("¿"))).replace(pauseLead, "");
    const keepPremise = (givesContext(premise) || /^(?:si|sin|con|cuando|ante|bajo)\s+\S+/iu.test(premise))
      && !aboutTheCall.test(spokenWords(premise).join(" "));
    const question = keepPremise ? text.slice(0, start + part.length) : `¿${marked}?`;
    const request = /^(?:sin|con|solo|excepto|salvo)\s+\S+/iu.test(tail) ? `${question} ${tail}` : question;
    // wb_ask rejects questions over 4,000 UTF-8 bytes. Keep the original question usable.
    if (new TextEncoder().encode(request).length <= 4_000) return request;
  }
  return `¿${marked}?`;
}

function isFollowup(text: string) {
  if (sentences(text).length !== 1 || trailingTag.test(text)) return false;
  const body = sentenceBody(text);
  const withoutConjunction = body.replace(/^(?:and|y)\s+/iu, "");
  const marked = markedQuestion(text);
  return bareFollowup.test(withoutConjunction) || namingFollowup.test(withoutConjunction)
    || (/[?？]$/.test(body) && conditionalLead.test(body) && spokenWords(body).length >= 2 && !trailingFragment.test(body)
      && !conversational.test(spokenWords(marked ?? withoutConjunction).join(" ")));
}

function canContinue(text: string) {
  const parts = sentences(text);
  const body = sentenceBody(parts[parts.length - 1] ?? "");
  return (englishQuestion.test(body) || spanishQuestion.test(body) || spanishPolar.test(body) || interviewPrompt.test(body))
    && trailingFragment.test(body);
}

function gapAfter(previous: Caption, next: Caption) {
  return next.startMs - previous.endMs;
}

function sameSpeaker(previous: Caption, next: Caption) {
  return !previous.speaker || !next.speaker || previous.speaker === next.speaker;
}

function givesContext(text: string) {
  return spokenWords(text).length >= 5 && !trailingFragment.test(text) && !withdrawn.test(text);
}

// A declarative ASR result can repeat a restriction as a question without
// preserving its intonation. Let the user decide whether to ask about it.
function repeatsRestrictedAction(context: string, text: string) {
  const action = sentenceBody(text).match(/^podemos\s+([\p{L}]+(?:ar|er|ir))\s+(.+)/iu);
  if (!action || trailingFragment.test(text)) return false;
  const denied = context.match(/\bno (?:se puede|se debe|podemos|debemos)\s+(\p{L}+)\s+(.+)/iu);
  if (!denied || denied[1].toLowerCase() !== action[1].toLowerCase()) return false;
  const previous = new Set(spokenWords(denied[2]));
  return spokenWords(action[2]).some(word => word.length >= 4 && previous.has(word));
}

interface Question {
  segment: Caption;
  text: string;
}

export class AutoAnswer {
  private timer: ReturnType<typeof setTimeout> | undefined;
  private pending: Question | undefined;
  private previous: Caption | undefined;
  private previousContext: Caption | undefined;
  private previousQuestion: Question | undefined;
  private lastSent: Question | undefined;
  private seen = new Set<string>();
  private active?: Question;
  private quiet?: { since: number; last: number; clockOffset: number };

  constructor(
    private ask: (text: string, segmentId: string) => void,
    private cancel: () => void,
    private delay = 1000,
    private missed?: (text: string, segmentId: string) => void,
  ) {}

  // Remote peak RMS is reported about every 150 ms. Count only uninterrupted
  // low levels below the first meter light, never a missing or stalled track.
  liveLevel(level?: number) {
    if (level === undefined || !(level >= 0 && level < 64)) {
      this.quiet = undefined;
      return;
    }
    const now = performance.now();
    const quiet = this.recentQuiet(now);
    if (quiet) quiet.last = now;
    else this.quiet = { since: now, last: now, clockOffset: Date.now() - now };
  }

  private recentQuiet(now: number) {
    const quiet = this.quiet;
    if (quiet && now >= quiet.last && now - quiet.last <= 320
      && Math.abs(Date.now() - now - quiet.clockOffset) <= 50) return quiet;
  }

  feed(segment: Caption, final: boolean, liveStartedMs?: number) {
    if (this.seen.has(segment.id)) return;
    const text = segment.text.trim();
    const context = this.previousContext;
    if (final) {
      this.seen.add(segment.id);
      if (givesContext(text)) this.previousContext = segment;
    }
    if (segment.channel !== "system") return;

    const previous = this.previous;
    const correction = correctionLead.test(text);
    const follows = previous && sameSpeaker(previous, segment)
      && gapAfter(previous, segment) < (correction ? contextMs : continuationMs);
    const question = this.previousQuestion;
    const related = question && sameSpeaker(question.segment, segment)
      && gapAfter(question.segment, segment) < (correction ? contextMs : continuationMs);

    if (!final) {
      this.quiet = undefined;
      if (related && (correction || withdrawn.test(text) || isFollowup(text))) {
        this.clearTimer();
        this.cancelActive(question);
      } else if (this.pending) {
        this.clearTimer();
        this.schedule(this.pending);
      }
      return;
    }

    this.previous = segment;
    const recentContext = context && gapAfter(context, segment) < contextMs ? context : undefined;
    const followup = isFollowup(text);
    const joined = follows && canContinue(previous.text)
      ? `${previous.text.replace(/\s*(?:\.{2,}|…|[-–—]+)\s*$/, "")} ${text}`
      : "";
    let complete: string | undefined;
    if (withdrawn.test(text)) {
      this.clearTimer();
      this.pending = undefined;
      if (related) this.cancelActive(question);
      this.previousQuestion = undefined;
      this.previousContext = undefined;
      return;
    }
    const direct = detectedQuestion(text);
    if (this.pending && related && !direct) {
      const parts = sentences(this.pending.text);
      if (answersQuestion(questionBody(parts[parts.length - 1] ?? ""), text)) {
        this.clearTimer();
        this.pending = undefined;
        this.previousQuestion = undefined;
        return;
      }
    }
    if (direct) complete = direct;
    else if (joined && isQuestion(joined)) complete = joined;
    else if (related && correction && spokenWords(text).length >= 4 && !trailingFragment.test(text)) {
      complete = `${question.text} ${text}`;
    } else if (followup && recentContext) {
      complete = `${related && recentContext.channel === "system" ? question.text : recentContext.text} ${text}`;
    }
    if (!complete) {
      // Ambiguous prompts with nearby context get a manual action only.
      const shortQuestion = /^(?:¿?qui[eé]n|who)\s+\p{L}+[?？]$/iu.test(text)
        && !conversational.test(spokenWords(text).join(" ")) && !aboutTheCall.test(spokenWords(text).join(" "));
      if (recentContext && (shortQuestion || repeatsRestrictedAction(recentContext.text, text))) {
        this.missed?.(text, segment.id);
      }
      if (this.pending && !this.timer) this.schedule(this.pending);
      return;
    }

    const lastSent = this.lastSent;
    if (lastSent && gapAfter(lastSent.segment, segment) < duplicateMs
      && spokenWords(lastSent.text).join(" ") === spokenWords(complete).join(" ")) return;

    this.clearTimer();
    if (related && (correction || followup || joined)) this.cancelActive(question);
    else if (this.pending && spokenWords(this.pending.text).join(" ") !== spokenWords(complete).join(" ")) {
      this.missed?.(this.pending.text, this.pending.segment.id);
    }
    const next = { segment, text: complete };
    this.previousQuestion = next;
    const explicit = direct && questionEnd.test(text) && !followup && !joined && !trailingTag.test(text);
    this.schedule(next, explicit ? liveStartedMs : undefined);
  }

  private schedule(next: Question, liveStartedMs?: number) {
    this.pending = next;
    const dispatch = () => {
      this.timer = undefined;
      this.pending = undefined;
      if (this.active) {
        this.missed?.(next.text, next.segment.id);
        return;
      }
      this.lastSent = next;
      this.active = next;
      this.ask(next.text, next.segment.id);
    };
    const now = performance.now();
    const quiet = this.recentQuiet(now);
    const { startMs, endMs } = next.segment;
    // Clock time alone can include a stalled decoder or a reconnection.
    // Only credit silence actually observed after the last voiced sample.
    if (quiet && liveStartedMs !== undefined && Number.isSafeInteger(liveStartedMs) && liveStartedMs > 0
      && Number.isSafeInteger(startMs) && Number.isSafeInteger(endMs) && startMs >= 0 && endMs > startMs) {
      const age = Date.now() - liveStartedMs - endMs;
      const overlap = quiet.last - Math.max(now - age, quiet.since);
      if (age <= 2_500 && overlap >= 300 && this.delay > 220) {
        const wait = Math.max(220, Math.ceil(this.delay - overlap));
        this.timer = setTimeout(() => {
          // A fresh quiet reading during the grace period is mandatory.
          const current = performance.now();
          if (this.recentQuiet(current) === quiet && quiet.last > now) dispatch();
          else this.timer = setTimeout(dispatch, Math.max(0, this.delay - (current - now)));
        }, wait);
        return;
      }
    }
    this.timer = setTimeout(dispatch, this.delay);
  }

  private clearTimer() {
    clearTimeout(this.timer);
    this.timer = undefined;
  }

  private cancelActive(question = this.active) {
    if (!this.active || question !== this.active) return;
    this.cancel();
    this.active = undefined;
  }

  /** Manual reply already covers this exact turn, including a partial awaiting confirmation. */
  claim(segmentId: string) {
    this.seen.add(segmentId);
    if (this.pending?.segment.id === segmentId) {
      this.clearTimer();
      this.pending = undefined;
    }
  }

  settled() { this.active = undefined; }

  reset() {
    this.clearTimer();
    this.quiet = undefined;
    this.cancelActive();
    this.pending = undefined;
    this.previous = undefined;
    this.previousContext = undefined;
    this.previousQuestion = undefined;
    this.lastSent = undefined;
    this.seen.clear();
  }
}

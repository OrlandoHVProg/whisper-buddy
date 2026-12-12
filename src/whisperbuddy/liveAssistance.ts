import type { Caption, Provider, Segment } from "./api";
import type { Translate } from "./i18n";

export type TurnAction = "reply" | "clarify" | "compare";

export interface DeferredTurn {
  id: string;
  startMs: number;
  action: TurnAction;
}

export type Unattended = { id: string; text: string };

/** A provisional ID must never fall back to another speaker or an older turn. */
export function replyTarget(segments: Segment[] | undefined, captions: Record<string, Caption>, waiting?: DeferredTurn) {
  const turns = segments ?? [];
  if (waiting) {
    const confirmed = turns.find((turn) => turn.id === waiting.id && turn.channel === "system");
    const interim = captions[waiting.id];
    return { confirmed, provisional: !confirmed && interim?.channel === "system" ? interim : undefined };
  }
  let confirmed: Segment | undefined;
  for (let index = turns.length - 1; index >= 0; index--) {
    if (turns[index].channel === "system" && turns[index].text.trim()) {
      confirmed = turns[index];
      break;
    }
  }
  const provisional = Object.values(captions)
    .filter((turn) => turn.channel === "system" && turn.text.trim() && (!confirmed || turn.startMs >= confirmed.startMs)
      && !turns.some(({ id }) => id === turn.id))
    .sort((a, b) => b.startMs - a.startMs)[0];
  return { confirmed: provisional ? undefined : confirmed, provisional };
}

/** A turn's language takes precedence over the UI setting when speaking to the other participant. */
export function turnInstruction(action: Exclude<TurnAction, "reply">, turn: Segment, t: Translate) {
  const language = turn.language?.split("-")[0].toLowerCase();
  const pick: Translate = (es, en) => language === "en" ? en : language === "es" ? es : t(es, en);
  if (action === "clarify") return pick(
    "¿Qué única pregunta breve puedo plantear al equipo para aclarar esta intervención? Prioriza una contradicción, una fecha o un responsable pendiente. No presentes propuestas como acuerdos.",
    "What one short question could I ask the team to clarify this turn? Prioritize a conflict, a missing date or an owner. Do not treat proposals as decisions.",
  );
  return pick(
    "Contrasta esta intervención con las notas y el código autorizados. Distingue qué se pidió, qué está implementado y qué falta decidir. Cita cada dato. Si falta evidencia, indícalo.",
    "Compare this turn with the authorized notes and code. Distinguish the request, what is implemented and what remains undecided. Cite every claim. Flag any missing evidence.",
  );
}

export function assistanceRoute(provider: Provider, audioConsent: boolean, t: Translate) {
  switch (provider) {
    case "demo": return t("Simulador local", "Local simulator");
    case "ollama": return t("Ollama · local", "Ollama · local");
    case "gemini_flash": return t("Gemini Flash · texto", "Gemini Flash · text");
    case "gemini_live": return audioConsent
      ? t("Gemini Live · texto y audio", "Gemini Live · text and audio")
      : t("Gemini Live · bloqueado", "Gemini Live · blocked");
  }
}

export function holdQuestion(previous: Unattended[], next: Unattended) {
  return [next, ...previous.filter(({ id }) => id !== next.id)];
}

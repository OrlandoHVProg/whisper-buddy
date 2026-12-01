import { describe, expect, it } from "vitest";
import { isQuestion } from "./autoAnswer";
import corpus from "./eval/autoAnswer.corpus.json";
// Written after the rules were adjusted to the corpus and never tuned against, so
// its figures show how the rules behave on phrases they have not seen.
import heldOut from "./eval/autoAnswer.held-out.json";

interface Sample { text: string; expected: boolean | null; lang?: string; kind?: string }

// Optional phrases exported from real meetings with `scripts/whisperbuddy-eval-export.py`
// and labelled by hand. The folder is ignored by Git, so they stay on this Mac.
const localFiles = import.meta.glob<{ default: Sample[] }>("../../eval/local/auto-answer.json", { eager: true });
const local: Sample[] = Object.values(localFiles).flatMap((file) => file.default);
const verbose = Boolean(import.meta.env.VITE_EVAL_VERBOSE);

function score(samples: Sample[]) {
  const labelled = samples.filter((sample): sample is Sample & { expected: boolean } => typeof sample.expected === "boolean");
  const misses = labelled.filter((sample) => isQuestion(sample.text) !== sample.expected);
  const count = (expected: boolean, detected: boolean) =>
    labelled.filter((sample) => sample.expected === expected && isQuestion(sample.text) === detected).length;
  const [tp, fp, fn] = [count(true, true), count(false, true), count(true, false)];
  return {
    total: labelled.length, tp, fp, fn,
    precision: tp + fp ? tp / (tp + fp) : 1,
    recall: tp + fn ? tp / (tp + fn) : 1,
    misses,
  };
}

function report(name: string, result: ReturnType<typeof score>) {
  const percent = (value: number) => `${(value * 100).toFixed(1)} %`;
  console.log(`[eval] ${name}: ${result.total} frases · precisión ${percent(result.precision)} · cobertura ${percent(result.recall)} · falsos positivos ${result.fp} · omitidas ${result.fn}`);
  if (verbose) {
    for (const miss of result.misses) console.log(`[eval]   ${miss.expected ? "omitida" : "falso positivo"} (${miss.lang ?? "?"}/${miss.kind ?? "local"}): ${miss.text}`);
  }
}

describe("Auto-Answer question detection corpus", () => {
  it("keeps precision and recall on the labelled corpus", () => {
    const result = score(corpus as Sample[]);
    report("corpus", result);
    expect(result.precision).toBeGreaterThanOrEqual(0.95);
    expect(result.recall).toBeGreaterThanOrEqual(0.95);
  });

  it("reports the phrases it was never adjusted to", () => {
    const result = score(heldOut as Sample[]);
    report("control", result);
    expect(result.precision).toBeGreaterThanOrEqual(0.8);
    expect(result.recall).toBeGreaterThanOrEqual(0.85);
  });

  it.skipIf(!local.some((sample) => typeof sample.expected === "boolean"))("reports the hand-labelled phrases from real meetings", () => {
    report("frases locales", score(local));
  });
});

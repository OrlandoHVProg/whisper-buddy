import { useEffect, useState } from "react";
import { Bookmark, BookmarkCheck } from "lucide-react";
import { commands, type SavedAnswer } from "./api";
import { useI18n } from "./i18n";
import { AnswerText } from "./AnswerText";

export function PinAnswer({ meetingId, answerId, pinned, onSaved }: {
  meetingId: string;
  answerId: string;
  pinned: boolean;
  onSaved: (pinned: boolean) => void;
}) {
  const { t } = useI18n();
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const Icon = pinned ? BookmarkCheck : Bookmark;
  return <>
    <button className="pin-answer" type="button" aria-pressed={pinned} disabled={saving}
      onClick={async () => {
        if (saving) return;
        setSaving(true);
        setFailed(false);
        try {
          await commands.pinAnswer(meetingId, answerId, !pinned);
          onSaved(!pinned);
        } catch {
          setFailed(true);
        } finally {
          setSaving(false);
        }
      }}>
      <Icon size={14} aria-hidden="true" />
      {pinned ? t("Guardada para el cierre", "Saved for review") : t("Guardar para el cierre", "Save for review")}
    </button>
    {failed && <p className="suggestion-warning" role="alert">{t("No se pudo actualizar la marca. Prueba de nuevo.", "Could not update the bookmark. Try again.")}</p>}
  </>;
}

/** Review-only material. It never becomes a transcript segment, task or agreement. */
export function PinnedAnswers({ meetingId }: { meetingId: string }) {
  const { t, language } = useI18n();
  const [pins, setPins] = useState<SavedAnswer[]>([]);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let current = true;
    setPins([]);
    setFailed(false);
    void commands.answers(meetingId).then((entries) => {
      if (current) setPins(entries.filter((item) => item.reviewPinned));
    }).catch(() => { if (current) setFailed(true); });
    return () => { current = false; };
  }, [meetingId, attempt]);
  if (failed) return <button type="button" onClick={() => setAttempt((previous) => previous + 1)}>
    {t("Reintentar carga de sugerencias guardadas", "Retry loading saved suggestions")}
  </button>;
  if (!pins.length) return null;
  return <details className="pinned-answers">
    <summary>{t("Sugerencias guardadas para el cierre", "Suggestions saved for review")} · {pins.length}</summary>
    <p className="review-help">{t(
      "Estas sugerencias del asistente quedan fuera del acta, los tickets y el brief. Puedes quitar la marca desde Asistencia.",
      "These assistant suggestions stay out of the minutes, tickets and brief. Remove bookmarks in Assistant.",
    )}</p>
    {pins.map((item) => <article key={item.id}>
      <h4>{item.question}</h4>
      {(item.sourceChanged || item.answer.uncited || item.answer.truncated) && <p className="warning">{t(
        "Comprueba esta sugerencia en Asistencia. La fuente cambió o falta parte de la respuesta o de sus citas.",
        "Check this suggestion in Assistant. The source changed or part of the answer or its citations is missing.",
      )}</p>}
      <div className="suggestion-copy"><AnswerText text={item.answer.text} answer={item.answer} language={language} citations={new Map()} /></div>
      {item.answer.sources.map((source, i) => <details key={source.id + i}>
        <summary>{t("Fuente", "Source")} {source.citationNumber ?? i + 1}</summary>
        <p>{source.text}</p>
      </details>)}
    </article>)}
  </details>;
}

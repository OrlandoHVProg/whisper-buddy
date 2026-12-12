import { useId, useLayoutEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import type { Segment } from "./api";
import { useI18n } from "./i18n";
import { AudioClip } from "./RecordingControls";

export interface Feedback { text: string; error: boolean }

export function DialogFeedback({ feedback, busy }: { feedback?: Feedback; busy?: string }) {
  if (busy) return <p className="dialog-feedback muted-text" role="status">{busy}…</p>;
  return feedback ? <p className={`dialog-feedback ${feedback.error ? "warning" : "muted-text"}`} role={feedback.error ? "alert" : "status"}>{feedback.text}</p> : null;
}

export function Modal({ title, children, close, className = "", header = true, closeDisabled = false, restoreFocusTo }: { title: string; children: ReactNode; close: () => void; className?: string; header?: boolean; closeDisabled?: boolean; restoreFocusTo?: HTMLElement | null }) {
  const { t } = useI18n();
  const ref = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useLayoutEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    const opener = restoreFocusTo ?? document.activeElement;
    if (opener instanceof HTMLButtonElement && !opener.matches(":focus-visible")) dialog.dataset.pointerOpen = "";
    if (!dialog.open) dialog.showModal();
    const initial = dialog.querySelector<HTMLElement>("[data-dialog-focus]");
    initial?.focus({ preventScroll: true });
    return () => {
      if (dialog.open) dialog.close();
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus({ preventScroll: true });
    };
  }, [restoreFocusTo]);
  // Keep the active dialog outside the meeting subtree WebKit makes inert.
  return createPortal(<dialog ref={ref} className={`modal ${className}`} aria-label={header ? undefined : title} aria-labelledby={header ? heading : undefined} onCancel={(event) => {
    event.preventDefault();
    event.stopPropagation();
    if (!closeDisabled) close();
  }}>
    {header && <header><h2 id={heading}>{title}</h2><button type="button" className="icon-button" aria-label={t("Cerrar", "Close")} disabled={closeDisabled} onClick={close}><X size={19} /></button></header>}
    {children}
  </dialog>, document.getElementById("dialogs") ?? document.body);
}

export function TranscriptCitation({ segment, meetingId, returnLabel, returnTo, close, onReview }: { segment: Segment; meetingId?: string; returnLabel: string; returnTo: string; close: () => void; onReview?: () => void }) {
  const { t } = useI18n();
  const minutes = Math.floor(segment.startMs / 60_000).toString().padStart(2, "0");
  const seconds = (Math.floor(segment.startMs / 1000) % 60).toString().padStart(2, "0");
  function returnToDocument() {
    close();
    requestAnimationFrame(() => document.getElementById(returnTo)?.focus({ preventScroll: true }));
  }
  const speaker = segment.speaker === "Tú" ? t("Tú", "You")
    : segment.speaker === "Audio remoto" ? t("Audio remoto", "Remote audio")
    : segment.speaker || (segment.channel === "mic" ? t("Micrófono", "Microphone") : t("Audio remoto", "Remote audio"));
  return <Modal title={t(`Intervención · ${minutes}:${seconds}`, `Transcript excerpt · ${minutes}:${seconds}`)} className="transcript-citation-modal" close={returnToDocument}>
    <p className="muted-text">{speaker}</p>
    <blockquote className="transcript-citation-text" tabIndex={0}>{segment.text}</blockquote>
    {meetingId && <AudioClip meetingId={meetingId} segmentId={segment.id} />}
    <footer className="modal-actions">
      {onReview && <button type="button" onClick={onReview}>{t("Corregir la decisión", "Correct decision")}</button>}
      <button type="button" data-dialog-focus onClick={returnToDocument}>{returnLabel}</button>
    </footer>
  </Modal>;
}

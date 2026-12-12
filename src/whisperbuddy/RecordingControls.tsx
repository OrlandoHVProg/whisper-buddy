import { useEffect, useRef, useState } from "react";
import { Headphones, Trash2 } from "lucide-react";
import { commands } from "./api";
import { useI18n } from "./i18n";

export function AudioClip({ meetingId, segmentId }: { meetingId: string; segmentId: string }) {
  const { t } = useI18n();
  const [clip, setClip] = useState<string | null>();
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const revision = useRef(0);
  useEffect(() => {
    setClip(undefined);
    setError("");
    setPending(false);
    return () => { revision.current++; };
  }, [meetingId, segmentId]);

  function listen() {
    const current = ++revision.current;
    setError("");
    setPending(true);
    void commands.segmentAudio(meetingId, segmentId).then((wav) => {
      if (current === revision.current) setClip(wav);
    }, (reason) => {
      if (current === revision.current) setError(String(reason));
    }).finally(() => {
      if (current === revision.current) setPending(false);
    });
  }

  return <div className="audio-clip">
    {clip && <small>{t("Hasta 20 s de la cita y 1 s de contexto a cada lado. La posición en pistas antiguas es aproximada.", "Up to 20 seconds of the turn plus 1 second on either side. Older recordings use approximate timing.")}</small>}
    {clip ? <audio controls autoPlay preload="none" aria-label={t("Audio de esta intervención", "Audio of this turn")}
      src={"data:audio/wav;base64," + clip} onError={() => setError(t("No se pudo reproducir la pista.", "Could not play this track."))} /> :
      clip === null ? <span className="muted-text" role="status">{t("No hay audio local para esta cita.", "No local audio for this citation.")}</span> :
        <button type="button" disabled={pending} onClick={listen}><Headphones size={14} />{pending ? t("Cargando…", "Loading…") : t("Escuchar cita", "Listen to excerpt")}</button>}
    {error && <span className="warning" role="alert">{error}</span>}
  </div>;
}

export function RecordingControls({ meetingId, resumeRecording }: { meetingId: string; resumeRecording: boolean }) {
  const { t, locale } = useI18n();
  const [info, setInfo] = useState<{ files: number; bytes: number }>();
  const [confirm, setConfirm] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const cancel = useRef<HTMLButtonElement>(null);
  const removeTrigger = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (confirm) cancel.current?.focus();
  }, [confirm]);
  useEffect(() => {
    let open = true;
    void commands.recordingInfo(meetingId).then((value) => {
      if (open) setInfo(value);
    }, (reason) => { if (open) setError(String(reason)); });
    return () => { open = false; };
  }, [meetingId]);
  function dismiss() {
    setConfirm(false);
    requestAnimationFrame(() => removeTrigger.current?.focus());
  }
  async function remove() {
    setError("");
    setPending(true);
    try {
      await commands.deleteRecordings(meetingId);
      setInfo({ files: 0, bytes: 0 });
    } catch (reason) {
      setError(String(reason));
      dismiss();
    } finally {
      setPending(false);
    }
  }
  if (!info?.files && !error) {
    return confirm ? <p className="wide muted-text" role="status">{t("Audio eliminado. Conservas la transcripción.", "Audio deleted. Your transcript is preserved.")}</p> : null;
  }
  return <div className="wide recording-controls">
    {info && <span>{info.files} WAV · {(info.bytes / 1e6).toLocaleString(locale, { maximumFractionDigits: 2 })} MB</span>}
    {confirm && <p>{t("Se borrará el audio de esta reunión de forma permanente. La transcripción y las citas se conservan.", "Permanently delete the audio for this session? The transcript and citations will be kept.")}</p>}
    {confirm && resumeRecording && <p className="warning">{t("El Mac volverá a guardar audio al reanudar. Desmarca la opción para evitarlo.", "This Mac will record again when you resume. Uncheck the option to disable recording.")}</p>}
    {confirm && <button key="cancel" type="button" ref={cancel} disabled={pending} onClick={dismiss}>{t("Cancelar", "Cancel")}</button>}
    {info && !confirm && <button key="request" type="button" ref={removeTrigger} onClick={() => setConfirm(true)}>
      <Trash2 size={14} />{t("Borrar solo el audio", "Delete audio only")}
    </button>}
    {confirm && <button key="delete" type="button" className="danger" disabled={pending} onClick={() => void remove()}>
      <Trash2 size={14} />{t("Confirmar borrado de audio", "Confirm audio deletion")}
    </button>}
    {error && <span className="warning" role="alert">{error}</span>}
  </div>;
}

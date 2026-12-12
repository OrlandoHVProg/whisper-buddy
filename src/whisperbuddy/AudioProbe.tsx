import { AudioLines, CircleStop } from "lucide-react";
import { useRef, useState } from "react";
import { commands, type AudioSignal, type CaptureOptions } from "./api";
import { useI18n } from "./i18n";
import { verifyCaptureSources } from "./setupPolicy";

interface Props {
  options: CaptureOptions;
  processName?: string;
  disabled: boolean;
  run: (title: string, action: () => Promise<void>, onError: (reason: unknown) => void) => Promise<void>;
}

export function AudioProbe({ options, processName, disabled, run }: Props) {
  const { t } = useI18n();
  const [signals, setSignals] = useState<[AudioSignal, AudioSignal] | null>(null);
  const [error, setError] = useState("");
  const [running, setRunning] = useState(false);
  const cancelled = useRef(false);
  const label = {
    missing: t("sin conexión", "no data"),
    quiet: t("nivel bajo o silencio", "quiet or silent"),
    audible: t("con sonido", "sound detected"),
  };
  const fail = (reason: unknown) => setError(reason instanceof Error ? reason.message : String(reason));

  function test() {
    cancelled.current = false;
    setRunning(true);
    setSignals(null);
    setError("");
    void run(t("Probando audio", "Testing audio"), async () => {
      await verifyCaptureSources(options, t, processName);
      if (!cancelled.current) {
        const result = await commands.probeAudio(options);
        if (!cancelled.current) setSignals(result);
      }
    }, fail).finally(() => setRunning(false));
  }

  return <div className="wide audio-probe">
    {running
      ? <button type="button" onClick={() => {
        cancelled.current = true;
        void commands.stopAudioProbe().catch(fail);
      }}><CircleStop size={16} aria-hidden="true" />{t("Detener prueba", "Stop test")}</button>
      : <button type="button" className="primary" disabled={disabled} onClick={test}><AudioLines size={16} aria-hidden="true" />{t("Probar audio durante 10 s", "Test audio for 10 s")}</button>}
    <p className="muted-text" role="status">{running
      ? t("Habla y reproduce sonido en la fuente remota. La prueba es local y no se guarda.", "Speak and play sound on the remote source. This test stays on your Mac and is never saved.")
      : signals ? t(`Micrófono · ${label[signals[0]]}. Audio remoto · ${label[signals[1]]}.`, `Microphone · ${label[signals[0]]}. Call audio · ${label[signals[1]]}.`)
        : t("Comprueba las dos pistas sin guardar ni enviar audio.", "Check both tracks without saving or sending audio.")}</p>
    {error && <span className="warning" role="alert">{error}</span>}
  </div>;
}

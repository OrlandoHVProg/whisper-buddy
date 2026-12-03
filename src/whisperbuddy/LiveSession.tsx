import {
  Camera,
  Captions,
  Circle,
  Eye,
  EyeOff,
  GripHorizontal,
  Lightbulb,
  Maximize2,
  Mic,
  Minimize2,
  Monitor,
  Pause,
  Pin,
  PinOff,
  ShieldOff,
  Square,
  Settings2,
  TextQuote,
  Zap,
  ZapOff,
} from "lucide-react";
import { useEffect, useState, useSyncExternalStore, type Ref } from "react";
import type { Channel } from "./api";
import { BrandIcon } from "./BrandIcon";
import type { LiveTracks } from "./liveCapture";

export type LivePanel = "split" | "transcript" | "assistant" | "none";

export function toggleLivePanel(panel: LivePanel, target: "assistant" | "transcript", compact: boolean): LivePanel {
  if (!compact) return panel === target ? "split" : target;
  if (panel === "split") return target === "assistant" ? "transcript" : "assistant";
  if (panel === target) return "none";
  return panel === "none" ? target : "split";
}

type LiveSessionProps = {
  title: string;
  startedAt?: number | null;
  tracks: LiveTracks;
  auto: boolean;
  muted: boolean;
  privacyOff: boolean;
  compact: boolean;
  pinned: boolean;
  showExcerpt: boolean;
  chatActivity: boolean;
  panel: LivePanel;
  shellRef: Ref<HTMLElement>;
  excerpt?: { text: string; provisional: boolean };
  busy?: boolean;
  onPanel: (panel: LivePanel) => void;
  onAnswer: () => void;
  onScreenshot: () => void;
  onPause: () => void;
  onFinish: () => void;
  /** The next press ends the meeting. */
  finishArmed: boolean;
  onCompact: () => void;
  onPin: () => void;
  onExcerpt: () => void;
  onDrag: () => void;
  onMove: (x: number, y: number) => void;
  onSettings: () => void;
  onToggleAutoMute: () => void;
  onRetryTranscription: (channel: Channel) => void;
};

const trackLabels = { mic: "Micrófono", system: "Audio remoto" };
const stateLabels = {
  starting: "Conectando",
  live: "conectado",
  gap: "Sin señal",
  idle: "En espera",
};

function clock(seconds: number) {
  const elapsed = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(elapsed / 3600);
  const minutes = Math.floor((elapsed % 3600) / 60);
  const remainder = elapsed % 60;
  const pair = (value: number) => String(value).padStart(2, "0");
  return hours > 0 ? `${hours}:${pair(minutes)}:${pair(remainder)}` : `${pair(minutes)}:${pair(remainder)}`;
}

function LiveClock({ startedAt }: { startedAt?: number | null }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [startedAt]);
  return <span className="live-clock" role="timer" aria-label="Tiempo transcurrido">
    <Circle size={6} fill="currentColor" aria-hidden="true" />
    {clock((now - (startedAt ?? now)) / 1000)}
  </span>;
}

export function AudioTrack({ channel, tracks, onRetry }: { channel: Channel; tracks: LiveTracks; onRetry?: () => void }) {
  const status = useSyncExternalStore(tracks.subscribe, () => tracks.get(channel));
  const Icon = channel === "mic" ? Mic : Monitor;
  const state = status?.state ?? "idle";
  const label = trackLabels[channel];
  const level = status?.level ?? 0;
  const description = `${label} ${stateLabels[state].toLowerCase()}`;
  return (
    <span className={`live-track ${state}`} title={status?.detail ?? description}>
      <Icon size={14} aria-hidden="true" />
      <span className="live-track-label">{label}</span>
      <span className="live-track-state">
        <Circle size={6} fill={state === "live" ? "currentColor" : "none"} role="img" aria-label={description} />
        {(state === "gap" || state === "starting") && <span>{stateLabels[state]}</span>}
      </span>
      {state === "live" && <span className="live-signal" title="Nivel de audio recibido" aria-hidden="true">{[64, 420, 1600].map((threshold) => <i key={threshold} data-signal={level >= threshold || undefined} />)}</span>}
      {state === "live" && status?.transcription && <span className="live-transcription-state" role="status" title={status.transcription.detail}>
        {status.transcription.state === "recovering" ? "Recuperando transcripción…" : "Transcripción interrumpida"}
      </span>}
      {state === "live" && status?.transcription?.retryAvailable && onRetry && <button type="button" className="live-transcription-retry"
        aria-label={`Reintentar transcripción de ${label.toLowerCase()}`} onClick={onRetry}>Reintentar</button>}
    </span>
  );
}

export function LiveSession({
  title, startedAt, tracks, auto, muted, privacyOff, compact, pinned, showExcerpt, chatActivity, panel, shellRef, excerpt, busy,
  onPanel, onAnswer, onScreenshot, onPause, onFinish, finishArmed, onCompact, onPin, onExcerpt, onDrag, onMove, onSettings, onToggleAutoMute, onRetryTranscription,
}: LiveSessionProps) {
  const assistantOpen = panel === "assistant" || (compact && panel === "split");
  const transcriptOpen = panel === "transcript" || (compact && panel === "split");
  const autoStatus = !auto ? "Auto-Answer desactivado" : muted ? "Auto-Answer silenciado" : "Auto-Answer activo";

  return (
    <header className="live-shell" ref={shellRef}>
      <div className="live-toolbar" onMouseDown={(event) => {
        if (!compact || event.button !== 0 || event.detail !== 1 || event.ctrlKey) return;
        if (!(event.target instanceof Element)) return;
        const control = event.target.closest("button, a, input, select, textarea, summary, [role='button'], [contenteditable], [tabindex]");
        if (control && !control.classList.contains("overlay-drag")) return;
        if (!control) event.preventDefault();
        onDrag();
      }}>
        <div className="live-identity">
          {compact && <button type="button" className="live-action overlay-drag" title="Arrastra o usa las flechas para mover la ventana" aria-label="Mover la ventana"
            aria-keyshortcuts="ArrowLeft ArrowUp ArrowRight ArrowDown"
            onKeyDown={(event) => {
              const directions = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
              const direction = directions[event.key as keyof typeof directions];
              if (!direction) return;
              event.preventDefault();
              onMove(direction[0], direction[1]);
            }}>
            <GripHorizontal size={15} aria-hidden="true" />
          </button>}
          <BrandIcon className="live-brand" alt="WhisperBuddy" />
          {!compact && <h1 title={title}>{title}</h1>}
          <LiveClock startedAt={startedAt} />
        </div>
        <div className="live-actions" role="group" aria-label="Controles de la reunión">
          <button type="button" className="live-action live-answer" aria-keyshortcuts="Meta+Enter" title="Sugerir una respuesta con el contexto reciente" onClick={onAnswer} disabled={busy}>
            Responder <kbd aria-hidden="true">⌘↩</kbd>
          </button>
          <button type="button" className="live-action live-capture" onClick={onScreenshot} disabled={busy}
            aria-label="Capturar pantalla" aria-keyshortcuts="Meta+Shift+Enter" title="Capturar pantalla (⌘⇧↩)">
            <Camera size={16} aria-hidden="true" /> <span>Captura</span><kbd aria-hidden="true">⌘⇧↩</kbd>
          </button>
          <button type="button" className={`live-action${compact ? " live-icon overlay-assistant" : ""}`} aria-label="Asistencia" aria-keyshortcuts="Meta+Shift+J" title="Asistencia (⌘⇧J)" aria-pressed={assistantOpen} aria-controls="meeting-assistant"
            onClick={() => onPanel(toggleLivePanel(panel, "assistant", compact))}>
            <Lightbulb size={16} aria-hidden="true" /> {!compact && <span>Asistencia</span>}
            {compact && chatActivity && <Circle className="overlay-chat-activity" size={5} fill="currentColor" aria-label="Actividad nueva en Asistencia" role="img" />}
          </button>
          {compact && <>
            <button type="button" className="live-action live-icon overlay-transcript" aria-label="Transcripción" title="Mostrar u ocultar la transcripción" aria-controls="meeting-transcript"
              aria-pressed={transcriptOpen} onClick={() => onPanel(toggleLivePanel(panel, "transcript", compact))}>
              <Captions size={15} aria-hidden="true" />
            </button>
            <button type="button" className="live-action overlay-caption-toggle" aria-label="Franja de transcripción" title={showExcerpt ? "Ocultar franja de transcripción" : "Mostrar franja de transcripción"} aria-controls="meeting-excerpt"
              aria-pressed={showExcerpt} onClick={onExcerpt}>
              {showExcerpt ? <Eye size={15} aria-hidden="true" /> : <EyeOff size={15} aria-hidden="true" />}
            </button>
            <button type="button" className="live-action live-icon" aria-label="Mantener encima" title={pinned ? "Quitar de encima" : "Mantener encima"}
              aria-pressed={pinned} onClick={onPin}>
              {pinned ? <Pin size={15} aria-hidden="true" /> : <PinOff size={15} aria-hidden="true" />}
            </button>
          </>}
          <button type="button" className="live-action live-icon"
            aria-label="Modo compacto" title={compact ? "Volver a la vista completa para escribir" : "Abrir vista flotante"}
            aria-pressed={compact} onClick={onCompact}>
            {compact ? <Maximize2 size={16} aria-hidden="true" /> : <Minimize2 size={16} aria-hidden="true" />}
            {!compact && <span>Flotante</span>}
          </button>
          <button type="button" className="live-action live-icon" aria-label="Ajustes" title="Ajustes" onClick={onSettings}>
            <Settings2 size={15} aria-hidden="true" />
          </button>
          <button type="button" className="live-action live-icon" aria-label="Pausar" title="Pausar"
            onClick={onPause} disabled={busy}>
            <Pause size={16} aria-hidden="true" />
          </button>
          <button type="button" className={`live-action live-finish${finishArmed ? " armed" : ""}`} onClick={onFinish} disabled={busy}
            aria-label={finishArmed ? "Confirmar fin" : "Terminar"} title={finishArmed ? "Pulsa de nuevo para terminar la reunión" : "Terminar reunión"}>
            <Square size={13} aria-hidden="true" />
            <span className="live-finish-label" aria-hidden="true">
              <span className="live-finish-measure">Confirmar fin</span>
              <span>{finishArmed ? "Confirmar fin" : "Terminar"}</span>
            </span>
          </button>
        </div>
        <div className="live-tracks" role="group" aria-label="Pistas de audio">
          <AudioTrack channel="mic" tracks={tracks} onRetry={() => onRetryTranscription("mic")} />
          <AudioTrack channel="system" tracks={tracks} onRetry={() => onRetryTranscription("system")} />
          <button type="button" className="live-auto" aria-label={autoStatus} aria-pressed={auto && !muted}
            title={!auto ? "Activar Auto-Answer" : muted ? "Reactivar Auto-Answer" : "Silenciar Auto-Answer"}
            data-muted={auto && muted || undefined} onClick={onToggleAutoMute}>
            {auto && !muted ? <Zap size={14} aria-hidden="true" /> : <ZapOff size={14} aria-hidden="true" />} Auto
          </button>
          {privacyOff && <span className="live-privacy-off"><ShieldOff size={14} aria-hidden="true" /> Privacidad desactivada</span>}
          {compact && <h1 title={title}>{title}</h1>}
        </div>
      </div>
      <div id="meeting-excerpt" className="live-excerpt" hidden={compact && !showExcerpt}>
        {!compact && <button type="button" className="live-action live-transcript" aria-label="Transcripción" title="Alternar entre transcripción y vista dividida" aria-pressed={transcriptOpen} aria-controls="meeting-transcript"
          onClick={() => onPanel(toggleLivePanel(panel, "transcript", false))}>
          <Captions size={15} aria-hidden="true" /> <span>Transcripción</span>
        </button>}
        {compact && <TextQuote size={15} aria-hidden="true" />}
        <p className="live-excerpt-text" data-provisional={excerpt?.provisional || undefined}>
          {excerpt?.provisional && <span className="live-provisional">Provisional</span>}
          <span>{excerpt?.text ?? "En espera de una intervención remota"}</span>
        </p>
      </div>
    </header>
  );
}

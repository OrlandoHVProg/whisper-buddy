import {
  Camera,
  Captions,
  Circle,
  Cloud,
  CloudOff,
  CornerDownRight,
  Eye,
  EyeOff,
  GripHorizontal,
  Lightbulb,
  Laptop,
  SlidersHorizontal,
  Maximize2,
  Mic,
  Minimize2,
  Monitor,
  Pause,
  Pin,
  PinOff,
  RotateCcw,
  ShieldOff,
  Square,
  Settings2,
  TextQuote,
  Zap,
  ZapOff,
} from "lucide-react";
import { useEffect, useRef, useState, useSyncExternalStore, type Ref } from "react";
import type { Channel, Provider } from "./api";
import { Brand, BrandIcon } from "./BrandIcon";
import type { MainTitlebar } from "./WindowControls";
import { useI18n } from "./i18n";
import type { LiveTracks } from "./liveCapture";
import "./liveAssistance.css";

export type LivePanel = "split" | "transcript" | "assistant" | "none";

export function toggleLivePanel(panel: LivePanel, target: "assistant" | "transcript", compact: boolean): LivePanel {
  if (!compact) return panel === target ? "split" : target;
  if (panel === "split") return target === "assistant" ? "transcript" : "assistant";
  if (panel === target) return "none";
  return panel === "none" ? target : "split";
}

type LiveSessionProps = {
  title: string;
  titlebar?: MainTitlebar;
  startedAt?: number | null;
  tracks: LiveTracks;
  auto: boolean;
  muted: boolean;
  blockedReason?: string;
  route: string;
  provider: Provider;
  audioConsent: boolean;
  targetTime?: string;
  waiting: boolean;
  onOptions: () => void;
  opacity: number;
  onOpacity: (value: number) => void;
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

const stateLabels = {
  starting: ["Conectando", "Connecting"],
  live: ["conectado", "connected"],
  gap: ["Sin señal", "No signal"],
  idle: ["En espera", "Waiting"],
} as const;

function clock(seconds: number) {
  const elapsed = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(elapsed / 3600);
  const minutes = Math.floor((elapsed % 3600) / 60);
  const remainder = elapsed % 60;
  const pair = (value: number) => String(value).padStart(2, "0");
  return hours > 0 ? `${hours}:${pair(minutes)}:${pair(remainder)}` : `${pair(minutes)}:${pair(remainder)}`;
}

function LiveClock({ startedAt }: { startedAt?: number | null }) {
  const { t } = useI18n();
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [startedAt]);
  return <span className="live-clock" role="timer" aria-label={t("Tiempo transcurrido", "Elapsed time")}>
    <Circle size={6} fill="currentColor" aria-hidden="true" />
    {clock((now - (startedAt ?? now)) / 1000)}
  </span>;
}

export function AudioTrack({ channel, tracks, onRetry, compact = false }: { channel: Channel; tracks: LiveTracks; onRetry?: () => void; compact?: boolean }) {
  const { t } = useI18n();
  const status = useSyncExternalStore(tracks.subscribe, () => tracks.get(channel));
  const Icon = channel === "mic" ? Mic : Monitor;
  const state = status?.state ?? "idle";
  const label = channel === "mic" ? t("Micrófono", "Microphone") : t("Audio remoto", "Remote audio");
  const level = status?.level ?? 0;
  const [stateEs, stateEn] = stateLabels[state];
  const stateLabel = t(stateEs, stateEn);
  const description = `${label} ${stateLabel.toLowerCase()}`;
  const retryLabel = t(`Reintentar transcripción de ${label.toLowerCase()}`, `Retry ${label.toLowerCase()} transcription`);
  const detail = status?.detail === "Sin señal del dispositivo"
    ? t("Sin señal del dispositivo", "No device signal")
    : status?.detail;
  return (
    <span className={`live-track ${state}`} title={detail ?? description}>
      <Icon size={14} aria-hidden="true" />
      <span className="live-track-label">{label}</span>
      <span className="live-track-state">
        <Circle size={6} fill={state === "live" ? "currentColor" : "none"} role="img" aria-label={description} />
        {(state === "gap" || state === "starting") && <span>{stateLabel}</span>}
      </span>
      {state === "live" && <span className="live-signal" title={t("Nivel de audio recibido", "Incoming audio level")} aria-hidden="true">{[64, 420, 1600].map((threshold) => <i key={threshold} data-signal={level >= threshold || undefined} />)}</span>}
      {state === "live" && status?.transcription && <span className="live-transcription-state" role="status" title={status.transcription.detail}>
        {status.transcription.state === "recovering"
          ? compact ? t("Recuperando…", "Recovering…") : t("Recuperando transcripción…", "Recovering transcription…")
          : compact ? t("Sin transcribir", "No captions") : t("Transcripción interrumpida", "Transcription interrupted")}
      </span>}
      {state === "live" && status?.transcription?.retryAvailable && onRetry && <button type="button" className="live-transcription-retry"
        aria-label={retryLabel} title={retryLabel} onClick={onRetry}>
        {compact ? <RotateCcw size={14} aria-hidden="true" /> : t("Reintentar", "Retry")}
      </button>}
    </span>
  );
}

export function LiveSession({
  title, titlebar, startedAt, tracks, auto, muted, privacyOff, compact, pinned, showExcerpt, chatActivity, panel, shellRef, excerpt, busy,
  blockedReason, route, provider, audioConsent, targetTime, waiting, onOptions, opacity, onOpacity,
  onPanel, onAnswer, onScreenshot, onPause, onFinish, finishArmed, onCompact, onPin, onExcerpt, onDrag, onMove, onSettings, onToggleAutoMute, onRetryTranscription,
}: LiveSessionProps) {
  const { t } = useI18n();
  const assistantOpen = panel === "assistant" || (compact && panel === "split");
  const transcriptOpen = panel === "transcript" || (compact && panel === "split");
  const [viewOpen, setViewOpen] = useState(false);
  const viewTrigger = useRef<HTMLButtonElement>(null);
  const firstViewControl = useRef<HTMLButtonElement>(null);
  const windowControl = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (!compact) setViewOpen(false); }, [compact]);
  const autoActive = auto && !muted && !blockedReason;
  const autoStatus = !auto ? t("Auto-Answer desactivado", "Auto-Answer off")
    : blockedReason ? t(`Auto-Answer en espera · ${blockedReason}`, `Auto-Answer waiting · ${blockedReason}`)
    : muted ? t("Auto-Answer silenciado", "Auto-Answer muted") : t("Auto-Answer activo", "Auto-Answer on");
  const target = targetTime ? t(`Responder a la intervención remota de ${targetTime}`, `Reply to the remote turn at ${targetTime}`)
    : t("En espera de una intervención remota", "Waiting for remote speech");
  const answerTitle = waiting ? t("Cancelar la espera", "Cancel waiting") : target;
  const routeTitle = t("Revisar el proveedor y los permisos", "Review provider and permissions");
  const cloud = provider === "gemini_flash" || provider === "gemini_live";
  const audioBlocked = provider === "gemini_live" && !audioConsent;
  const RouteIcon = audioBlocked ? CloudOff : cloud ? Cloud : Laptop;
  const channel = !cloud ? t("En el Mac", "On this Mac") : audioBlocked ? t("Bloqueado", "Blocked")
    : provider === "gemini_live" ? t("Texto y audio", "Text and audio") : t("Texto", "Text");
  const targetStamp = <span id="meeting-target" className="live-target" title={target} role={waiting ? "status" : undefined}>
    {targetTime && <><CornerDownRight size={13} aria-hidden="true" /><time>{targetTime}</time></>}
    <span className={waiting ? undefined : "visually-hidden"}>{waiting ? t("Esperando fin de frase…", "Waiting for the turn to finish…") : target}</span>
  </span>;

  return (
    <header className="live-shell" ref={shellRef} data-low-opacity={compact && opacity < 72 || undefined}>
      <div className="live-toolbar" data-tauri-drag-region={titlebar?.dragRegion} onMouseDown={(event) => {
        if (!compact || event.button !== 0 || event.detail !== 1 || event.ctrlKey) return;
        if (!(event.target instanceof Element)) return;
        const control = event.target.closest("button, a, input, select, textarea, summary, [role='button'], [contenteditable], [tabindex]");
        if (control && !control.classList.contains("overlay-drag")) return;
        if (!control) event.preventDefault();
        onDrag();
      }}>
        <div className="live-identity">
          {titlebar?.controls}
          {compact && <button type="button" className="live-action overlay-drag" title={t("Arrastra o usa las flechas para mover la ventana", "Drag or use the arrow keys to move the window")} aria-label={t("Mover la ventana", "Move window")}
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
          {compact ? <BrandIcon className="live-brand" alt="WhisperBuddy" /> : <Brand className="live-brand" />}
          <LiveClock startedAt={startedAt} />
        </div>
        <div className="live-actions" role="group" aria-label={t("Controles de la reunión", "Meeting controls")}>
          <button type="button" className="live-action live-answer" aria-keyshortcuts="Meta+Enter" title={answerTitle} aria-describedby="meeting-target" onClick={onAnswer} disabled={busy} data-waiting={waiting || undefined}>
            {waiting ? t("Cancelar", "Cancel") : t("Responder", "Reply")} <kbd aria-hidden="true">⌘↩</kbd>
          </button>
          <button type="button" className="live-action live-capture" onClick={onScreenshot} disabled={busy}
            aria-label={t("Capturar pantalla", "Capture screen")} aria-keyshortcuts="Meta+Shift+Enter" title={t("Capturar pantalla (⌘⇧↩)", "Capture screen (⌘⇧↩)")}>
            <Camera size={16} aria-hidden="true" /> <span>{t("Captura", "Capture")}</span><kbd aria-hidden="true">⌘⇧↩</kbd>
          </button>
          {compact && <button type="button" className="live-action live-icon overlay-transcript" aria-label={t("Transcripción", "Transcript")}
            title={transcriptOpen ? t("Ocultar transcripción", "Hide transcript") : t("Mostrar transcripción", "Show transcript")}
            aria-controls="meeting-transcript" aria-pressed={transcriptOpen} onClick={() => onPanel(toggleLivePanel(panel, "transcript", true))}>
            <Captions size={16} aria-hidden="true" />
          </button>}
          <button type="button" className={`live-action${compact ? " live-icon overlay-assistant" : ""}`} aria-label={t("Asistencia", "Assistant")} aria-keyshortcuts="Meta+Shift+J"
            title={!compact ? t("Asistencia (⌘⇧J)", "Assistant (⌘⇧J)") : assistantOpen ? t("Ocultar asistencia (⌘⇧J)", "Hide assistant (⌘⇧J)") : t("Mostrar asistencia (⌘⇧J)", "Show assistant (⌘⇧J)")}
            aria-pressed={assistantOpen} aria-controls="meeting-assistant"
            onClick={() => onPanel(toggleLivePanel(panel, "assistant", compact))}>
            <Lightbulb size={16} aria-hidden="true" /> {!compact && <span>{t("Asistencia", "Assistant")}</span>}
            {compact && chatActivity && <Circle className="overlay-chat-activity" size={5} fill="currentColor" aria-label={t("Actividad nueva en Asistencia", "New activity in Assistant")} role="img" />}
          </button>
          {compact && <button type="button" ref={viewTrigger} id="live-view-trigger" className="live-action live-view-trigger" aria-label={t("Vista", "View")}
            title={t("Vista y ajustes", "View and settings")} aria-controls="live-view" aria-expanded={viewOpen} onClick={() => setViewOpen(!viewOpen)}
            onKeyDown={(event) => {
              if (!viewOpen) return;
              if (event.key === "Escape") setViewOpen(false);
              // The disclosure is rendered below the toolbar, after the recording controls.
              if (event.key === "Tab" && !event.shiftKey) {
                event.preventDefault();
                firstViewControl.current?.focus({ preventScroll: true });
              }
            }}>
            <SlidersHorizontal size={15} aria-hidden="true" /><span>{t("Vista", "View")}</span>
          </button>}
          <button type="button" ref={windowControl} className="live-action live-icon live-window"
            aria-label={t("Modo compacto", "Compact mode")} disabled={titlebar?.fullscreen}
            title={titlebar?.fullscreen ? t("Sal de pantalla completa para abrir el flotante", "Exit full screen to open the floating view")
              : compact ? t("Volver a la vista completa para escribir", "Return to full view to type") : t("Abrir vista flotante", "Open floating view")}
            aria-pressed={compact} onClick={onCompact}>
            {compact ? <Maximize2 size={16} aria-hidden="true" /> : <Minimize2 size={16} aria-hidden="true" />}
            {!compact && <span>{t("Flotante", "Float")}</span>}
          </button>
          <button type="button" className="live-action live-icon live-pause" aria-label={t("Pausar", "Pause")} title={t("Pausar", "Pause")}
            onClick={onPause} disabled={busy}>
            <Pause size={16} aria-hidden="true" />
          </button>
          <button type="button" className={`live-action live-finish${finishArmed ? " armed" : ""}`} onClick={onFinish} disabled={busy}
            aria-label={finishArmed ? t("Confirmar fin", "Confirm end") : t("Terminar", "End")} title={finishArmed ? t("Pulsa de nuevo para terminar la reunión", "Press again to end the meeting") : t("Terminar reunión", "End meeting")}>
            <Square size={10} fill="currentColor" aria-hidden="true" />
            <span className="live-finish-label" aria-hidden="true">
              <span className="live-finish-measure">{t("Confirmar fin", "Confirm end")}</span>
              <span>{finishArmed ? t("Confirmar fin", "Confirm end") : t("Terminar", "End")}</span>
            </span>
          </button>
          {/* Same place as in the library and in a saved meeting. */}
          {!compact && <button type="button" className="live-action live-icon live-settings" aria-label={t("Ajustes", "Settings")} title={t("Ajustes", "Settings")} onClick={onSettings}>
            <Settings2 size={17} aria-hidden="true" />
          </button>}
        </div>
        <div className="live-tracks" role="group" aria-label={t("Pistas de audio", "Audio tracks")}>
          {!compact && <h1 title={title}>{title}</h1>}
          <AudioTrack channel="mic" tracks={tracks} compact={compact} onRetry={() => onRetryTranscription("mic")} />
          <AudioTrack channel="system" tracks={tracks} compact={compact} onRetry={() => onRetryTranscription("system")} />
          <button type="button" className="live-auto" aria-label={autoStatus} aria-pressed={autoActive}
            title={blockedReason ?? (!auto ? t("Activar Auto-Answer", "Turn on Auto-Answer") : muted ? t("Reactivar Auto-Answer", "Unmute Auto-Answer") : t("Silenciar Auto-Answer", "Mute Auto-Answer"))}
            data-muted={auto && muted || undefined} data-blocked={auto && Boolean(blockedReason) || undefined} onClick={onToggleAutoMute}>
            {autoActive ? <Zap size={14} aria-hidden="true" /> : <ZapOff size={14} aria-hidden="true" />}
            {auto && blockedReason ? t("Auto en espera", "Auto waiting") : "Auto"}
          </button>
          <button type="button" className="live-route" title={`${route} · ${routeTitle}`} aria-label={route} data-blocked={audioBlocked || undefined} onClick={onOptions}>
            {compact && assistantOpen ? <><RouteIcon size={14} aria-hidden="true" />{channel}</> : route}
          </button>
          {compact && targetStamp}
          {privacyOff && <span className="live-privacy-off"><ShieldOff size={14} aria-hidden="true" /> {t("Visible al compartir", "Visible when sharing")}</span>}
          {compact && <h1 title={title}>{title}</h1>}
        </div>
        {compact && <div id="live-view" className="floating-view-controls" role="group" aria-labelledby="live-view-trigger" hidden={!viewOpen}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              setViewOpen(false);
              viewTrigger.current?.focus({ preventScroll: true });
              return;
            }
            if (event.key !== "Tab") return;
            // WebKit can skip buttons on macOS. Leave the group at either end.
            const controls = Array.from(event.currentTarget.querySelectorAll<HTMLElement>("button:enabled, input:enabled"));
            const current = controls.findIndex(control => control === event.target);
            if (current < 0) return;
            event.preventDefault();
            const next = current + (event.shiftKey ? -1 : 1);
            if (next === controls.length) setViewOpen(false);
            const destination = controls[next] ?? (event.shiftKey ? viewTrigger : windowControl).current;
            destination?.focus({ preventScroll: true });
          }}>
          <button type="button" ref={firstViewControl} className="live-action overlay-caption-toggle" aria-label={t("Franja de transcripción", "Transcript strip")} title={showExcerpt ? t("Ocultar franja de transcripción", "Hide transcript strip") : t("Mostrar franja de transcripción", "Show transcript strip")} aria-controls="meeting-excerpt"
            aria-pressed={showExcerpt} onClick={onExcerpt}>
            {showExcerpt ? <Eye size={15} aria-hidden="true" /> : <EyeOff size={15} aria-hidden="true" />}{t("Franja", "Strip")}
          </button>
          <button type="button" className="live-action" aria-label={t("Mantener encima", "Keep on top")} title={pinned ? t("Quitar de encima", "Stop keeping on top") : t("Mantener encima", "Keep on top")}
            aria-pressed={pinned} onClick={onPin}>
            {pinned ? <Pin size={15} aria-hidden="true" /> : <PinOff size={15} aria-hidden="true" />}{t("Fijar", "Pin")}
          </button>
          <label>{t("Fondo", "Background")} <input type="range" aria-label={t("Opacidad del fondo", "Background opacity")} aria-valuetext={`${opacity}%`} min={32} max={100} value={opacity} onChange={(event) => onOpacity(Number(event.target.value))} /> {opacity}%</label>
          <button type="button" className="live-action" aria-label={t("Ajustes", "Settings")} onClick={() => { setViewOpen(false); onSettings(); }}>
            <Settings2 size={15} aria-hidden="true" />{t("Ajustes", "Settings")}
          </button>
        </div>}
      </div>
      <div id="meeting-excerpt" className="live-excerpt" hidden={compact && !showExcerpt}>
        {!compact && <button type="button" className="live-action live-transcript" aria-label={t("Transcripción", "Transcript")} title={t("Alternar entre transcripción y vista dividida", "Toggle between transcript and split view")} aria-pressed={transcriptOpen} aria-controls="meeting-transcript"
          onClick={() => onPanel(toggleLivePanel(panel, "transcript", false))}>
          <Captions size={17} aria-hidden="true" />
        </button>}
        {compact ? <TextQuote size={15} aria-hidden="true" /> : targetStamp}
        <p className="live-excerpt-text" title={excerpt?.text} data-provisional={excerpt?.provisional || undefined}>
          {excerpt?.provisional && <span className="live-provisional">{t("Provisional", "Partial")}</span>}
          <span>{excerpt?.text ?? t("En espera de una intervención remota", "Waiting for remote speech")}</span>
        </p>
      </div>
    </header>
  );
}

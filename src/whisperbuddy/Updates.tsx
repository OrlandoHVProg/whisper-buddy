import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowDownToLine, ArrowUpRight, CheckCircle2, RefreshCw } from "lucide-react";
import { version } from "../../package.json";
import { Modal } from "./Dialog";
import { useI18n } from "./i18n";
import "./updates.css";

interface Offer { version: string; installable: boolean }
type Phase = "idle" | "checking" | "current" | "available" | "installing" | "failed";
const optOut = "whisperbuddy.updates.disabled";

function startupEnabled() {
  try { return localStorage.getItem(optOut) !== "1"; }
  catch { return false; }
}

export function useUpdates() {
  const [enabled, setEnabled] = useState(startupEnabled);
  const [phase, setPhase] = useState<Phase>("idle");
  const [offer, setOffer] = useState<Offer | null>(null);
  const [dismissed, dismiss] = useState("");
  const [error, setError] = useState("");
  const started = useRef(false);
  const pending = useRef(false);

  async function check() {
    if (pending.current) return;
    pending.current = true;
    setError("");
    setPhase("checking");
    setOffer(null);
    try {
      const result = await invoke<Offer | null>("wb_check_updates");
      setOffer(result);
      setPhase(result ? "available" : "current");
    } catch (reason) {
      setPhase("failed");
      setError(String(reason));
    } finally { pending.current = false; }
  }

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    if (startupEnabled()) void check();
  }, []);

  function toggle(value: boolean) {
    try {
      if (value) localStorage.removeItem(optOut);
      else localStorage.setItem(optOut, "1");
      setEnabled(value);
      if (error === "storage") setError("");
    } catch { setError("storage"); }
  }

  async function install() {
    if (!offer?.installable || pending.current) return;
    pending.current = true;
    setError("");
    setPhase("installing");
    try {
      await invoke("wb_install_update", { version: offer.version });
      // The native updater requests a restart on success. Keep the dialog locked until exit.
    } catch (reason) {
      pending.current = false;
      setPhase("failed");
      setError(String(reason));
      setOffer(null);
    }
  }

  async function view() {
    try { await invoke("wb_open_releases"); }
    catch { setError("open"); }
  }

  return { phase, enabled, toggle, offer, error, check, install, view, dismissed, dismiss };
}

export type Updates = ReturnType<typeof useUpdates>;

export function UpdateNotice({ updates, review }: { updates: Updates; review: () => void }) {
  const { t } = useI18n();
  const next = updates.offer?.version;
  if (!next || next === updates.dismissed) return null;
  return <aside className="update-notice" aria-label={t("Novedades", "What's new")}>
    <ArrowDownToLine size={17} aria-hidden="true" />
    <span role="status">{t(`WhisperBuddy ${next} disponible`, `WhisperBuddy ${next} is available`)}</span>
    <button type="button" className="quiet" onClick={() => updates.dismiss(next)}>{t("Ahora no", "Not now")}</button>
    <button type="button" id="review-update" onClick={review}>{t("Ver actualización", "Review update")}</button>
  </aside>;
}

export function UpdateButton({ open, updates, restoreFocus }: { open: () => void; updates: Updates; restoreFocus: boolean }) {
  const { t } = useI18n();
  return <button type="button" className="update-button" data-dialog-focus={restoreFocus || undefined} onClick={open}>
    <RefreshCw size={14} aria-hidden="true" />{t("Actualizaciones", "Updates")}
    {updates.offer && <span aria-hidden="true" />}
  </button>;
}

export function UpdateDialog({ updates, close, blocked }: {
  updates: Updates; close: () => void; blocked: boolean;
}) {
  const { t } = useI18n();
  const { phase, offer, error } = updates;
  const installing = phase === "installing";
  const checking = phase === "checking";
  const errors: Record<string, string> = {
    limited: t("GitHub ha limitado las consultas. Vuelve a intentarlo más tarde.", "GitHub has limited requests. Try again later."),
    release: t("No se pudo validar la información de la versión.", "Could not validate the release information."),
    changed: t("La versión disponible ha cambiado. Vuelve a buscar.", "The available release has changed. Check again."),
    busy: t("Hay una captura o una instalación en curso.", "A capture or installation is in progress."),
    verification: t("No se pudo descargar o verificar la actualización. Se conserva tu versión.", "Could not download or verify the update. Your version is unchanged."),
    install: t("No se pudo instalar. Comprueba los permisos de la carpeta de la app.", "Installation failed. Check permissions on the app folder."),
    open: t("No se pudo abrir GitHub en el navegador.", "Could not open GitHub in your browser."),
    storage: t("No se pudo guardar la preferencia.", "Could not save your preference."),
  };

  return <Modal title={t("Actualizaciones", "Updates")} className="update-dialog" close={close} closeDisabled={installing}>
    <div className="update-version">
      {phase === "current" ? <CheckCircle2 size={21} aria-hidden="true" /> : <ArrowDownToLine size={21} aria-hidden="true" />}
      <div>
        <strong role="status">{installing ? t("Descargando y verificando…", "Downloading and verifying…")
          : checking ? t("Buscando en GitHub…", "Checking GitHub…")
          : offer ? t(`WhisperBuddy ${offer.version} disponible`, `WhisperBuddy ${offer.version} is available`)
          : phase === "current" ? t("WhisperBuddy está al día", "WhisperBuddy is up to date")
          : t("Versiones de WhisperBuddy", "WhisperBuddy releases")}</strong>
        <p>{t("Versión instalada", "Installed version")} · {version}</p>
      </div>
    </div>
    {offer && <p className="update-detail">{!offer.installable
      ? t("Esta instalación requiere una actualización manual. Consulta la versión en GitHub y conserva el método de instalación que utilizaste.",
        "This installation requires a manual update. View the release on GitHub and use your original installation method.")
      : blocked ? t("Vuelve a la biblioteca y espera a que terminen las tareas en curso para instalar.", "Return to the library and wait for active tasks to finish before installing.")
      : t("La app comprobará la firma de la descarga y se reiniciará. Tus reuniones y preferencias se conservan. macOS puede pedirte permisos de nuevo.",
        "The app will verify the signature and restart. Your meetings and preferences stay on this Mac. macOS may ask for permissions again.")}</p>}
    {error && <p className="update-detail warning" role="alert">{errors[error] ?? t("No se pudo consultar GitHub. Comprueba tu conexión.", "Could not reach GitHub. Check your connection.")}</p>}
    <label className="update-preference">
      <input type="checkbox" checked={updates.enabled} disabled={installing} onChange={event => updates.toggle(event.target.checked)}
        aria-describedby="update-privacy" />
      {t("Buscar al abrir WhisperBuddy", "Check when WhisperBuddy opens")}
    </label>
    <p id="update-privacy">{t("Se consulta la última versión pública en GitHub sin enviar reuniones, notas ni código. Tú decides cuándo instalar.",
      "Checks the latest public release on GitHub without sending meetings, notes or code. You choose when to install.")}</p>
    <div className="modal-actions">
      <button type="button" disabled={installing} onClick={updates.view}>
        {t("Ver en GitHub", "View on GitHub")} <ArrowUpRight size={14} aria-hidden="true" />
      </button>
      {offer?.installable ? <button type="button" className="primary" disabled={installing || blocked} onClick={updates.install}>
        {installing ? t("Actualizando…", "Updating…") : t("Instalar y reiniciar", "Install and restart")}
      </button> : <button type="button" className="primary" disabled={checking} onClick={updates.check}>
        {t("Buscar actualizaciones", "Check for updates")}
      </button>}
    </div>
  </Modal>;
}

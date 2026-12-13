import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpRight } from "lucide-react";
import { useI18n } from "./i18n";
import "./whisperdev.css";

export function WhisperDevLink({ compact = false }: { compact?: boolean }) {
  const { t } = useI18n();
  const [failed, setFailed] = useState(false);
  const description = t("WhisperDev, abrir sitio web en el navegador", "WhisperDev, open website in browser");

  async function visit() {
    setFailed(false);
    try { await invoke("wb_open_whisperdev"); }
    catch { setFailed(true); }
  }

  return <span className="whisperdev-credit">
    <span>{compact ? t("de", "by") : t("Una app de", "An app by")}</span>
    <button type="button" role="link" aria-label={description} title={description} onClick={visit}>
      WhisperDev <ArrowUpRight size={14} aria-hidden="true" />
    </button>
    {failed && <span role="alert">{t("Abre whisperdev.es en tu navegador.", "Open whisperdev.es in your browser.")}</span>}
  </span>;
}

import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Maximize2, Minimize2, Minus, X } from "lucide-react";
import { useEffect, useState } from "react";
import { useI18n } from "./i18n";

// Injected only by the macOS build. A browser preview and other platforms
// retain their own window chrome, regardless of the user agent.
export const customTitlebar = typeof window !== "undefined" && isTauri()
  && (window as Window & { __WB_MAC_TITLEBAR__?: boolean }).__WB_MAC_TITLEBAR__ === true
  && getCurrentWindow().label === "launcher";

export type MainTitlebar = ReturnType<typeof useMainTitlebar>;

export function useMainTitlebar(compact: boolean, report: (error: unknown) => void) {
  const { t } = useI18n();
  const [{ maximized, fullscreen }, setState] = useState({ maximized: false, fullscreen: false });
  const visible = customTitlebar && !compact;
  useEffect(() => {
    if (!visible) return;
    const app = getCurrentWindow();
    let active = true;
    let revision = 0;
    let timer: ReturnType<typeof setTimeout>;
    function refresh() {
      const request = ++revision;
      void Promise.all([app.isMaximized(), app.isFullscreen()]).then(([maximized, fullscreen]) => {
        if (active && request === revision) setState({ maximized, fullscreen });
      }).catch((error) => { if (active && request === revision) report(error); });
    }
    // Also track zoom from a titlebar double click and changes via the Window menu.
    function schedule() {
      clearTimeout(timer);
      timer = setTimeout(refresh, 80);
    }
    refresh();
    window.addEventListener("resize", schedule);
    window.addEventListener("focus", refresh);
    return () => {
      active = false;
      clearTimeout(timer);
      window.removeEventListener("resize", schedule);
      window.removeEventListener("focus", refresh);
    };
  }, [visible, report]);

  if (!visible) return;
  const app = getCurrentWindow();
  const close = t("Cerrar ventana", "Close window");
  const minimize = t("Minimizar ventana", "Minimize window");
  const zoom = fullscreen ? t("Salir de pantalla completa", "Exit full screen")
    : maximized ? t("Restaurar ventana", "Restore window") : t("Maximizar ventana", "Maximize window");
  const zoomTitle = fullscreen ? zoom : t(
    `${zoom} · ⌥ clic para abrir a pantalla completa`,
    `${zoom} · Option-click to enter full screen`,
  );
  const ZoomIcon = maximized || fullscreen ? Minimize2 : Maximize2;
  return {
    fullscreen,
    // Tauri handles macOS double-click on mouseup. Its deep drag regions
    // automatically exclude links, form fields and buttons, including icons.
    dragRegion: fullscreen ? undefined : "deep",
    controls: <div className="window-controls" role="group" aria-label={t("Controles de ventana", "Window controls")} data-tauri-drag-region="false">
      <button type="button" className="window-close" aria-label={close} title={`${close} (⌘W)`}
        aria-keyshortcuts="Meta+W" onClick={() => void app.close().catch(report)}>
        <X aria-hidden="true" />
      </button>
      <button type="button" className="window-minimize" aria-label={minimize} title={`${minimize} (⌘M)`}
        aria-keyshortcuts="Meta+M" disabled={fullscreen} onClick={() => void app.minimize().catch(report)}>
        <Minus aria-hidden="true" />
      </button>
      <button type="button" className="window-zoom" aria-label={zoom} title={zoomTitle}
        onClick={(event) => {
          const action = fullscreen || event.altKey ? app.setFullscreen(!fullscreen) : app.toggleMaximize();
          void action.catch(report);
        }}>
        <ZoomIcon aria-hidden="true" />
      </button>
    </div>,
  };
}

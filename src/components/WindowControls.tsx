import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { isDesktop } from "../lib/desktop";
import {
  CloseIcon,
  MaximizeIcon,
  MinimizeIcon,
  RestoreIcon,
} from "./Icons";

type WindowAction = "minimize" | "toggle" | "close";

async function currentWindow() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}

function run(action: WindowAction) {
  if (!isDesktop()) return;

  void currentWindow()
    .then((win) => {
      if (action === "minimize") return win.minimize();
      if (action === "toggle") return win.toggleMaximize();
      return win.close();
    })
    .catch(() => {
      // Ohne native Schicht bleiben die Knöpfe wirkungslos.
    });
}

export function WindowControls() {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isDesktop()) return;

    let active = true;
    let unlisten: (() => void) | undefined;

    void currentWindow()
      .then(async (win) => {
        if (!active) return;
        setMaximized(await win.isMaximized());
        unlisten = await win.onResized(async () => {
          if (!active) return;
          setMaximized(await win.isMaximized());
        });
      })
      .catch(() => {
        // Kein Zugriff auf das Fenster: Steuerung bleibt neutral.
      });

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  return (
    <div className="window-controls" role="group" aria-label={t("window.controls")}>
      <button
        type="button"
        className="window-btn"
        title={t("window.minimize")}
        aria-label={t("window.minimizeLabel")}
        onClick={() => run("minimize")}
      >
        <MinimizeIcon size={16} />
      </button>
      <button
        type="button"
        className="window-btn"
        title={maximized ? t("window.restore") : t("window.maximize")}
        aria-label={maximized ? t("window.restoreLabel") : t("window.maximizeLabel")}
        onClick={() => run("toggle")}
      >
        {maximized ? <RestoreIcon size={15} /> : <MaximizeIcon size={15} />}
      </button>
      <button
        type="button"
        className="window-btn window-btn--close"
        title={t("window.close")}
        aria-label={t("window.closeLabel")}
        onClick={() => run("close")}
      >
        <CloseIcon size={17} />
      </button>
    </div>
  );
}

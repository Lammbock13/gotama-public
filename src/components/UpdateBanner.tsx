import { useTranslation } from "react-i18next";
import { InfoIcon } from "./Icons";
import { useUpdates } from "../lib/useUpdates";

function hintKey(platform: string): string {
  if (platform === "windows-x86_64") return "updates.hintWindows";
  if (platform.startsWith("darwin")) return "updates.hintMac";
  if (platform.startsWith("android")) return "updates.hintAndroid";
  return "updates.hintLinux";
}

/** Ruhiger Hinweis auf eine neue Version mit „Jetzt aktualisieren“ und „Später“. */
export function UpdateBanner() {
  const { t } = useTranslation();
  const updates = useUpdates();
  const status = updates.status;

  if (!status?.available || !status.version) return null;
  if (updates.dismissedVersion === status.version && updates.phase !== "installing") {
    return null;
  }

  const canAct = status.action === "auto" || status.action === "browser";
  const installing = updates.phase === "installing";

  return (
    <div className="banner update-banner" role="status">
      <span className="banner__icon">
        <InfoIcon size={18} />
      </span>
      <div className="banner__main">
        <p className="banner__title">
          {t("updates.available", { version: status.version })}
        </p>
        {status.notes ? <p className="banner__text">{status.notes}</p> : null}
        <p className="banner__text">{t(hintKey(status.platform))}</p>
        {status.action === "auto" ? (
          <p className="banner__text">{t("updates.autoNote")}</p>
        ) : null}
        {updates.installFailed ? (
          <p className="banner__text">{t("updates.installFailed")}</p>
        ) : null}
      </div>
      <div className="banner__actions">
        {canAct ? (
          <button
            className="btn btn--primary btn--sm"
            type="button"
            disabled={installing}
            onClick={() => void updates.installNow()}
          >
            {installing ? t("updates.installing") : t("updates.now")}
          </button>
        ) : null}
        {!installing ? (
          <button
            className="btn btn--secondary btn--sm"
            type="button"
            onClick={updates.dismiss}
          >
            {t("updates.later")}
          </button>
        ) : null}
      </div>
    </div>
  );
}

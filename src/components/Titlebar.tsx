import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  addProfileAccount,
  announceConnectionChange,
  announceProfileChange,
  switchProfile,
} from "../lib/desktop";
import { errorText } from "../lib/errors";
import { hrefForView } from "../lib/navigation";
import { profileInitials, profileTone } from "../lib/profile";
import { useConnection } from "../lib/useConnection";
import { useProfiles } from "../lib/useProfiles";
import { CheckIcon, MarkIcon, PlusIcon } from "./Icons";
import { WindowControls } from "./WindowControls";

interface TitlebarProps {
  /**
   * Im Assistenten führt das Zeichen nirgendwohin. Es bleibt an derselben
   * Stelle sichtbar, löst aber keinen Klick aus: Ein Wechsel in die App
   * würde die Einrichtung mitten im Ablauf verlassen.
   */
  brandInactive?: boolean;
}

function ProfileMenu() {
  const { t } = useTranslation();
  const { profiles } = useProfiles();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown | null>(null);
  const boxRef = useRef<HTMLDivElement>(null);

  const active = profiles.find((profile) => profile.active) ?? null;

  useEffect(() => {
    if (!open) return;

    const onPointer = (event: MouseEvent) => {
      if (boxRef.current && !boxRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onPointer);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onPointer);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  if (profiles.length === 0) return null;

  const onSwitch = async (id: string) => {
    if (busy) return;
    if (active?.id === id) {
      setOpen(false);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await switchProfile(id);
      announceConnectionChange();
      announceProfileChange();
      setOpen(false);
    } catch (caught) {
      setError(caught);
    } finally {
      setBusy(false);
    }
  };

  const onAdd = async () => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await addProfileAccount();
      announceConnectionChange();
      announceProfileChange();
      setOpen(false);
    } catch (caught) {
      setError(caught);
    } finally {
      setBusy(false);
    }
  };

  const accountLabel = active?.accountEmail ?? t("common.googleAccount");

  return (
    <div className="profile-menu" ref={boxRef}>
      <button
        type="button"
        className="profile-button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={
          active
            ? t("titlebar.profile.switchAria", { account: accountLabel })
            : t("titlebar.profile.switch")
        }
        title={active?.accountEmail ?? t("titlebar.profile.switch")}
        onClick={() => {
          setError(null);
          setOpen((value) => !value);
        }}
      >
        <span
          className={`profile-avatar profile-avatar--${profileTone(active?.accountEmail ?? active?.id)}`}
          aria-hidden="true"
        >
          {profileInitials(active?.accountEmail)}
        </span>
        <span className="profile-button__caret" aria-hidden="true">
          ▾
        </span>
      </button>

      {open ? (
        <div
          className="profile-popover"
          role="menu"
          aria-label={t("titlebar.profile.menuLabel")}
        >
          <p className="profile-popover__title">{t("titlebar.profile.title")}</p>
          <div className="profile-popover__list">
            {profiles.map((profile) => (
              <button
                key={profile.id}
                type="button"
                role="menuitemradio"
                aria-checked={profile.active}
                className={
                  profile.active
                    ? "profile-option profile-option--active"
                    : "profile-option"
                }
                onClick={() => void onSwitch(profile.id)}
                disabled={busy}
              >
                <span
                  className={`profile-avatar profile-avatar--sm profile-avatar--${profileTone(profile.accountEmail ?? profile.id)}`}
                  aria-hidden="true"
                >
                  {profileInitials(profile.accountEmail)}
                </span>
                <span className="profile-option__main">
                  <span className="profile-option__name">
                    {profile.accountEmail ?? t("common.googleAccount")}
                  </span>
                  <span className="profile-option__meta">
                    {profile.active
                      ? t("common.active")
                      : profile.needsReauth
                        ? t("common.needsReauth")
                        : profile.connected
                          ? t("common.connected")
                          : t("common.disconnected")}
                  </span>
                </span>
                {profile.active ? <CheckIcon size={16} /> : null}
              </button>
            ))}
          </div>

          {error ? (
            <p className="profile-popover__error" role="alert">
              {errorText(error, t)}
            </p>
          ) : null}

          <div className="profile-popover__foot">
            <button
              type="button"
              className="profile-popover__action"
              onClick={() => void onAdd()}
              disabled={busy}
            >
              <PlusIcon size={16} />
              {busy ? t("common.waitingForBrowser") : t("common.addProfile")}
            </button>
            <a
              className="profile-popover__action"
              href={hrefForView("settings")}
              onClick={() => setOpen(false)}
            >
              {t("titlebar.profile.manage")}
            </a>
          </div>
        </div>
      ) : null}
    </div>
  );
}

export function Titlebar({ brandInactive = false }: TitlebarProps) {
  const { t } = useTranslation();
  const { status, ready } = useConnection();
  const connected = status?.connected === true;
  const label = !ready
    ? t("common.connectionChecking")
    : connected
      ? t("common.connected")
      : t("common.disconnected");

  const brand = (
    <>
      <span className="brandmark">
        <MarkIcon size={24} />
      </span>
      <span className="titlebar__word">Gotama</span>
    </>
  );

  return (
    <header className="titlebar">
      {brandInactive ? (
        <span className="titlebar__brand titlebar__brand--static">{brand}</span>
      ) : (
        <a
          className="titlebar__brand"
          href={hrefForView("search")}
          aria-label={t("titlebar.brandLabel")}
        >
          {brand}
        </a>
      )}

      {/* Ziehen und Doppelklick übernimmt Tauri selbst (drag.js im Kern):
          erster Klick zieht das Fenster, Doppelklick schaltet zwischen
          maximiert und wiederhergestellt. Ein eigener Handler würde ein
          zweites Mal umschalten und die Wirkung damit aufheben. Das gilt für
          Windows und Linux gleich. */}
      <div className="titlebar__drag" data-tauri-drag-region aria-hidden="true" />

      <ProfileMenu />

      <a
        className={
          connected
            ? "connection connection--on"
            : ready
              ? "connection connection--off"
              : "connection"
        }
        href={hrefForView("settings")}
        title={t("titlebar.connectionManager")}
        aria-label={t("titlebar.connectionManager")}
      >
        <span className="connection__dot" />
        <span className="connection__label">{label}</span>
      </a>

      <span className="titlebar__divider" aria-hidden="true" />
      <WindowControls />
    </header>
  );
}

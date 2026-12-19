import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../components/Dialog";
import {
  AlertIcon,
  InfoIcon,
  LockIcon,
  PlusIcon,
  ShieldIcon,
  TrashIcon,
  UserIcon,
} from "../components/Icons";
import { LanguageSelect } from "../components/LanguageSelect";
import { Panel } from "../components/Panel";
import { StatusBadge } from "../components/StatusBadge";
import { changeLanguage as applyLanguage, currentLanguage } from "../i18n";
import type { LanguageCode } from "../i18n/languages";
import { ScopeTags } from "../lib/scopes";
import {
  addProfileAccount,
  announceConnectionChange,
  announceProfileChange,
  connectAccount,
  disconnectAccount,
  getAppInfo,
  getConnectionStatus,
  getSecureStorageStatus,
  getUiPreferences,
  isDesktop,
  openExternalLink,
  resetSetup,
  setAccentPreference,
  setAppearancePreference,
  setLanguagePreference,
  setUiScalePreference,
  switchProfile,
  verifyConnection,
  type AppInfo,
  type ConnectionStatus,
  type ExternalLinkTarget,
  type SecureStorageStatus,
} from "../lib/desktop";
import { errorText, translateError } from "../lib/errors";
import { formatTimestamp } from "../lib/format";
import { profileInitials, profileTone } from "../lib/profile";
import {
  applyUiScale,
  DEFAULT_UI_SCALE,
  isUiScaleId,
  UI_SCALE_STEPS,
  type UiScaleId,
} from "../lib/scale";
import {
  APPEARANCE_OPTIONS,
  applyAppearance,
  DEFAULT_ACCENT,
  DEFAULT_APPEARANCE,
  isAppearanceId,
  normalizeAccent,
  type AppearanceId,
} from "../lib/theme";
import { useProfiles } from "../lib/useProfiles";
import { useUpdates } from "../lib/useUpdates";

type Busy = "connect" | "add" | "switch" | "verify" | "disconnect" | "setup" | null;

export function SettingsPage() {
  const { t } = useTranslation();
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [storage, setStorage] = useState<SecureStorageStatus | null>(null);
  const [connection, setConnection] = useState<ConnectionStatus | null>(null);
  const [desktop, setDesktop] = useState(false);
  const [busy, setBusy] = useState<Busy>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<unknown | null>(null);
  const [confirmDisconnect, setConfirmDisconnect] = useState(false);
  const [scale, setScale] = useState<UiScaleId>(DEFAULT_UI_SCALE);
  const [appearance, setAppearance] = useState<AppearanceId>(DEFAULT_APPEARANCE);
  const [accent, setAccent] = useState(DEFAULT_ACCENT);
  const [language, setLanguage] = useState<LanguageCode>(() => currentLanguage());
  const { profiles, reload: reloadProfiles } = useProfiles();
  const updates = useUpdates();

  const load = useCallback(async () => {
    setDesktop(isDesktop());

    const [info, storageStatus, connectionStatus] = await Promise.all([
      getAppInfo(),
      getSecureStorageStatus(),
      getConnectionStatus(),
    ]);

    setAppInfo(info);
    setStorage(storageStatus);
    setConnection(connectionStatus);
  }, []);

  useEffect(() => {
    void load();
    void getUiPreferences().then((preferences) => {
      if (!preferences) return;
      if (isUiScaleId(preferences.uiScale)) {
        setScale(preferences.uiScale);
      }
      const nextAppearance = isAppearanceId(preferences.appearance)
        ? preferences.appearance
        : DEFAULT_APPEARANCE;
      const nextAccent = normalizeAccent(preferences.accent) ?? DEFAULT_ACCENT;
      setAppearance(nextAppearance);
      setAccent(nextAccent);
      applyAppearance(nextAppearance, nextAccent);
    });

    const onRefresh = () => {
      void load();
      reloadProfiles();
    };
    window.addEventListener("gotama:connection-changed", onRefresh);
    window.addEventListener("gotama:profile-changed", onRefresh);
    return () => {
      window.removeEventListener("gotama:connection-changed", onRefresh);
      window.removeEventListener("gotama:profile-changed", onRefresh);
    };
  }, [load, reloadProfiles]);

  const profileStatusLabel = (profile: {
    active: boolean;
    connected: boolean;
    needsReauth: boolean;
  }): string => {
    if (profile.needsReauth) return t("common.needsReauth");
    if (profile.active && profile.connected) return t("common.active");
    if (profile.connected) return t("common.connected");
    return t("common.disconnected");
  };

  const run = async (kind: Busy, action: () => Promise<void>) => {
    setBusy(kind);
    setError(null);
    setMessage(null);

    try {
      await action();
      await load();
      reloadProfiles();
      announceConnectionChange();
    } catch (caught) {
      setError(caught);
    } finally {
      setBusy(null);
    }
  };

  const changeScale = async (next: UiScaleId) => {
    setScale(next);
    void applyUiScale(next);
    setError(null);
    if (!isDesktop()) return;
    try {
      await setUiScalePreference(next);
    } catch (caught) {
      setError(caught);
    }
  };

  const changeAppearance = async (next: AppearanceId) => {
    setAppearance(next);
    setError(null);
    setMessage(null);
    applyAppearance(next, accent);
    if (!isDesktop()) return;
    try {
      await setAppearancePreference(next);
    } catch (caught) {
      setError(caught);
    }
  };

  const changeAccent = async (raw: string) => {
    const next = normalizeAccent(raw);
    if (!next) return;
    setAccent(next);
    setError(null);
    setMessage(null);
    applyAppearance(appearance, next);
    if (!isDesktop()) return;
    try {
      await setAccentPreference(next);
    } catch (caught) {
      setError(caught);
    }
  };

  const changeAppLanguage = async (next: LanguageCode) => {
    setLanguage(next);
    setError(null);
    setMessage(null);
    await applyLanguage(next);
    if (!isDesktop()) return;
    try {
      await setLanguagePreference(next);
    } catch (caught) {
      setError(caught);
    }
  };

  const onOpenLink = async (target: ExternalLinkTarget) => {
    setError(null);
    setMessage(null);
    try {
      await openExternalLink(target);
    } catch (caught) {
      setError(caught);
    }
  };

  const onConnect = () =>
    run("connect", async () => {
      const status = await connectAccount();
      setMessage(
        status.persistent
          ? t("settings.messages.connectedPersistent")
          : t("settings.messages.connectedSession"),
      );
    });

  const onAddProfile = () =>
    run("add", async () => {
      const status = await addProfileAccount();
      announceProfileChange();
      setMessage(
        status.accountEmail
          ? t("settings.messages.profileAdded", { email: status.accountEmail })
          : t("settings.messages.profileAddedGeneric"),
      );
    });

  const onSwitchProfile = (id: string) =>
    run("switch", async () => {
      const status = await switchProfile(id);
      announceProfileChange();
      setMessage(
        status.accountEmail
          ? t("settings.messages.profileSwitched", { email: status.accountEmail })
          : t("settings.messages.profileSwitchedGeneric"),
      );
    });

  const onVerify = () =>
    run("verify", async () => {
      await verifyConnection();
      setMessage(t("settings.messages.verifyOk"));
    });

  const onRestartSetup = async () => {
    setBusy("setup");
    setError(null);
    setMessage(null);

    try {
      await resetSetup();
      window.location.hash = "#/setup";
    } catch (caught) {
      setError(caught);
    } finally {
      setBusy(null);
    }
  };

  const onDisconnect = () => {
    setConfirmDisconnect(false);
    void run("disconnect", async () => {
      const outcome = await disconnectAccount();
      announceProfileChange();
      setMessage(
        outcome.revoked
          ? t("settings.messages.disconnectedRevoked")
          : outcome.warning
            ? t("settings.messages.disconnectedWarning", {
                warning: translateError(outcome.warning, t),
              })
            : t("settings.messages.disconnectedNone"),
      );
    });
  };

  const connected = connection?.connected ?? false;
  const activeProfile = profiles.find((profile) => profile.active) ?? null;
  const activeEmail = activeProfile?.accountEmail ?? connection?.accountEmail ?? null;

  const accountNote = connection?.accountNoteCode
    ? t(`connection.notes.${connection.accountNoteCode}`)
    : t("settings.connection.accountFallback");

  const storageBackend = storage?.available
    ? t(`storage.backends.${storage.backend}`)
    : t("settings.storage.unavailable");
  const storageStatusText = storage
    ? t(`storage.messages.${storage.messageCode}`)
    : t("settings.storage.statusBrowser");

  return (
    <>
      <div className="page-toolbar">
        <div className="header-controls">
          <div className="scale-control">
            <span className="scale-control__label" id="scale-label">
              {t("settings.scale.label")}
            </span>
            <div className="segmented" role="group" aria-labelledby="scale-label">
              {UI_SCALE_STEPS.map((step) => (
                <button
                  key={step.id}
                  type="button"
                  className={scale === step.id ? "segment segment--active" : "segment"}
                  aria-pressed={scale === step.id}
                  onClick={() => void changeScale(step.id)}
                >
                  {t(`settings.scale.${step.id}`)}
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>

      {!desktop ? (
        <div className="banner banner--quiet">
          <span className="banner__icon">
            <InfoIcon size={18} />
          </span>
          <div className="banner__main">
            <p className="banner__title">{t("common.browserPreview")}</p>
            <p className="banner__text">{t("settings.browserBanner")}</p>
          </div>
        </div>
      ) : null}

      {message ? (
        <div className="banner banner--ok" role="status">
          <span className="banner__icon">
            <ShieldIcon size={18} />
          </span>
          <div className="banner__main">
            <p className="banner__text">{message}</p>
          </div>
        </div>
      ) : null}

      {error ? (
        <div className="banner banner--danger" role="alert">
          <span className="banner__icon">
            <AlertIcon size={18} />
          </span>
          <div className="banner__main">
            <p className="banner__text">{errorText(error, t, "settings.actionFailed")}</p>
          </div>
          <div className="banner__actions">
            <button
              className="btn btn--secondary btn--sm"
              type="button"
              onClick={() => setError(null)}
            >
              {t("common.dismiss")}
            </button>
          </div>
        </div>
      ) : null}

      {connection?.needsReauth ? (
        <div className="banner banner--danger" role="alert">
          <span className="banner__icon">
            <AlertIcon size={18} />
          </span>
          <div className="banner__main">
            <p className="banner__title">{t("settings.reauth.title")}</p>
            <p className="banner__text">{t("settings.reauth.text")}</p>
          </div>
        </div>
      ) : null}

      <div className="settings">
        <Panel
          title={t("settings.appearance.title")}
          hint={t("settings.appearance.hint")}
        >
          <div
            className={
              appearance === "custom" ? "setting" : "setting setting--last"
            }
          >
            <div className="setting__main">
              <p className="setting__title" id="appearance-label">
                {t("settings.appearance.label")}
              </p>
              <p className="setting__text">{t("settings.appearance.note")}</p>
            </div>
            <div className="setting__aside">
              <div
                className="segmented"
                role="group"
                aria-labelledby="appearance-label"
              >
                {APPEARANCE_OPTIONS.map((option) => (
                  <button
                    key={option}
                    type="button"
                    className={
                      appearance === option ? "segment segment--active" : "segment"
                    }
                    aria-pressed={appearance === option}
                    onClick={() => void changeAppearance(option)}
                  >
                    {t(`settings.appearance.${option}`)}
                  </button>
                ))}
              </div>
            </div>
          </div>
          {appearance === "custom" ? (
            <div className="setting setting--last">
              <div className="setting__main">
                <label className="setting__title" htmlFor="appearance-accent">
                  {t("settings.appearance.accentLabel")}
                </label>
                <p className="setting__text">
                  {t("settings.appearance.accentNote")}
                </p>
              </div>
              <div className="setting__aside appearance-accent">
                <input
                  id="appearance-accent"
                  className="color-picker"
                  type="color"
                  value={accent}
                  onChange={(event) => void changeAccent(event.target.value)}
                />
                <span className="appearance-accent__hex" aria-hidden="true">
                  {accent}
                </span>
              </div>
            </div>
          ) : null}
        </Panel>

        <Panel title={t("settings.profiles.title")} hint={t("settings.profiles.hint")}>
          {profiles.length === 0 ? (
            <p className="setting__text">{t("settings.profiles.empty")}</p>
          ) : (
            <ul className="profile-list">
              {profiles.map((profile) => (
                <li
                  key={profile.id}
                  className={
                    profile.active ? "profile-row profile-row--active" : "profile-row"
                  }
                >
                  <span
                    className={`profile-avatar profile-avatar--${profileTone(profile.accountEmail ?? profile.id)}`}
                    aria-hidden="true"
                  >
                    {profileInitials(profile.accountEmail)}
                  </span>
                  <div className="profile-row__main">
                    <p className="profile-row__name">
                      {profile.accountEmail ?? t("common.googleAccount")}
                    </p>
                    <p className="profile-row__meta">
                      {profileStatusLabel(profile)}
                      {profile.connected
                        ? profile.persistent
                          ? t("settings.profiles.metaPersistent")
                          : t("settings.profiles.metaSession")
                        : ""}
                    </p>
                    {profile.active && profile.scopes.length > 0 ? (
                      <ScopeTags scopes={profile.scopes} />
                    ) : null}
                  </div>
                  <div className="profile-row__aside">
                    {profile.active ? (
                      <StatusBadge tone={profile.connected ? "ok" : "warn"}>
                        {profile.connected ? t("common.active") : t("common.disconnected")}
                      </StatusBadge>
                    ) : (
                      <button
                        className="btn btn--secondary btn--sm"
                        type="button"
                        onClick={() => void onSwitchProfile(profile.id)}
                        disabled={!desktop || busy !== null}
                      >
                        {busy === "switch"
                          ? t("settings.profiles.switching")
                          : t("settings.profiles.switch")}
                      </button>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}

          <div className="panel-actions">
            <button
              className="btn btn--primary"
              type="button"
              onClick={() => void onAddProfile()}
              disabled={!desktop || busy !== null}
            >
              <PlusIcon size={16} />
              {busy === "add" ? t("common.waitingForBrowser") : t("common.addProfile")}
            </button>
          </div>
          <p className="setting__note">{t("settings.profiles.note")}</p>
        </Panel>

        <Panel
          title={t("settings.connection.title")}
          hint={activeEmail ?? t("settings.connection.activeProfile")}
        >
          <div className="setting">
            <div className="setting__main">
              <p className="setting__title">{t("settings.connection.activeAccount")}</p>
              <p className="setting__text">
                {connection?.accountEmail ?? accountNote}
              </p>
              {connected ? (
                <p className="setting__meta">
                  {t("settings.connection.connectedSince", {
                    date: formatTimestamp(connection?.connectedAt ?? null),
                  })}
                  {connection?.accountEmail ? t("settings.connection.addressForDisplay") : ""}
                </p>
              ) : null}
            </div>
            <div className="setting__aside setting__aside--wrap">
              <button
                className="btn btn--primary"
                type="button"
                onClick={() => void onConnect()}
                disabled={!desktop || busy !== null}
              >
                {busy === "connect"
                  ? t("common.waitingForBrowser")
                  : connected
                    ? t("settings.connection.reconnect")
                    : t("settings.connection.connect")}
              </button>
              <button
                className="btn btn--secondary"
                type="button"
                onClick={() => void onVerify()}
                disabled={!desktop || !connected || busy !== null}
              >
                {busy === "verify"
                  ? t("settings.connection.verifying")
                  : t("settings.connection.verify")}
              </button>
              <button
                className="btn btn--ghost btn--danger-text"
                type="button"
                onClick={() => setConfirmDisconnect(true)}
                disabled={!desktop || !connected || busy !== null}
              >
                {busy === "disconnect"
                  ? t("settings.connection.disconnecting")
                  : t("settings.connection.disconnectProfile")}
              </button>
            </div>
          </div>

          {!connected ? (
            <p className="setting__note">{t("settings.connection.note")}</p>
          ) : null}

          {connected ? (
            <div className="setting setting--last">
              <div className="setting__main">
                <p className="setting__title">{t("common.allowed")}</p>
                <ScopeTags scopes={connection?.scopes ?? []} />
              </div>
              <div className="setting__aside">
                <StatusBadge tone={connection?.persistent ? "ok" : "warn"}>
                  {connection?.persistent
                    ? t("settings.connection.persistent")
                    : t("settings.connection.sessionOnly")}
                </StatusBadge>
              </div>
            </div>
          ) : null}
        </Panel>

        <Panel title={t("settings.setup.title")} hint={t("settings.setup.hint")}>
          <div className="setting setting--last">
            <div className="setting__main">
              <p className="setting__title">{t("settings.setup.restartTitle")}</p>
              <p className="setting__text">{t("settings.setup.restartText")}</p>
            </div>
            <div className="setting__aside setting__aside--wrap">
              <button
                className="btn btn--secondary"
                type="button"
                onClick={() => void onRestartSetup()}
                disabled={!desktop || busy !== null}
              >
                {busy === "setup"
                  ? t("settings.setup.opening")
                  : t("settings.setup.restart")}
              </button>
            </div>
          </div>
        </Panel>

        <Panel title={t("settings.language.title")} hint={t("settings.language.hint")}>
          <div className="setting setting--last">
            <div className="setting__main">
              <label className="setting__title" htmlFor="language-select">
                {t("settings.language.label")}
              </label>
              <p className="setting__text">{t("settings.language.note")}</p>
            </div>
            <div className="setting__aside">
              <LanguageSelect
                id="language-select"
                value={language}
                label={t("settings.language.ariaLabel")}
                onChange={(next) => void changeAppLanguage(next)}
              />
            </div>
          </div>
        </Panel>

        <Panel title={t("settings.storage.title")} hint={t("settings.storage.hint")}>
          <div className="setting">
            <div className="setting__main">
              <p className="setting__title">{t("settings.storage.management")}</p>
              <p className="setting__text">{t("settings.storage.text")}</p>
            </div>
            <div className="setting__aside setting__aside--icon">
              <LockIcon size={18} />
              <StatusBadge tone={storage?.available ? "ok" : "warn"}>
                {storageBackend}
              </StatusBadge>
            </div>
          </div>
          <div className="setting setting--last">
            <div className="setting__main">
              <p className="setting__title">{t("settings.storage.status")}</p>
              <p className="setting__text">{storageStatusText}</p>
              {storage && !storage.available ? (
                <p className="setting__note">{t("settings.storage.unavailableNote")}</p>
              ) : null}
            </div>
          </div>
        </Panel>

        <Panel
          title={t("settings.about.title")}
          hint={t("settings.about.version", { version: appInfo?.version ?? "–" })}
        >
          <div className="setting">
            <div className="setting__main">
              <p className="setting__title">{t("updates.check")}</p>
              <p className="setting__text">
                {updates.phase === "checking"
                  ? t("updates.checking")
                  : updates.phase === "installing"
                    ? t("updates.installing")
                    : updates.checkFailed || updates.installFailed
                      ? t("updates.failed")
                      : updates.status?.available && updates.status.version
                        ? t("updates.available", { version: updates.status.version })
                        : updates.status
                          ? t("updates.upToDate")
                          : t("updates.settingsText")}
              </p>
            </div>
            <div className="setting__aside setting__aside--wrap">
              {updates.status?.available &&
              updates.status.action !== "apt" &&
              updates.status.action !== "none" ? (
                <button
                  className="btn btn--primary btn--sm"
                  type="button"
                  onClick={() => void updates.installNow()}
                  disabled={!desktop || updates.phase === "installing"}
                >
                  {updates.phase === "installing"
                    ? t("updates.installing")
                    : t("updates.now")}
                </button>
              ) : null}
              <button
                className="btn btn--secondary btn--sm"
                type="button"
                onClick={() => void updates.checkNow()}
                disabled={
                  !desktop ||
                  updates.phase === "checking" ||
                  updates.phase === "installing"
                }
              >
                {updates.phase === "checking" ? t("updates.checking") : t("updates.check")}
              </button>
            </div>
          </div>
          <div className="info-grid">
            <div className="info-cell">
              <p className="info-cell__label">{t("settings.about.platform")}</p>
              <p className="info-cell__value">
                {appInfo?.platform ??
                  (desktop ? t("settings.about.platformDesktop") : t("common.browserPreview"))}
              </p>
            </div>
            <div className="info-cell">
              <p className="info-cell__label">{t("settings.about.scope")}</p>
              <p className="info-cell__value">{t("settings.about.scopeValue")}</p>
            </div>
            <div className="info-cell">
              <p className="info-cell__label">{t("settings.about.dataPath")}</p>
              <p className="info-cell__value">{t("settings.about.dataPathValue")}</p>
            </div>
          </div>
          <p className="setting__note">{t("settings.about.note")}</p>
          <p className="setting__note">{t("settings.about.cacheNote")}</p>
        </Panel>

        <Panel
          title={t("settings.impressum.title")}
          hint={t("settings.impressum.hint")}
        >
          <div className="legal">
            <dl className="legal__facts">
              <div className="legal__fact">
                <dt>{t("settings.impressum.providerLabel")}</dt>
                <dd>
                  <button
                    type="button"
                    className="link-button"
                    onClick={() => void onOpenLink("mcww")}
                    title={t("settings.impressum.websiteAria")}
                  >
                    MCWW
                  </button>
                  <span className="legal__address">
                    {t("settings.impressum.address")}
                  </span>
                </dd>
              </div>
              <div className="legal__fact">
                <dt>{t("settings.impressum.contactLabel")}</dt>
                <dd>
                  <span>
                    {t("settings.impressum.email")}:{" "}
                    <button
                      type="button"
                      className="link-button"
                      onClick={() => void onOpenLink("email")}
                    >
                      mcww13@gmail.com
                    </button>
                  </span>
                  <span>
                    {t("settings.impressum.phone")}:{" "}
                    <button
                      type="button"
                      className="link-button"
                      onClick={() => void onOpenLink("phone")}
                    >
                      +49 163 7298401
                    </button>
                  </span>
                </dd>
              </div>
            </dl>
            <div className="legal__texts">
              <div>
                <p className="legal__label">
                  {t("settings.impressum.responsibleLabel")}
                </p>
                <p className="legal__text">
                  {t("settings.impressum.responsibleText")}
                </p>
              </div>
              <div>
                <p className="legal__label">
                  {t("settings.impressum.trademarksLabel")}
                </p>
                <p className="legal__text">
                  {t("settings.impressum.trademarksText")}
                </p>
              </div>
              <div>
                <p className="legal__label">{t("settings.impressum.linksLabel")}</p>
                <p className="legal__text">{t("settings.impressum.linksText")}</p>
              </div>
            </div>
            <div className="legal__foot">
              <p className="legal__date">{t("settings.impressum.date")}</p>
              <button
                type="button"
                className="legal__logo"
                onClick={() => void onOpenLink("mcww")}
                aria-label={t("settings.impressum.websiteAria")}
                title={t("settings.impressum.websiteAria")}
              >
                <span className="legal__logo-mark" aria-hidden="true" />
              </button>
            </div>
          </div>
        </Panel>
      </div>

      <Dialog
        open={confirmDisconnect}
        title={t("settings.disconnectDialog.title")}
        text={
          activeEmail
            ? t("settings.disconnectDialog.textWithEmail", { email: activeEmail })
            : t("settings.disconnectDialog.textGeneric")
        }
        onClose={() => setConfirmDisconnect(false)}
        actions={
          <>
            <button
              className="btn btn--ghost"
              type="button"
              onClick={() => setConfirmDisconnect(false)}
              disabled={busy !== null}
              data-autofocus
            >
              {t("common.cancel")}
            </button>
            <button
              className="btn btn--danger"
              type="button"
              onClick={onDisconnect}
              disabled={busy !== null}
            >
              <TrashIcon size={15} />
              {t("settings.disconnectDialog.confirm")}
            </button>
          </>
        }
      >
        <div className="dialog__hint">
          <UserIcon size={16} />
          <span>{t("settings.disconnectDialog.hint")}</span>
        </div>
      </Dialog>
    </>
  );
}

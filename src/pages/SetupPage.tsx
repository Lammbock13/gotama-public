import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  AlertIcon,
  ArrowRightIcon,
  CheckIcon,
  InfoIcon,
  LockIcon,
  ShieldIcon,
  UserIcon,
} from "../components/Icons";
import { LanguageSelect } from "../components/LanguageSelect";
import { ResizeHandles } from "../components/ResizeHandles";
import { Titlebar } from "../components/Titlebar";
import { changeLanguage as applyLanguage, currentLanguage } from "../i18n";
import type { LanguageCode } from "../i18n/languages";
import {
  announceConnectionChange,
  cancelConnect,
  checkServices,
  completeSetup,
  connectAccount,
  isDesktop,
  setLanguagePreference,
  type ConnectionStatus,
  type ServiceCheck,
} from "../lib/desktop";
import { checkMessage, errorText } from "../lib/errors";
import { hrefForView } from "../lib/navigation";

type Step = 1 | 2 | 3;
type Login = "idle" | "waiting" | "error";
type Busy = "login" | "cancel" | "finish" | "check" | null;

const STEPS: { id: Step; key: string }[] = [
  { id: 1, key: "welcome" },
  { id: 2, key: "login" },
  { id: 3, key: "done" },
];

export function SetupPage() {
  const { t } = useTranslation();
  const desktop = isDesktop();
  const [step, setStep] = useState<Step>(1);
  const [busy, setBusy] = useState<Busy>(null);
  const [login, setLogin] = useState<Login>("idle");
  const [loginError, setLoginError] = useState<unknown | null>(null);
  const [connection, setConnection] = useState<ConnectionStatus | null>(null);
  const [checks, setChecks] = useState<ServiceCheck[] | null>(null);
  const [checkError, setCheckError] = useState<unknown | null>(null);
  const [finishError, setFinishError] = useState<unknown | null>(null);
  const [language, setLanguage] = useState<LanguageCode>(() => currentLanguage());
  const [languageError, setLanguageError] = useState<unknown | null>(null);

  const headingRef = useRef<HTMLHeadingElement>(null);

  useEffect(() => {
    headingRef.current?.focus();
  }, [step, login, checks]);

  const changeSetupLanguage = async (next: LanguageCode) => {
    setLanguage(next);
    setLanguageError(null);
    await applyLanguage(next);
    if (!isDesktop()) return;
    try {
      await setLanguagePreference(next);
    } catch (caught) {
      setLanguageError(caught);
    }
  };

  const runChecks = async () => {
    setBusy("check");
    setChecks(null);
    setCheckError(null);

    try {
      const result = await checkServices();
      setChecks(result);
      if (result.every((entry) => entry.ok)) {
        setStep(3);
      }
    } catch (caught) {
      setChecks(null);
      setCheckError(caught);
    } finally {
      setBusy(null);
    }
  };

  const startLogin = async () => {
    setBusy("login");
    setLogin("waiting");
    setLoginError(null);
    setChecks(null);
    setCheckError(null);

    try {
      const status = await connectAccount();
      setConnection(status);
      announceConnectionChange();
      setLogin("idle");
      await runChecks();
    } catch (caught) {
      setLogin("error");
      setLoginError(caught);
    } finally {
      setBusy(null);
    }
  };

  const onCancel = async () => {
    setBusy("cancel");
    try {
      await cancelConnect();
    } catch {
      // Der laufende Aufruf meldet den Abbruch selbst.
    } finally {
      setBusy(null);
      setLogin("idle");
    }
  };

  const onFinish = async () => {
    setBusy("finish");
    setFinishError(null);

    try {
      await completeSetup();
      announceConnectionChange();
      window.location.replace(hrefForView("search"));
    } catch (caught) {
      setFinishError(caught);
    } finally {
      setBusy(null);
    }
  };

  const account = connection?.accountEmail ?? null;
  const checking = busy === "check";
  const failed = checks !== null && checks.some((entry) => !entry.ok);
  const needsRetry = failed || checkError !== null;

  return (
    <div className="app app--setup">
      <a className="skip-link" href="#setup-main">
        {t("app.skipToContent")}
      </a>
      <Titlebar brandInactive />
      <ResizeHandles />
      <main className="setup" id="setup-main">
        <div className="setup__frame">
          <div className="setup-language">
            <label className="setup-language__label" htmlFor="setup-language">
              {t("setup.languageLabel")}
            </label>
            <LanguageSelect
              id="setup-language"
              value={language}
              label={t("setup.languageLabel")}
              onChange={(next) => void changeSetupLanguage(next)}
            />
          </div>
          {languageError ? (
            <p className="setting__note" role="alert">
              {errorText(languageError, t)}
            </p>
          ) : null}

          <ol className="setup-progress" aria-label={t("setup.progressLabel")}>
            {STEPS.map((entry) => {
              const state = entry.id < step ? "done" : entry.id === step ? "current" : "todo";
              return (
                <li
                  key={entry.id}
                  className={`setup-progress__item setup-progress__item--${state}`}
                  aria-current={state === "current" ? "step" : undefined}
                >
                  <span className="setup-progress__num" aria-hidden="true">
                    {state === "done" ? <CheckIcon size={13} /> : entry.id}
                  </span>
                  <span className="setup-progress__label">
                    {t(`setup.steps.${entry.key}`)}
                  </span>
                </li>
              );
            })}
          </ol>

          {!desktop ? (
            <div className="banner banner--quiet" role="status">
              <span className="banner__icon">
                <InfoIcon size={18} />
              </span>
              <div className="banner__main">
                <p className="banner__title">{t("common.desktopOnlyTitle")}</p>
                <p className="banner__text">{t("setup.browserOnly")}</p>
              </div>
            </div>
          ) : null}

          <section className="setup-card" aria-labelledby="setup-title">
            <div className="setup-card__body">
              <p className="setup-card__eyebrow">
                {t("setup.stepOf", { current: step, total: STEPS.length })}
              </p>
              <h2 className="setup-card__title" id="setup-title" tabIndex={-1} ref={headingRef}>
                {step === 2 && (checking || checks)
                  ? t("setup.checkingTitle")
                  : t(`setup.step${step}.title`)}
              </h2>

              {step === 1 ? (
                <>
                  <p className="setup-card__lead">{t("setup.step1.lead")}</p>
                  <ul className="setup-list">
                    <li>
                      <span className="setup-list__icon">
                        <UserIcon size={16} />
                      </span>
                      {t("setup.step1.point1")}
                    </li>
                    <li>
                      <span className="setup-list__icon">
                        <LockIcon size={16} />
                      </span>
                      {t("setup.step1.point2")}
                    </li>
                    <li>
                      <span className="setup-list__icon">
                        <ShieldIcon size={16} />
                      </span>
                      {t("setup.step1.point3")}
                    </li>
                  </ul>
                  <div className="setup-note">
                    <InfoIcon size={16} />
                    <span>{t("setup.step1.note")}</span>
                  </div>
                </>
              ) : null}

              {step === 2 ? (
                <>
                  <p className="setup-card__lead">{t("setup.step2.lead")}</p>

                  {login === "waiting" ? (
                    <div className="setup-wait" role="status" aria-live="polite">
                      <span className="setup-spinner" aria-hidden="true" />
                      <div>
                        <p className="setup-wait__title">{t("setup.step2.waitingTitle")}</p>
                        <p className="setup-wait__text">{t("setup.step2.waitingText")}</p>
                      </div>
                    </div>
                  ) : null}

                  {checking ? (
                    <div className="setup-wait" role="status" aria-live="polite">
                      <span className="setup-spinner" aria-hidden="true" />
                      <div>
                        <p className="setup-wait__title">
                          {t("setup.step2.checkingWaitTitle")}
                        </p>
                        <p className="setup-wait__text">{t("setup.step2.checkingWaitText")}</p>
                      </div>
                    </div>
                  ) : null}

                  {checkError ? (
                    <div className="banner banner--danger" role="alert">
                      <span className="banner__icon">
                        <AlertIcon size={18} />
                      </span>
                      <div className="banner__main">
                        <p className="banner__title">{t("setup.step2.checkErrorTitle")}</p>
                        <p className="banner__text">
                          {errorText(checkError, t, "setup.errors.checksFailed")}
                        </p>
                      </div>
                    </div>
                  ) : null}

                  {checks && failed ? (
                    <>
                      <div className="banner banner--danger" role="alert">
                        <span className="banner__icon">
                          <AlertIcon size={18} />
                        </span>
                        <div className="banner__main">
                          <p className="banner__title">{t("setup.step2.failedTitle")}</p>
                          <p className="banner__text">{t("setup.step2.failedText")}</p>
                        </div>
                      </div>
                      <ul className="setup-list">
                        {checks.map((entry) => (
                          <li key={entry.id}>
                            <span className="setup-list__icon">
                              {entry.ok ? (
                                <CheckIcon size={16} />
                              ) : (
                                <AlertIcon size={16} />
                              )}
                            </span>
                            <span>
                              <strong>{t(`services.${entry.id}`)}</strong>
                              {entry.ok
                                ? t("setup.step2.checkOk")
                                : `: ${checkMessage(entry, t)}`}
                            </span>
                          </li>
                        ))}
                      </ul>
                    </>
                  ) : null}

                  {login === "error" ? (
                    <div className="banner banner--danger" role="alert">
                      <span className="banner__icon">
                        <AlertIcon size={18} />
                      </span>
                      <div className="banner__main">
                        <p className="banner__title">{t("setup.step2.loginErrorTitle")}</p>
                        <p className="banner__text">
                          {loginError
                            ? errorText(loginError, t, "setup.errors.loginFailed")
                            : t("setup.errors.loginFailed")}
                        </p>
                      </div>
                    </div>
                  ) : null}

                  {login === "idle" && checks === null && !checking && !checkError ? (
                    <div className="setup-note">
                      <LockIcon size={16} />
                      <span>{t("setup.step2.note")}</span>
                    </div>
                  ) : null}
                </>
              ) : null}

              {step === 3 ? (
                <>
                  <p className="setup-card__lead">{t("setup.step3.lead")}</p>

                  <dl className="setup-facts">
                    <div className="setup-facts__row">
                      <dt>{t("setup.step3.account")}</dt>
                      <dd>
                        {account ? (
                          <span className="setup-facts__account">{account}</span>
                        ) : (
                          t("setup.step3.yourAccount")
                        )}
                      </dd>
                    </div>
                    <div className="setup-facts__row">
                      <dt>{t("common.allowed")}</dt>
                      <dd>{t("setup.step3.allowedText")}</dd>
                    </div>
                    <div className="setup-facts__row">
                      <dt>{t("setup.step3.storage")}</dt>
                      <dd>
                        {connection?.persistent
                          ? t("setup.step3.storagePersistent")
                          : t("setup.step3.storageSession")}
                      </dd>
                    </div>
                  </dl>

                  <div className="setup-note">
                    <LockIcon size={16} />
                    <span>{t("setup.step3.note")}</span>
                  </div>

                  {finishError ? (
                    <div className="banner banner--danger" role="alert">
                      <span className="banner__icon">
                        <AlertIcon size={18} />
                      </span>
                      <div className="banner__main">
                        <p className="banner__text">
                          {errorText(finishError, t, "setup.errors.finishFailed")}
                        </p>
                      </div>
                    </div>
                  ) : null}
                </>
              ) : null}
            </div>

            <div className="setup-card__foot setup-card__foot--end">
              {step === 1 ? (
                <button
                  className="btn btn--primary btn--wide"
                  type="button"
                  onClick={() => setStep(2)}
                >
                  {t("setup.step1.start")}
                  <ArrowRightIcon size={15} />
                </button>
              ) : null}

              {step === 2 ? (
                <>
                  {login === "waiting" ? (
                    <>
                      <span className="setup-card__hint">{t("setup.step2.waitingHint")}</span>
                      <button
                        className="btn btn--secondary"
                        type="button"
                        onClick={() => void onCancel()}
                        disabled={busy === "cancel"}
                      >
                        {busy === "cancel" ? t("setup.step2.cancelling") : t("common.cancel")}
                      </button>
                    </>
                  ) : null}

                  {checking ? (
                    <span className="setup-card__hint">{t("setup.step2.checkingHint")}</span>
                  ) : null}

                  {login !== "waiting" && !checking ? (
                    needsRetry ? (
                      <>
                        <button
                          className="btn btn--primary btn--wide"
                          type="button"
                          onClick={() => void runChecks()}
                          disabled={!desktop || busy !== null}
                        >
                          {t("setup.step2.retry")}
                        </button>
                        <button
                          className="btn btn--secondary"
                          type="button"
                          onClick={() => void startLogin()}
                          disabled={!desktop || busy !== null}
                        >
                          {t("setup.step2.relogin")}
                        </button>
                      </>
                    ) : (
                      <button
                        className="btn btn--primary btn--wide"
                        type="button"
                        onClick={() => void startLogin()}
                        disabled={!desktop || busy !== null}
                      >
                        {login === "error"
                          ? t("setup.step2.tryAgain")
                          : t("setup.step2.loginButton")}
                      </button>
                    )
                  ) : null}
                </>
              ) : null}

              {step === 3 ? (
                <button
                  className="btn btn--primary btn--wide"
                  type="button"
                  onClick={() => void onFinish()}
                  disabled={!desktop || busy !== null}
                >
                  {busy === "finish" ? t("setup.step3.closing") : t("setup.step3.finish")}
                </button>
              ) : null}
            </div>
          </section>

          <p className="setup__footnote">{t("app.independentOfficialNote")}</p>
        </div>
      </main>
    </div>
  );
}

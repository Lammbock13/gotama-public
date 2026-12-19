import { useEffect, useState, type ComponentType } from "react";
import { useTranslation } from "react-i18next";
import { AppShell } from "./components/AppShell";
import { Titlebar } from "./components/Titlebar";
import { UpdateBanner } from "./components/UpdateBanner";
import {
  getSetupStatus,
  getUiPreferences,
  isDesktop,
  PROFILE_EVENT,
} from "./lib/desktop";
import { hrefForView, readViewFromHash, rememberView, type ViewId } from "./lib/navigation";
import { applyUiScale, DEFAULT_UI_SCALE, isUiScaleId } from "./lib/scale";
import { applyAppearance } from "./lib/theme";
import { CalendarPage } from "./pages/CalendarPage";
import { DocsPage } from "./pages/DocsPage";
import { DrivePage } from "./pages/DrivePage";
import { MailPage } from "./pages/MailPage";
import { SearchPage } from "./pages/SearchPage";
import { SettingsPage } from "./pages/SettingsPage";
import { SetupPage } from "./pages/SetupPage";
import { TasksPage } from "./pages/TasksPage";

const PAGES: Record<Exclude<ViewId, "setup">, ComponentType> = {
  search: SearchPage,
  calendar: CalendarPage,
  mail: MailPage,
  tasks: TasksPage,
  drive: DrivePage,
  docs: DocsPage,
  settings: SettingsPage,
};

export default function App() {
  const { t } = useTranslation();
  const [view, setView] = useState<ViewId>(() => readViewFromHash(window.location.hash));
  const [booting, setBooting] = useState(true);
  // Beim Profilwechsel wird die Seite neu aufgebaut, damit keine Daten des
  // vorigen Kontos stehen bleiben.
  const [profileEpoch, setProfileEpoch] = useState(0);

  useEffect(() => {
    if (!window.location.hash) {
      window.location.replace("#/search");
    }

    // Gespeicherte Skalierung und Darstellung gelten in jeder Ansicht, auch im
    // Assistenten.
    void getUiPreferences().then((preferences) => {
      const scale =
        preferences && isUiScaleId(preferences.uiScale)
          ? preferences.uiScale
          : DEFAULT_UI_SCALE;
      void applyUiScale(scale);
      applyAppearance(preferences?.appearance ?? null, preferences?.accent ?? null);
    });

    const onHashChange = () => setView(readViewFromHash(window.location.hash));
    window.addEventListener("hashchange", onHashChange);

    const onProfileChange = () => {
      setProfileEpoch((value) => value + 1);
      setView(readViewFromHash(window.location.hash));
    };
    window.addEventListener(PROFILE_EVENT, onProfileChange);

    // Strg+K öffnet die Suche aus jeder Ansicht. Sie liegt auf einer eigenen
    // Seite, damit die Tastenkombination überall gleich wirkt.
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "k") return;
      if (readViewFromHash(window.location.hash) === "setup") return;
      event.preventDefault();
      rememberView(readViewFromHash(window.location.hash));
      if (readViewFromHash(window.location.hash) !== "search") {
        window.location.hash = hrefForView("search");
      }
    };
    window.addEventListener("keydown", onKeyDown);

    // Nur beim ersten Start: Assistent anbieten, wenn noch nichts eingerichtet
    // ist. Eine bestehende Verbindung wird nicht unterbrochen.
    let active = true;
    void (async () => {
      try {
        if (isDesktop()) {
          // Ein langsamer oder gesperrter Schlüsselspeicher darf den Start
          // nicht blockieren. Nach 1,2 s geht es ohne Assistent weiter.
          const timeout = new Promise<null>((resolve) => {
            window.setTimeout(() => resolve(null), 1200);
          });
          const setup = await Promise.race([getSetupStatus(), timeout]);
          const current = readViewFromHash(window.location.hash);
          if (active && setup?.showWizard && current === "search") {
            setView("setup");
            window.location.replace("#/setup");
          }
        }
      } finally {
        if (active) setBooting(false);
      }
    })();

    return () => {
      active = false;
      window.removeEventListener("hashchange", onHashChange);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener(PROFILE_EVENT, onProfileChange);
    };
  }, []);

  if (booting) {
    return (
      <div className="app">
        <Titlebar brandInactive />
        <main className="setup">
          <p className="setup-boot">{t("app.booting")}</p>
        </main>
      </div>
    );
  }

  if (view === "setup") return <SetupPage />;

  const Page = PAGES[view];

  return (
    <AppShell active={view}>
      <UpdateBanner />
      <Page key={view === "settings" ? view : `${view}-${profileEpoch}`} />
    </AppShell>
  );
}

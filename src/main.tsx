import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { initI18n } from "./i18n";
import { resolveLanguage } from "./i18n/languages";
import { getUiPreferences } from "./lib/desktop";
import { applyAppearance } from "./lib/theme";
import "./styles/tokens.css";
import "./styles/app.css";

const root = document.getElementById("root");

if (!root) {
  throw new Error("Element #root fehlt in index.html");
}

async function bootstrap(container: HTMLElement) {
  let storedLanguage: string | null = null;
  let storedAppearance: string | null = null;
  let storedAccent: string | null = null;
  try {
    const preferences = await getUiPreferences();
    storedLanguage = preferences?.language ?? null;
    storedAppearance = preferences?.appearance ?? null;
    storedAccent = preferences?.accent ?? null;
  } catch {
    storedLanguage = null;
    storedAppearance = null;
    storedAccent = null;
  }

  // Darstellung vor dem ersten Rendern setzen, damit nichts aufblitzt.
  applyAppearance(storedAppearance, storedAccent);

  const preferred = typeof navigator !== "undefined" ? navigator.languages : [];
  await initI18n(resolveLanguage(storedLanguage, preferred));

  createRoot(container).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

void bootstrap(root);

import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import de from "./locales/de.json";
import en from "./locales/en.json";
import fr from "./locales/fr.json";
import es from "./locales/es.json";
import it from "./locales/it.json";
import pt from "./locales/pt.json";
import nl from "./locales/nl.json";
import pl from "./locales/pl.json";
import sv from "./locales/sv.json";
import da from "./locales/da.json";
import no from "./locales/no.json";
import fi from "./locales/fi.json";
import cs from "./locales/cs.json";
import el from "./locales/el.json";
import tr from "./locales/tr.json";
import {
  DEFAULT_LANGUAGE,
  isLanguageCode,
  localeForLanguage,
  SUPPORTED_LANGUAGES,
  type LanguageCode,
} from "./languages";

export const resources = {
  de: { translation: de },
  en: { translation: en },
  fr: { translation: fr },
  es: { translation: es },
  it: { translation: it },
  pt: { translation: pt },
  nl: { translation: nl },
  pl: { translation: pl },
  sv: { translation: sv },
  da: { translation: da },
  no: { translation: no },
  fi: { translation: fi },
  cs: { translation: cs },
  el: { translation: el },
  tr: { translation: tr },
} as const;

export async function initI18n(language: LanguageCode): Promise<void> {
  if (i18n.isInitialized) {
    await changeLanguage(language);
    return;
  }

  await i18n.use(initReactI18next).init({
    resources,
    lng: language,
    fallbackLng: DEFAULT_LANGUAGE,
    supportedLngs: SUPPORTED_LANGUAGES.map((entry) => entry.code),
    interpolation: { escapeValue: false },
    returnNull: false,
  });
  document.documentElement.lang = language;
}

export async function changeLanguage(language: LanguageCode): Promise<void> {
  await i18n.changeLanguage(language);
  document.documentElement.lang = language;
}

export function currentLanguage(): LanguageCode {
  const active = i18n.resolvedLanguage ?? i18n.language;
  const base = typeof active === "string" ? active.split("-")[0] : active;
  return isLanguageCode(base) ? base : DEFAULT_LANGUAGE;
}

export function currentLocale(): string {
  return localeForLanguage(currentLanguage());
}

export default i18n;

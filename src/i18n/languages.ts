/**
 * Unterstützte Sprachen in der Reihenfolge des Umschalters. Die Namen stehen
 * immer in der Sprache selbst, damit niemand suchen muss.
 */
export const SUPPORTED_LANGUAGES = [
  { code: "de", label: "Deutsch", locale: "de-DE" },
  { code: "en", label: "English", locale: "en-US" },
  { code: "fr", label: "Français", locale: "fr-FR" },
  { code: "es", label: "Español", locale: "es-ES" },
  { code: "it", label: "Italiano", locale: "it-IT" },
  { code: "pt", label: "Português", locale: "pt-PT" },
  { code: "nl", label: "Nederlands", locale: "nl-NL" },
  { code: "pl", label: "Polski", locale: "pl-PL" },
  { code: "sv", label: "Svenska", locale: "sv-SE" },
  { code: "da", label: "Dansk", locale: "da-DK" },
  { code: "no", label: "Norsk", locale: "nb-NO" },
  { code: "fi", label: "Suomi", locale: "fi-FI" },
  { code: "cs", label: "Čeština", locale: "cs-CZ" },
  { code: "el", label: "Ελληνικά", locale: "el-GR" },
  { code: "tr", label: "Türkçe", locale: "tr-TR" },
] as const;

export type LanguageCode = (typeof SUPPORTED_LANGUAGES)[number]["code"];

export const DEFAULT_LANGUAGE: LanguageCode = "en";

export function isLanguageCode(value: string | null | undefined): value is LanguageCode {
  return SUPPORTED_LANGUAGES.some((entry) => entry.code === value);
}

export function localeForLanguage(code: LanguageCode): string {
  return SUPPORTED_LANGUAGES.find((entry) => entry.code === code)?.locale ?? "en-US";
}

/**
 * Gespeicherte Wahl hat Vorrang. Ohne gespeicherte Wahl gilt die Systemsprache,
 * wenn sie unterstützt wird, sonst Englisch.
 */
export function resolveLanguage(
  stored: string | null | undefined,
  preferred?: readonly string[] | string | null,
): LanguageCode {
  if (isLanguageCode(stored)) return stored;

  const tags = typeof preferred === "string" ? [preferred] : (preferred ?? []);
  for (const tag of tags) {
    const base = tag.toLowerCase().split(/[-_]/)[0];
    const mapped = base === "nb" || base === "nn" ? "no" : base;
    if (isLanguageCode(mapped)) return mapped;
  }

  return DEFAULT_LANGUAGE;
}

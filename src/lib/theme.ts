/**
 * Darstellung der Oberfläche: Standard (Pflaume/Eierschale), Dunkel, Hell und
 * Eigene Farbe. Die Voreinstellungen stehen in `src/styles/tokens.css`; eigene
 * Akzentfarben werden hier auf Lesbarkeit geprüft und als Inline-Variablen
 * gesetzt. So bleibt die Standarddarstellung unverändert.
 */
export const APPEARANCE_OPTIONS = ["standard", "dark", "light", "custom"] as const;

export type AppearanceId = (typeof APPEARANCE_OPTIONS)[number];

export const DEFAULT_APPEARANCE: AppearanceId = "standard";
export const DEFAULT_ACCENT = "#aec8aa";

/** Mindestkontrast für Text nach WCAG 2.1 (AA). */
export const MIN_TEXT_CONTRAST = 4.5;

/** Flächen der Standarddarstellung, auf denen eigene Akzente liegen. */
const CUSTOM_SURFACES = [
  "#0a080e",
  "#0f0c13",
  "#17131d",
  "#1d1825",
  "#251f2e",
  "#1b1622",
] as const;

/** Flächen, auf denen `--accent-soft` als Tönung liegen kann. */
const CUSTOM_TINT_SURFACES = ["#17131d", "#1d1825", "#251f2e"] as const;

const SOFT_ALPHA = 0.13;

/** Variablen, die nur die eigene Akzentfarbe überschreibt. */
export const CUSTOM_THEME_VARIABLES = [
  "--accent",
  "--accent-strong",
  "--accent-ink",
  "--accent-text",
  "--accent-rgb",
  "--accent-soft",
  "--accent-line",
  "--ring",
] as const;

export interface AccentPalette {
  accent: string;
  accentStrong: string;
  accentInk: string;
  accentText: string;
  accentRgb: string;
  accentSoft: string;
  accentLine: string;
  ring: string;
}

export interface ResolvedAppearance {
  appearance: AppearanceId;
  variables: Partial<Record<(typeof CUSTOM_THEME_VARIABLES)[number], string>>;
}

export interface ThemeRoot {
  dataset: { appearance?: string };
  style: {
    setProperty(name: string, value: string): void;
    removeProperty(name: string): void;
  };
}

export function isAppearanceId(
  value: string | null | undefined,
): value is AppearanceId {
  return APPEARANCE_OPTIONS.some((entry) => entry === value);
}

/**
 * Akzentfarbe prüfen und auf `#rrggbb` in Kleinbuchstaben bringen. Das `#`
 * darf beim Eintippen fehlen; andere Formate werden abgelehnt.
 */
export function normalizeAccent(value: string | null | undefined): string | null {
  if (typeof value !== "string") return null;
  const trimmed = value.trim();
  const hex = trimmed.startsWith("#") ? trimmed.slice(1) : trimmed;
  if (!/^[0-9a-fA-F]{6}$/.test(hex)) return null;
  return `#${hex.toLowerCase()}`;
}

export function hexToRgb(hex: string): [number, number, number] | null {
  const normalized = normalizeAccent(hex);
  if (!normalized) return null;
  const value = normalized.slice(1);
  return [
    parseInt(value.slice(0, 2), 16),
    parseInt(value.slice(2, 4), 16),
    parseInt(value.slice(4, 6), 16),
  ];
}

export function rgbToHex(red: number, green: number, blue: number): string {
  const toHex = (channel: number) =>
    Math.max(0, Math.min(255, Math.round(channel)))
      .toString(16)
      .padStart(2, "0");
  return `#${toHex(red)}${toHex(green)}${toHex(blue)}`;
}

function toLinear(channel: number): number {
  const value = channel / 255;
  return value <= 0.03928
    ? value / 12.92
    : Math.pow((value + 0.055) / 1.055, 2.4);
}

export function relativeLuminance(hex: string): number {
  const rgb = hexToRgb(hex);
  if (!rgb) return 0;
  const [red, green, blue] = rgb.map(toLinear);
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/** Kontrastverhältnis zweier Hex-Farben (1 bis 21). */
export function contrastRatio(first: string, second: string): number {
  const a = relativeLuminance(first);
  const b = relativeLuminance(second);
  const lighter = Math.max(a, b);
  const darker = Math.min(a, b);
  return (lighter + 0.05) / (darker + 0.05);
}

/** Zwei Hex-Farben mischen; `weight` ist der Anteil der zweiten Farbe. */
export function mixHex(first: string, second: string, weight: number): string {
  const a = hexToRgb(first);
  const b = hexToRgb(second);
  if (!a || !b) return first.toLowerCase();
  const ratio = Math.max(0, Math.min(1, weight));
  return rgbToHex(
    a[0] + (b[0] - a[0]) * ratio,
    a[1] + (b[1] - a[1]) * ratio,
    a[2] + (b[2] - a[2]) * ratio,
  );
}

/**
 * Textfarbe auf der Akzentfläche: Schwarz oder Weiß, je nachdem, welches den
 * höheren Kontrast erreicht. Für jede Farbe erfüllt eine der beiden 4,5:1.
 */
export function readableInk(background: string): "#000000" | "#ffffff" {
  const dark = contrastRatio("#000000", background);
  const light = contrastRatio("#ffffff", background);
  return light > dark ? "#ffffff" : "#000000";
}

/**
 * Etwas hellere/dunklere Akzentfläche für Hover. Der Kontrast zur Textfarbe
 * bleibt mindestens 4,5:1; bei reinem Schwarz oder Weiß wird die andere
 * Richtung genutzt, damit die Änderung sichtbar bleibt.
 */
export function readableStrongAccent(accent: string, ink: string): string {
  const preferred = ink === "#000000" ? "#ffffff" : "#000000";
  const fallback = ink === "#000000" ? "#000000" : "#ffffff";
  for (const direction of [preferred, fallback]) {
    for (let step = 1; step <= 10; step += 1) {
      const candidate = mixHex(accent, direction, step / 10);
      if (
        candidate !== accent &&
        contrastRatio(ink, candidate) >= MIN_TEXT_CONTRAST
      ) {
        return candidate;
      }
    }
  }
  return accent;
}

/**
 * Lesbare Akzentfarbe für Text, Links, Rahmen und Fokus auf den dunklen
 * Standardflächen. Helle Wünsche bleiben unverändert; dunkle Wünsche werden
 * schrittweise Richtung Weiß aufgehellt, bis der Kontrast überall reicht.
 */
export function readableAccentText(accent: string): string {
  const passes = (candidate: string): boolean =>
    CUSTOM_SURFACES.every(
      (surface) => contrastRatio(candidate, surface) >= MIN_TEXT_CONTRAST,
    ) &&
    CUSTOM_TINT_SURFACES.every(
      (surface) =>
        contrastRatio(candidate, mixHex(surface, candidate, SOFT_ALPHA)) >=
        MIN_TEXT_CONTRAST,
    );

  for (let step = 0; step <= 20; step += 1) {
    const candidate = mixHex(accent, "#ffffff", step / 20);
    if (passes(candidate)) return candidate;
  }
  return "#ffffff";
}

export function buildAccentPalette(rawAccent: string | null | undefined): AccentPalette {
  const accent = normalizeAccent(rawAccent) ?? DEFAULT_ACCENT;
  const accentInk = readableInk(accent);
  const accentStrong = readableStrongAccent(accent, accentInk);
  const accentText = readableAccentText(accent);
  const rgb = hexToRgb(accentText) ?? [255, 255, 255];
  const channels = rgb.join(", ");

  return {
    accent,
    accentStrong,
    accentInk,
    accentText,
    accentRgb: channels,
    accentSoft: `rgba(${channels}, ${SOFT_ALPHA})`,
    accentLine: `rgba(${channels}, 0.32)`,
    ring: `0 0 0 3px rgba(${channels}, 0.28)`,
  };
}

export function resolveAppearance(
  rawAppearance: string | null | undefined,
  rawAccent: string | null | undefined,
): ResolvedAppearance {
  const appearance = isAppearanceId(rawAppearance)
    ? rawAppearance
    : DEFAULT_APPEARANCE;

  if (appearance !== "custom") {
    return { appearance, variables: {} };
  }

  const palette = buildAccentPalette(rawAccent);
  return {
    appearance,
    variables: {
      "--accent": palette.accent,
      "--accent-strong": palette.accentStrong,
      "--accent-ink": palette.accentInk,
      "--accent-text": palette.accentText,
      "--accent-rgb": palette.accentRgb,
      "--accent-soft": palette.accentSoft,
      "--accent-line": palette.accentLine,
      "--ring": palette.ring,
    },
  };
}

/**
 * Wendet die Darstellung auf das Wurzelelement an. Standard, Dunkel und Hell
 * nutzen ausschließlich die Tokens in `tokens.css`; eigene Akzentfarben setzen
 * die abgeleiteten Variablen inline. Beim Wechsel zurück werden die Inline-
 * Variablen wieder entfernt.
 */
export function applyAppearance(
  rawAppearance: string | null | undefined,
  rawAccent: string | null | undefined,
  root?: ThemeRoot | null,
): void {
  const target =
    root ??
    (typeof document !== "undefined"
      ? (document.documentElement as unknown as ThemeRoot)
      : null);
  if (!target) return;

  const resolved = resolveAppearance(rawAppearance, rawAccent);
  target.dataset.appearance = resolved.appearance;

  for (const name of CUSTOM_THEME_VARIABLES) {
    target.style.removeProperty(name);
  }
  for (const [name, value] of Object.entries(resolved.variables)) {
    if (value !== undefined) target.style.setProperty(name, value);
  }
}

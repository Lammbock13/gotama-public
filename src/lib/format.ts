import i18n, { currentLocale } from "../i18n";

function capitalize(text: string): string {
  return text.length === 0 ? text : text[0].toUpperCase() + text.slice(1);
}

export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(currentLocale(), options).format(value);
}

export function greeting(now = new Date()): string {
  const hour = now.getHours();
  if (hour < 11) return i18n.t("greeting.morning");
  if (hour < 18) return i18n.t("greeting.noon");
  return i18n.t("greeting.evening");
}

export function formatLongDate(date = new Date()): string {
  return capitalize(
    new Intl.DateTimeFormat(currentLocale(), {
      weekday: "long",
      day: "numeric",
      month: "long",
    }).format(date),
  );
}

export function formatMonthYear(date: Date): string {
  return capitalize(
    new Intl.DateTimeFormat(currentLocale(), {
      month: "long",
      year: "numeric",
    }).format(date),
  );
}

/** `2026-12-13` → `13.12.2026` (de-DE); andere Sprachen nutzen ihr Datumsformat. */
export function formatDue(iso: string | null): string | null {
  if (!iso) return null;
  const parts = iso.slice(0, 10).split("-");
  if (parts.length !== 3) return null;
  const year = Number(parts[0]);
  const month = Number(parts[1]);
  const day = Number(parts[2]);
  if (!Number.isInteger(year) || !Number.isInteger(month) || !Number.isInteger(day)) {
    return null;
  }
  return new Intl.DateTimeFormat(currentLocale(), {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  }).format(new Date(year, month - 1, day));
}

export function formatMediumDate(value: string | null): string {
  if (!value) return "";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat(currentLocale(), { dateStyle: "medium" }).format(date);
}

export function formatTimestamp(seconds: number | null): string {
  if (!seconds) return i18n.t("common.unknown");
  return new Intl.DateTimeFormat(currentLocale(), {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(seconds * 1000));
}

export function formatBytes(value: string | null): string {
  if (!value) return "–";
  const bytes = Number(value);
  if (!Number.isFinite(bytes) || bytes <= 0) return "–";
  if (bytes < 1024) {
    return `${formatNumber(bytes, { maximumFractionDigits: 0 })} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${formatNumber(bytes / 1024, { maximumFractionDigits: 0 })} KB`;
  }
  return `${formatNumber(bytes / (1024 * 1024), { maximumFractionDigits: 1 })} MB`;
}

export function todayIso(date = new Date()): string {
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

import type { TFunction } from "i18next";
import { DesktopError, type ErrorPayload, type ServiceCheck } from "./desktop";

function renderParams(
  params: Record<string, unknown> | null | undefined,
  t: TFunction,
): Record<string, unknown> {
  if (!params) return {};
  const values: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(params)) {
    values[key] = key === "service" && typeof value === "string" ? t(`services.${value}`) : value;
  }
  return values;
}

export function translateErrorPayload(
  code: string,
  params: Record<string, unknown> | null | undefined,
  t: TFunction,
): string {
  if (code === "services_unavailable" && Array.isArray(params?.failed)) {
    return (
      params.failed as {
        service: string;
        code: string;
        params?: Record<string, unknown> | null;
      }[]
    )
      .map(
        (item) =>
          `${t(`services.${item.service}`)}: ${translateErrorPayload(item.code, item.params, t)}`,
      )
      .join(" ");
  }

  return t(`errors.${code}`, {
    ...renderParams(params, t),
    defaultValue: t("errors.internal"),
  });
}

export function translateError(error: ErrorPayload, t: TFunction): string {
  return translateErrorPayload(error.code, error.params, t);
}

export function errorText(
  caught: unknown,
  t: TFunction,
  fallbackKey = "errors.internal",
): string {
  if (caught instanceof DesktopError) {
    return translateErrorPayload(caught.code, caught.params, t);
  }
  return t(fallbackKey);
}

export function checkMessage(check: ServiceCheck, t: TFunction): string {
  if (check.ok) return "";
  if (!check.code) return t("errors.internal");
  return translateErrorPayload(check.code, check.params, t);
}

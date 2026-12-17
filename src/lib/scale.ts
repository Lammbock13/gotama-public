import { isDesktop } from "./desktop";

export const UI_SCALE_STEPS = [
  { id: "compact", zoom: 0.9 },
  { id: "standard", zoom: 1 },
  { id: "large", zoom: 1.15 },
  { id: "xlarge", zoom: 1.3 },
] as const;

export type UiScaleId = (typeof UI_SCALE_STEPS)[number]["id"];

export const DEFAULT_UI_SCALE: UiScaleId = "standard";

export function isUiScaleId(value: string | null | undefined): value is UiScaleId {
  return UI_SCALE_STEPS.some((step) => step.id === value);
}

export function zoomForScale(scale: UiScaleId): number {
  const step = UI_SCALE_STEPS.find((entry) => entry.id === scale);
  return step?.zoom ?? 1;
}

/**
 * Wendet die Skalierung auf die ganze Oberfläche an. In der Desktop-Anwendung
 * zoomt die WebView nativ; in der Browser-Vorschau skaliert die Seite über CSS.
 */
export async function applyUiScale(scale: UiScaleId): Promise<void> {
  const zoom = zoomForScale(scale);
  document.documentElement.dataset.uiScale = scale;

  if (isDesktop()) {
    try {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      await getCurrentWebview().setZoom(zoom);
      document.documentElement.style.zoom = "";
      return;
    } catch {
      // Ohne native Schnittstelle wirkt die CSS-Skalierung.
    }
  }

  document.documentElement.style.zoom = String(zoom);
}

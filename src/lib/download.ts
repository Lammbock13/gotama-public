import { saveDownloadToDevice, type SavedDownload } from "./desktop";

/** Android-WebView kann keinen Blob-Download starten; dort speichert die App nativ. */
function isAndroid(): boolean {
  return typeof navigator !== "undefined" && /Android/i.test(navigator.userAgent);
}

/**
 * Speichert Base64-Daten als Datei. Auf Desktop über den Standard-Download des
 * Systems, auf Android in „Downloads“ über die native Schicht. Liefert auf
 * Android den Speicherort zurück, sonst null.
 */
export async function downloadBase64(
  dataBase64: string,
  filename: string,
  mimeType: string,
): Promise<SavedDownload | null> {
  if (isAndroid()) {
    return saveDownloadToDevice({ filename, mimeType, dataBase64 });
  }

  const binary = window.atob(dataBase64);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  const blob = new Blob([bytes], { type: mimeType || "application/octet-stream" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename || "download";
  anchor.rel = "noopener";
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  return null;
}

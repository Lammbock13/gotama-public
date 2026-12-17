/// <reference types="vite/client" />

interface Window {
  __TAURI_INTERNALS__?: unknown;
  /* Nur für Aufnahmen der Landing-Page: zeigt Beispielinhalte statt des
   * echten Kontozustands. Im normalen Betrieb nicht gesetzt. */
  __GOTAMA_DEMO_CAPTURE__?: boolean;
  /* Nur für Aufnahmen: erzwingt einzelne Zustände (Laden, Leer, Fehler). */
  __GOTAMA_DEMO_STATE__?: {
    mailList?: "ok" | "loading" | "empty" | "error";
    calendar?: "ok" | "loading" | "empty" | "error";
    drive?: "ok" | "loading" | "empty" | "error";
    docs?: "ok" | "loading" | "empty" | "error";
    tasks?: "ok" | "loading" | "empty" | "error";
    doc?: "ok" | "loading" | "error";
    save?: "ok" | "saving" | "error";
    create?: "ok" | "creating" | "error";
  };
}

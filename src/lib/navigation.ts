export type ViewId =
  | "search"
  | "calendar"
  | "mail"
  | "tasks"
  | "drive"
  | "docs"
  | "settings"
  | "setup";

export interface NavItem {
  id: ViewId;
}

export const NAV_ITEMS: readonly NavItem[] = [
  { id: "search" },
  { id: "mail" },
  { id: "calendar" },
  { id: "tasks" },
  { id: "drive" },
  { id: "docs" },
  { id: "settings" },
] as const;

const FALLBACK: ViewId = "search";

export function readViewFromHash(hash: string): ViewId {
  const clean = hash.replace(/^#\/?/, "").trim();
  // Die Ersteinrichtung hat keinen Eintrag in der Seitenleiste.
  if (clean === "setup") return "setup";
  return NAV_ITEMS.some((item) => item.id === clean) ? (clean as ViewId) : FALLBACK;
}

export function hrefForView(view: ViewId): string {
  return `#/${view}`;
}

/**
 * Die Ansicht vor der Suche. Sie liegt nur im Arbeitsspeicher; die App legt
 * keinen Browser-Speicher an.
 */
let viewBefore: ViewId = "search";

export function rememberView(view: ViewId): void {
  if (view === "search" || view === "setup") return;
  viewBefore = view;
}

export function viewBeforeSearch(): ViewId {
  return viewBefore;
}

/** Merkt ein Dokument, das aus Drive heraus in der Docs-Ansicht geöffnet wird. */
let pendingDocId: string | null = null;

export function rememberDocId(id: string): void {
  pendingDocId = id;
}

export function consumeDocId(): string | null {
  const id = pendingDocId;
  pendingDocId = null;
  return id;
}

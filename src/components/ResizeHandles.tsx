import type { PointerEvent as ReactPointerEvent } from "react";
import { isDesktop } from "../lib/desktop";

type Direction =
  | "North"
  | "South"
  | "East"
  | "West"
  | "NorthEast"
  | "NorthWest"
  | "SouthEast"
  | "SouthWest";

const EDGES: { direction: Direction; className: string }[] = [
  { direction: "North", className: "resize-handle--n" },
  { direction: "South", className: "resize-handle--s" },
  { direction: "East", className: "resize-handle--e" },
  { direction: "West", className: "resize-handle--w" },
  { direction: "NorthEast", className: "resize-handle--ne" },
  { direction: "NorthWest", className: "resize-handle--nw" },
  { direction: "SouthEast", className: "resize-handle--se" },
  { direction: "SouthWest", className: "resize-handle--sw" },
];

/**
 * Ohne native Dekoration hat das Fenster unter Linux keine Ziehleiste an den
 * Rändern. Acht schmale Zonen starten dieselbe native Größenänderung über
 * `startResizeDragging`. Im Browser bleiben sie unsichtbar.
 */
export function ResizeHandles() {
  if (!isDesktop()) return null;

  const start = (
    event: ReactPointerEvent<HTMLDivElement>,
    direction: Direction,
  ) => {
    if (event.button !== 0) return;
    event.preventDefault();

    void (async () => {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const win = getCurrentWindow();
      if (await win.isMaximized()) return;
      await win.startResizeDragging(direction);
    })().catch(() => {
      // Größenänderung ist Komfort, kein Pflichtweg.
    });
  };

  return (
    <div aria-hidden="true">
      {EDGES.map((edge) => (
        <div
          key={edge.direction}
          className={`resize-handle ${edge.className}`}
          onPointerDown={(event) => start(event, edge.direction)}
        />
      ))}
    </div>
  );
}
